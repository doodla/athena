//! `athena drain`: works the queue itself (requests the steward queued and requests deferred with `athena ask --later`), within a budget the user sets. For each queued request
//! it reads and runs the job, lands it through the pull-request path (`athena land --pr`), and only then
//! rates the live page as its audience would. It stops at the first of the reasons in [`Stop`].
//!
//! - **Planning comes first.** The open requests are fleshed out and planned together
//!   ([`athena_core::plan`]): goal, requirements-ladder rung, acceptance, open questions, dependencies and
//!   touched paths. The loop works the items in plan order (a dependent after what it
//!   needs, then priority from a `Priority:` line in the request, then higher rung, then age as the tiebreak),
//!   not oldest first. An item whose plan lacks a goal, a rung or acceptance is
//!   refused and reported with a reason ([`Report::refused`]). The plan also groups items that could run in
//!   parallel ([`Report::plan_groups`]); the groups are built from the plan order, so flattened they equal that
//!   order and a group never reorders work. [`drain_concurrent`] runs the items of one group side by side, up to
//!   `[parallel] max_concurrency` (default 1, which is [`drain`]'s one job at a time, dispatching exactly in
//!   plan order). The pass is
//!   deterministic code and calls no model of its own; nothing is defaulted into a plan.
//! - **A request on hold is never dispatched.** `athena hold <job>` puts an open request on hold (an
//!   `athena.hold/1` record) and `athena release <job>` lifts it. [`Drain::prepare`] marks such an entry
//!   ([`athena_core::plan::PlanEntry::on_hold`]), does not read it, and [`athena_core::plan::Plan::build_with`]
//!   holds it back at any priority, with whatever depends on it, so `athena plan` lists it as `held` with the
//!   reason "on hold". A lower priority alone holds nothing back.
//! - **Athena's own requests get a guaranteed turn.** Requests from the Steward and from Hestia's reviews
//!   ([`Steps::improvement`]) used to sort behind every request a person marked urgent or high. The plan now
//!   gives them at least one dispatch in three while a ready one is queued
//!   ([`athena_core::plan::Plan::build_improving`]); the drain counts its dispatches (`State::since_turn`) so each
//!   new plan keeps the gap. A cause recorded in three distinct jobs makes its request urgent. `athena plan`
//!   prints each `turn` and `promoted` item; the report lists the turns taken ([`Report::improvement_turns`]).
//! - **The drain follows the plan as it stands.** The drain does not keep the plan it built at its start. After
//!   each item (each group, under [`drain_concurrent`]) it reads the queue again and builds the plan again
//!   through the same function `athena plan` uses (`Drain::prepare`, which calls
//!   [`athena_core::plan::Plan::build_with`]), so a priority record, a job end or a request queued meanwhile
//!   changes what is worked next. [`batches_for`] only filters that plan's groups, which the plan built from its
//!   order: it drops what this run has already tried and never reorders. Memory kept across these plans: the jobs the drain approved, the
//!   readings it made, and the items it refused to read, so nothing is approved, read or paid for twice.
//!   *Passed-over log line.* An item that is planned but not worked gets one line, `plan       <id> passed
//!   over: <reason>`, once per run: refused, held by a failed dependency, in a loop of dependencies, not
//!   ready (needs accepting), held for disk or budget, skipped, over the budget, over the job limit, or not
//!   reached because the run ended first (with the path it shares with the last group when that is why it
//!   waited).
//! - **A paused line is passed over, not failed.** [`Steps::paused`] says which queued items are on a line the
//!   scope guard has paused. `Drain::prepare` asks once for the whole queue, before it reads anything: such an
//!   item is not read, is held back with whatever depends on it (so `athena plan` lists it as `held`), and its
//!   one passed-over line, which names the line and how to lift the pause, is printed as soon as the plan is
//!   made. [`Drain::attempts`] asks again before each attempt ([`ItemEnd::Paused`]), and once more after the
//!   last failed attempt, for a line the item's own failed attempt has just paused. Neither is a failed
//!   attempt: an item whose second failure paused its line is passed over with the pause reason, and the
//!   batch goes on to the next queued item.
//! - **A flagged line is passed over after two failures.** A line the scope guard has only flagged (T1, T3 or
//!   T5, not a pause) is still dispatched, so its item gets both attempts. [`Steps::flagged`] is asked only
//!   after the last failed attempt, when no pause was found ([`ItemEnd::Flagged`]): the item is then passed
//!   over for the rest of the batch with the flag signals as the reason, and the batch goes on to the next
//!   queued item. Nothing is written. A T3 flag can also mean a near-complete rejection over the spend limit
//!   (the guard withholds its pause once, for a targeted retry), so that item gets its second attempt and is
//!   passed over after two failures. A flag alone does not stop the next item, but a flagged line that also
//!   is owed a retry, which is written down before the flag is looked at (next bullet).
//! - **A line that keeps failing is retried, then deemed impossible.** The owner's rule is to keep at it till
//!   it works, or is deemed impossible. A line's stage is derived from the records each time (nothing is
//!   stored): two or three attempts that did not land (rejected, or failed) leave it at the retry stage; four
//!   (`GIVE_UP_ATTEMPTS`) leave it at the impossible stage. Each item makes at most two attempts. When it
//!   ends with the line at the retry stage, [`Steps::owe_retry`] queues the request "try again on <the newest
//!   failed job>" (or names the open request that already is the next retry), the report says which attempt
//!   it is with the diagnosis ([`ItemEnd::Retrying`]), and the drain reads its queue again before each wave,
//!   so the next wave of this drain runs it. The same is done for an item that is cut short by the budget,
//!   the job limit or a stop, so the retry stays queued for the next drain. [`Drain::attempts`] asks
//!   [`Steps::impossible`] before each attempt that has no passed job yet, and again after the item's last
//!   failed attempt: a line at the impossible stage is closed with the recorded reason "deemed impossible
//!   after 4 attempts that did not land" and the diagnosis ([`Steps::deem_impossible`], which uses the
//!   ordinary close; [`ItemEnd::Impossible`]). `Drain::prepare` holds such items back without writing, so
//!   `athena plan` stays read-only, and [`Drain::close_terminal`] closes them right after each plan, which is
//!   how the backlog of lines left standing is closed.
//! - **A line that waits for the landing sweep is held.** [`Steps::held`] says which queued items are on a line
//!   with two attempts that did not land, none accepted, and a verified job whose pull request is open (a job
//!   whose pull-request link state is open and that has no landing record). The landing sweep
//!   ([`Drain::sweep_unmerged`]) is that line's next retry, and running the line again would open a
//!   competing pull request, so it is held, not retried: `Drain::prepare` holds those items back like a
//!   paused line's, and [`Drain::attempts`] asks before each attempt that has no passed job yet, and again
//!   after the item's last failed attempt ([`ItemEnd::Awaiting`]). It is never asked between a passed job and
//!   its landing, so an item's own landing retry is not refused. Not a failed attempt; the batch goes on.
//!   Nothing is written; the reason names the pull request and how long it has waited, and the hold lifts when
//!   the pull request lands or the request words change.
//! - **An item that fails twice is passed over, not a reason to stop.** An item whose line is neither flagged
//!   nor paused and whose second attempt fails ([`ItemEnd::Failed`]) is passed over for the rest of the batch
//!   with the reason `failed twice; left for the scope guard and Hestia: <last reason>`, and the batch goes
//!   on to the next queued item. Both jobs stay in the records, so the scope guard (which pauses or flags a line that
//!   keeps failing) and Hestia (which lists repeated failures) see the failure as before; the drain adds no
//!   verdict of its own. The one exception is not about the item: when the closing reason of that second
//!   failure says the environment is at fault ([`athena_core::disk::StopCause`]: the producer's login
//!   expired or free disk space is low), every later item would fail the same
//!   way, so the run also ends with [`Stop::Environment`]. Before this rule an item that failed twice with no
//!   pause or flag ended the whole batch (a 4 Nov batch with $43 and 3 job slots left stopped on one such
//!   item). A usage limit is judged sooner: the first job whose reply says the limit was reached ends the
//!   run at once with [`Stop::UsageLimit`], with no second attempt, and a note gives the reset time.
//! - **Concurrency.** A group is worked by up to `max_concurrency` workers; the next group starts only when
//!   the group before it is done, so an item that depends on another starts after it has finished. The groups
//!   flatten to the plan order, so with one worker the items start exactly in plan order. A wave is at most
//!   `max_concurrency` items of the first group; when the wave is done the drain reads the queue and plans
//!   again, so an urgent item added while a wave ran is ordered before the rest of that group. A reading
//!   made ahead only serves its own job and never decides the order. Landing
//!   and rating go one at a time (a lock), and every model call's cap is held against the budget while it is
//!   in flight, so jobs side by side never start a call past the budget. A call whose cap does not fit beside
//!   the caps held by calls in flight waits for them to end; only when spend has reached the budget
//!   does the run end as [`Stop::BudgetSpent`] (a refused reading holds nothing and never ends it). The first reason to stop ends the run: no worker
//!   starts another job, jobs already started are finished (a failure or a refusal stops no sibling that is
//!   in flight), and the first reason found is the one reported. A worker that panics is not isolated: the
//!   drain ends with the panic once the other workers have finished.
//! - **Read-ahead.** When [`Steps::read_ahead`] is above 0, with one job at a time as with several,
//!   [`drain_concurrent`] also reads, and for a hard job plans ([`Steps::plan_ahead`]), the next items up to
//!   `read_ahead` of them ahead of the batch that is running (`docs/design/async-drain.md` section 4). It
//!   reads an item ahead only when the paths the plan says it touches are disjoint from every job of the
//!   running batch that has not finished, by the rule the plan groups by: a path equals another or lies inside
//!   it as a directory, and the shared append-only files (`CHANGELOG.md`, `docs/decisions.md`, `README.md`)
//!   are ignored. An item whose touched paths are unknown is not read ahead. Reads and plans made ahead are
//!   charged to the budget like any other, start only when a read and a run both fit it (or nothing is in flight
//!   and the budget is not yet spent), count against the
//!   job limit, and a reading is run as it is,
//!   never read a second time. *Stale readings:* a landing may change what a reading assumed. When the job
//!   starts, the paths landed since its reading began are compared with the paths the reading touches by the
//!   same rule; on a hit the drain notes it ([`Report::notes`]) and asks [`Steps::recheck`]. If the reading no
//!   longer holds, [`Steps::reread`] makes a fresh one, and a reading whose paths no landing touched is used
//!   as it is. How many readings are held or being made at once is bounded by [`Steps::read_ahead`]. With
//!   `read_ahead` 0 nothing is read ahead and the drain behaves as it always did. [`drain`] reads each item
//!   at its turn, because its steps are not `Sync` and so cannot be read from a second thread. The real steps
//!   do not turn this on yet.
//! - **Checks run again after a rebase only when it touched what the candidate changed.** Under the landing
//!   lock, before a verified job lands, the drain asks [`Steps::rebase`] what rebasing the job onto the latest
//!   main moved (`docs/design/async-drain.md` section 6, decision D145, build job 7). The pure
//!   [`rebase_needs_recheck`] decides: yes when a path the rebase touched overlaps a path the candidate changed
//!   (the rule of [`stale_paths`]) or is a `Cargo.toml` or `Cargo.lock` at any depth; otherwise the job lands
//!   with no checks run again. The checks are [`Steps::rerun_checks`], with [`Steps::rerun_cap`] held against
//!   the budget first (a cap that fits only once the calls in flight end is waited for); once spend has
//!   reached the budget the run ends as [`Stop::BudgetSpent`] without a failure counted. A re-check that fails is owed again on the landing retry (the branch is then already moved, so
//!   `rebase` answers [`Rebased::Unchanged`]), and a job that fails it twice ends like any landing that fails
//!   twice. Every rebase that moved a branch is counted, and so is every one that needed a re-check: the share
//!   is [`Report::rebases`] and a line in [`Report::notes`] naming the rule. It is kept for the run only. With
//!   one job at a time nothing changes unless `rebase` answers `Moved`. The real steps keep the default
//!   `Unchanged` until the drain wiring of the landing rebase exists, so the share is not measured in a live
//!   drain yet; a rebase conflict is that wiring's matter.
//! - **The pass reads unread requests that are underspecified.** An unread request whose own words give no
//!   acceptance (or no rung) is read first, within the budget and job limit, and planned again from its
//!   reading. If the plan is still incomplete it is refused with the reason, so the queue
//!   does not fill with unread items that are refused merely for being unread; one that is specified after
//!   its reading runs without a second reading. [`plan`] runs the same pass for `athena plan` and works
//!   nothing, so its `--budget` only has to fit each read's cap, not a run after it.
//! - **A read request stays queued.** A request is open until it is run or closed. One that `athena plan` (or
//!   a person) has read waits in state proposed and is still in the queue, marked read, when its latest
//!   stored reading passes the text-only reading checks (`check_reading_text`; the check of the deliverable
//!   paths against the repository is not repeated): [`drain`] runs it without reading it again, in plan
//!   order, and a second `athena plan` lists it again. This holds for a request queued with `ask --later`
//!   or by the steward or Hestia, as for any other. A proposed request with no stored reading (its reader
//!   failed, or both its readings were refused) is queued unread: the drain reads it in plan order, runs it
//!   when the reading is accepted, and skips it after two empty reads in one drain. A request whose last two
//!   reads were refused by the same reading rule (no read that ended otherwise between them) is set aside as
//!   needing rewording instead ([`Steps::set_aside`], derived from the stored reader invocations): it is
//!   not read in this drain or a later one, and the drain closes it with the recorded reason "deemed
//!   impossible as worded" ([`Steps::deem_impossible`]; `athena plan` lists it with the refusal reason and
//!   writes nothing), and goes on to the next item. A person asks again with the request reworded; a request
//!   therefore has at most two refused reads over its whole life. Two kinds of proposed request wait
//!   for a person to run `athena go` and are left out of the queue: one whose stored reading fails a
//!   reading check, and one that was read again after a settings change with a changed scope (a reading
//!   from `athena correct` is not held back). Only a request that was declined, is running, or has ended,
//!   and one on another channel, is also left out ([`athena_core::steward::queued_work`]).
//! - **An interrupted job is retried.** A job that was dispatched, has no closing record and has no process
//!   working on it (a machine restart killed it) is listed as work like a queued request, on a drained
//!   channel only ([`athena_core::steward::interrupted_work`]). Its first attempt is `athena retry`, which
//!   reads the request again as a new job; that job is then run. The interrupted job is left as it is, but a
//!   job that a retry already names is not listed again. A job whose process is still running is never
//!   listed: a process counts as working on the job when the registry has it or the job lock is held
//!   ([`athena_core::Athena::worked_on`]).
//!   A job held for low disk space after its candidate was built (see "Low disk holds a job") is listed the
//!   same way, so the next pass resumes it with no one running `athena retry`.
//! - **The in-flight table.** The real steps keep a local file, `in-flight.json` in the state directory, with
//!   one row per job being worked: job id, stage and worktree ([`InFlight`]). The stage is reported by the run
//!   itself where it enters a stage (`athena_core::state::StageSink`, called by `Athena::go_with_stages`):
//!   producer (again on every send-back after a failed self-check), checks, verifier, and landing. The drain
//!   matches no output text to choose a stage. The worktree is the producer's live work tree
//!   (`StateDir::work_dir`), not the kept work of a timed out job. A rejected or failed job's row waits for
//!   its retry: the retry's reading moves the row to the new job and keeps its stage, and the retry's
//!   producer then sets it to producer again. The row is removed when the item's work ends, and after a
//!   landing. The drain reads the file at its start and states what it does with each row left by an earlier
//!   run ([`Report::notes`], [`Steps::in_flight`], decided by [`athena_core::steward::leftover_row_outcome`] on
//!   the same tests as the interrupted-job listing): a row of an interrupted job says "this drain retries it
//!   as a new job"; every other row is left in the table with the reason (a process still works on the job,
//!   the job has no record or is not interrupted, a retry already exists and is named, or the request is on a
//!   channel the drain does not work). When the retry is read, a second note names the recovery ("job J was
//!   at stage S; retried as job X", [`Steps::recovered`]), so a killed drain's leftovers are explained and
//!   retried once, never twice. A missing file is empty. A file that cannot be read is moved aside to
//!   `in-flight.json.corrupt`, noted, and the drain goes on. A write that fails is a warning line, never a
//!   job failure. The row type and file name live in `athena_core::state` so `athena status` reads the same
//!   rows: an interrupted job's status line names the stage its row holds and why the job is interrupted.
//! - **Root cause of the unexplained leftovers.** A job run's lifetime is tied to the process that launched
//!   it: when that drain is killed (for example when its container is reclaimed) the jobs it had dispatched
//!   stay dispatched and its rows stay in the table. The drain relaunched afterwards already retried the
//!   interrupted jobs, but it only noted the rows ("not acted on") and never said which row led to which
//!   retry or why a job was left, and `athena status` showed "interrupted" with no stage or reason. Whether
//!   a process works on a job was judged by the registry alone, so a live job between two agent calls (no
//!   registry process, job lock held) looked dead and a second drain would have retried it. The drain and
//!   status now ask [`athena_core::Athena::worked_on`] (a registry process, or a held job lock). The channel
//!   filter of the interrupted-job listing (`DRAINED_CHANNELS`: the steward's and `ask --later`'s requests)
//!   is unchanged.
//! - **A pull request waiting on checks is not a failure.** The landing waits while any check run on the pull
//!   request head is queued or in progress, and a poll that turns green merges in the same locked step: the
//!   one land call polls the checks and merges as soon as they are green (including after a merge the host
//!   refused for its repository rules before every check finished), so the job is [`Landing::Landed`] and
//!   is not left for a later call. Only a poll that ends with the pull request still open and its checks
//!   pending is [`Landing::Waiting`]: the job line says `waiting to merge`, the item is not tried again and
//!   does not count as a failure, and the run goes on to the next item. `athena land --pr` merges
//!   it once the checks have finished.
//! - **A verified job's merge belongs to its state, not to the run that opened its pull request.** Root
//!   cause of verified jobs left unmerged: the work list a run builds when it starts ([`Steps::queue`], from
//!   `approved_work`, `queued_work` and `interrupted_work`) lists only jobs that still have something to
//!   run, so a job that passed verification and then waited on its pull request was in no later run's list.
//!   [`drain_with`] now sweeps ([`Drain::sweep_unmerged`]) three times, with the jobs [`Steps::unmerged`]
//!   lists (`athena_core::steward::landable_work`, built from the job's state and pull-request link, never
//!   from the queue): at the start, before any new work; between waves, before each wave after the first;
//!   and after the last item. Each job goes through the ordinary landing step and is never run again; one
//!   that stays unlanded is a note with its job id. The start sweep looks once at each pull request; the end
//!   sweep waits for the first pull request that was not polled in this run, once, and looks once at the
//!   rest. `queue()` is unchanged: it feeds the plan that orders new work, and a verified job needs no plan.
//! - **A pull request that turns green during a run is merged between jobs, not at the end of the run.** Root
//!   cause of the delay (pull request 727 had every check green at 18:59 UTC on 18 December and was still
//!   unmerged at 22:51 UTC): the sweep ran only at run start and run end, so a pull request that turned green
//!   while the queue worked other jobs waited for the whole run to end, and the fix it carried (urgent
//!   requests picked up at the next job) was held behind unrelated jobs. The between sweep runs before each
//!   wave after the first (one job under `drain`, up to `max_concurrency` under `drain_concurrent`), never
//!   after the last wave (the end sweep follows it). It is one look at each pull request
//!   ([`Steps::land_once`]): a pending one is left for the next sweep, is not a failure and delays no job. It
//!   leaves a blocked job (its retry runs [`Steps::run`]), a job already landed or not landed in this run, and
//!   the jobs of the wave that just ran (their own landing poll ended moments ago); the next between sweep
//!   and the end sweep look at those.
//! - **Stop at a job boundary.** [`Steps::stop_requested`] is asked before every job. A job that has started
//!   is finished (landed and rated) and no further job starts: [`Stop::Requested`]. Nothing is killed.
//!
//! - **Athena rebuilds itself after landing its own code.** A landing that changed `crates/`, `xtask/`,
//!   or any other path in [`BUILD_PATHS`] ([`touches_build`]) leaves the installed binary behind the
//!   checkout, and the next config read or landing could fail on it. So before the next job starts, the loop
//!   calls [`Steps::rebuild`] (the real one runs `setup.sh` in the checkout, which builds from the landed tree
//!   and installs the binary). If that fails the run ends with [`Stop::RebuildFailed`] and
//!   [`Report::rebuild_output`] holds the build output. If it succeeds the pass ends with [`Stop::Rebuilt`] and
//!   [`Report::restart`] holds what is left of the budget and job limit; [`follow_restart`] hands those to the
//!   new binary (`athena drain` again, see [`reexec_args`]), which carries on with the queue. A stop asked for
//!   meanwhile wins, and a run with no budget or no job limit left ends as such instead of restarting.
//!   The installed build is compared with the checkout before the loop continues or restarts, not only when
//!   a landing's path list names a build path: after every landing, after each rebuild and once more before
//!   the restart, [`Steps::build_stale`] asks the start check's own rule
//!   ([`athena_core::status::stale_build_line`]) of the installed binary. A build that is behind is rebuilt
//!   (at most twice per check), so a restart never meets the start check's refusal; a build still behind
//!   after the second rebuild ends the run as [`Stop::RebuildFailed`] with the reason in
//!   [`Report::rebuild_output`], and nothing restarts.
//!   The closing summary covers the whole run, not the last pass: [`run_pass`] writes the run's tallies so
//!   far (landed, spend, job lines, notes, rebases, improvement turns, the rating; see [`Carried`]) to
//!   `drain.carry` in the state directory ([`carry_file`]) before the re-exec, and the continuing process
//!   takes the file and adds it to its own [`Report`] ([`Carried::apply`]). The budget and job limit handed
//!   on are still only what is left, so the carry never counts spend twice against them; the report's
//!   budget is the whole run's. [`guarded`] removes a carry when the start is not the drain's own exec, so a
//!   fresh drain starts at zero. The plan, the queue and the waiting proposals stay those of the last pass.
//! - **A landed config the running build cannot read is not a failure.** Right after a landing the drain asks
//!   [`Steps::config_after_landing`]. The config was readable when the run started, so if it is not now, the
//!   landing added something only a newer build understands (a new key, for instance). The job stays
//!   `landed`, no failure is counted, and the run ends with [`Stop::NeedsReinstall`] before another item
//!   starts; a note carries the read error and says to reinstall Athena and run the drain again. If a rebuild
//!   runs after that landing, the new binary reads the config and the stop is [`Stop::Rebuilt`].
//!   The root cause was that a landing never checked that the running build can read the config it lands, and
//!   the first fix stored the fact only as the stop reason, which keeps the first reason found: another
//!   worker's earlier stop hid it, and the page was rated against the unreadable config. The fact is now kept
//!   in the state: while it is set, no rating is taken, and the
//!   report ends with [`Stop::NeedsReinstall`] and the note whatever stop was stored first (only a failed
//!   rebuild keeps its own stop). A stored [`Stop::Rebuilt`] becomes a reinstall too, because that rebuild ran
//!   before the landing. `athena land` asks the same question (`JobConfig::unreadable_at`) of the merged
//!   commit.
//!
//! The loop ([`drain`]) holds every rule and calls the world through [`Steps`], so tests drive it with a
//! stub and no model, no GitHub and no network:
//!
//! - **Rate after landing.** A rating is only requested after a landing in this run, and the rating line
//!   records that it was ([`RatingLine::after_landing`]). A run that landed nothing never reports "target
//!   met": it shows the last recorded rating, marked as not taken after a landing, and says the page is
//!   unchanged.
//! - **Budget.** Every model call is guarded: the money already spent, by what the calls actually cost and not
//!   by what they were expected to cost, must be below the budget ([`Budget::fits`]). A call may start while
//!   spend is below the budget: beside calls in flight it must also fit with their caps held, and a call that
//!   starts with nothing in flight may cost more than what is left. So spend can pass the budget by at most
//!   what one such call costs over what was left, and only spend reaching the budget ends the run as
//!   "budget spent". That covers a job's reading, its run, the re-reading of a retry, and the rating. A
//!   request whose reading spends the last of the budget is left read and not run.
//! - **A rating alone does not end the run.** "Target met" needs two more things, both by code:
//!   1. *An outcome-changing landing.* A rating after landings that touched only other paths (for example
//!      docs or the loop's own code) rates a page that did not change. At least one landing in the run must
//!      have changed a path in [`OUTCOME_PATHS`]: `studies/`, the site generator (`xtask/`) or the publish
//!      workflow. Otherwise drain keeps running and the report says the landing did not change the outcome
//!      ([`Report::outcome_changed`]). The paths come from the landed job's candidate record.
//!   2. *A source check of all page text.* A reader who sees only the page cannot catch a wrong fact, so
//!      [`Steps::check_page`] must pass. The real check first runs the model-free floor
//!      ([`model_contradictions`] over each study's `model.json`), then reads every file of every study at the
//!      head commit except the structural ones (`athena_core::pin::STRUCTURAL_FILES`: the pin and the rule
//!      results) against that study's pinned source with one model call per study
//!      (`athena_core::Athena::check_study_text`). That covers `claims.json`, `intro.json` (intro, transition
//!      and glossary) and any text file added later. A contradicted or omitted statement fails it. So does a
//!      `behavior` problem: the checker also traces the study's model (`model.json`: states, where transitions
//!      end, every event that changes a counter, rules and their waivers) through the pinned code, and
//!      compares the page's rules with each other. Quote existence was not enough: an independent reader
//!      scored the page 3 where Athena's own check allowed 4, four times running, and found model errors
//!      (a reopened backlog item shown as finished although the source returns it to Queued, a counter
//!      that missed a failed close freeing the place, a red-PR rule contradicting a waiver on the same page).
//!      When it fails, drain keeps running and the report names the statement ([`Report::held_back`]).
//!
//!   The source check is a model call per study, so it is guarded like the others: the reserve is
//!   [`Steps::check_cap`] (the verifier's cap times the number of studies), it must fit the budget by the same
//!   rule or drain stops as "budget spent" once spend has reached it, and what the calls cost is added to the spend ([`Check::cost`]).
//! - **Retry.** An item gets two attempts (an interrupted job's first attempt is its retry, see above). After a rejected or failed run the second attempt reads the job
//!   again with `athena retry`, then runs it. The retry's producer starts from the base, except after a
//!   rejection with every check passed and either only content criteria unmet or no unmet criterion and only
//!   documentation findings blocking, when it starts from the rejected
//!   candidate (`athena_core::reading::qualifies_for_tree_retry`). A run that ended any other way (no outcome, blocked) leaves
//!   the job proposed or blocked, which `athena retry` refuses, so the second attempt runs the same reading
//!   again. After a run that passed but did not land, it lands again. Two failures stop the loop, naming the
//!   item.
//! - **A stale job is carried once.** A job that was verified and then closed `stale` (governed content
//!   changed on the branch before it could land) is read again with `athena retry` when
//!   [`Steps::stale_changes`] says its kept candidate can be merged onto the tip: the retry merges it, checks
//!   it and verifies it again on the merged tree, with no producer run unless the merge conflicts, and lands
//!   it by the same rule as any job. The drain notes whether the governed files that changed on the branch
//!   overlap the job's files (the rule of [`stale_paths`]); the retry is the same either way. It uses the
//!   item's second attempt, and a stale attempt is not counted toward the line's hold on its way to that
//!   retry. A second stale outcome ends the item as failed. Without `stale_changes` (the default) a stale job
//!   is not read again, as before.
//! - **A configuration change.** A reading stays valid across a change that does not bear on it (for
//!   example `[parallel] max_concurrency`; see `athena_core::run::GoResult::Reread`). When a relevant change
//!   makes `athena go` read the job again, drain accepts the new reading if its scope (capability, class
//!   of work, deliverables) is unchanged and runs it in the same drain. If the scope changed, the item is
//!   left queued with the reason (outcome `needs accepting`, plus a note); that is not a failure and stops
//!   nothing.
//! - **Interrupted jobs give up their build directories.** At the start of a drain and before each run, drain
//!   removes `target/` of every job that is dispatched with no closing record, has no process in the registry
//!   and whose job lock is free ([`athena_core::disk::reclaim_interrupted_targets`]). Work trees, kept
//!   candidates, resume marks and records stay, so the retry resumes as before. A job that another command is
//!   running keeps its build directory. The sweep reads the records once per call; a job another command
//!   dispatches in that instant is protected by its job lock. This is [`Steps::reclaim_interrupted`].
//! - **Low disk holds a job.** When free disk space is below `[disk] min_free_gb` (default 10) at dispatch,
//!   before the producer (after the baseline checks), before the checks or before the verifier, even after idle jobs' build directories are removed,
//!   `athena go` returns [`athena_core::disk::LowDisk`]. The item ends held (outcome `environment: low disk`,
//!   with the free and required amounts, plus a note); that is not a failure, uses no attempt, and stops
//!   nothing. A hold at dispatch leaves the job queued, and a later drain runs it. A hold before the producer
//!   leaves the job dispatched with no candidate and no resume mark; the next pass retries it from the start,
//!   with the producer never having run. A hold after the candidate
//!   was built leaves the job dispatched with no process, so the next pass lists it as interrupted and
//!   resumes it from its kept candidate by itself, with no planner or producer run and no one running `athena
//!   retry`. That skips the rebuild only while the main branch has changed nothing outside `records/` since
//!   the job's base; otherwise the retry plans and produces again, as any retry does. Space that stays short
//!   holds the job again.
//! - **A build-slot wait holds a job.** Each local check takes one of `[drain.pipeline] max_check_slots` build
//!   slots ([`athena_core::slots`]). A check that waits longer than `build_wait_s` (default 1800) makes `athena
//!   go` return [`athena_core::disk::SlotWait`]. The item ends held (outcome `environment: build slot wait`, not
//!   `environment: low disk`, plus a note); that is not a failure, uses no attempt, and stops nothing. The job
//!   stays dispatched with no process and its kept candidate, so the next pass lists it as interrupted and
//!   resumes it by itself.
//! - **A wait for the build folder holds nothing.** `[parallel] max_concurrency` bounds the jobs a drain runs
//!   side by side; the build-folder slot (`athena_core::disk::BuildFolder`) bounds the builds: only one job
//!   at a time holds a job build folder, since the disk fits one. A second job reads and plans, and `athena
//!   go` then waits inside its run for the folder to be freed, before the producer builds. The drain sees
//!   one blocking `go` call: the item is neither held for low disk nor failed while it waits, and a worker
//!   stays busy for the wait. At dispatch, free space that falls short only because the holder's folder is
//!   in use does not hold the item. The drain's own rebuild after a landing builds the checkout's folder
//!   outside the slot.
//! - **A short budget holds a job.** A job's own budget (`[budget] job_usd`) must cover everything still to run
//!   (`athena_core::reading::budget_reserve`). When it does not, `athena go` returns
//!   [`athena_core::reading::BudgetShort`] before spending anything. The item is left queued (outcome
//!   `budget short`, with the shortfall and the config line, plus a note); that is not a failure, is not
//!   retried, and the next item runs. The hold is made at admission (the read of a queued item, or the read made
//!   again with its earlier spend) and at dispatch (a job whose reader left too little for the planning rounds,
//!   the producer and the verifier). A correction and the read after a configuration change spend the reader
//!   only; the dispatch that follows judges the job before any other spend.
//! - **In-limit proposals are approved, approved jobs are worked.** An open proposal whose rung the role that
//!   raised it may change itself (its newest recorded definition decides; a role with no recorded definition
//!   has no limit) is approved as `athena approve-work` would, which reads the job and records the decision.
//!   Jobs that a work decision records as approved and that are still in state proposed are run, once, without
//!   a second reading; a closed job is never picked up again. An approval is a model call, so it is guarded by
//!   the budget and the job limit like any other. An approved job is not worked first: it enters the plan
//!   like any other item (a job approved in this pass gets its plan entry right after the approval) and is
//!   ordered by the same rules, dependency, then priority, then rung, then age. Its priority is normal unless
//!   a priority record (`athena priority`), the job's own words or the standing instruction of the role that
//!   raised it (a `Priority: <level>` line) say otherwise ([`athena_core::plan::proposal_priority`]), so an
//!   urgent queued request is worked before an old proposal, and the job limit and budget apply to it as to
//!   the rest.
//! - **People decide the rest.** Rejecting a proposal, and approving one above its role's limit (or from an
//!   unknown role), stay with people. Such proposals are listed as waiting, and [`Steps`] has no way to reject
//!   one or to approve one that is not in limit.

use athena_core::audience::{LivePage, Page, Target};
use athena_core::disk::StopCause;
use athena_core::gh::{Checks, GhCli, PrReport};
use athena_core::land::{Dispatched, StaleChanges};
use athena_core::plan::{JobEnd, Plan, PlanEntry, Refusal, shared_path};
use athena_core::pr::LinkState;
use athena_core::scope_guard::{Deemed, HoldStage};
use athena_core::state::{Stage, StageSink};
pub use athena_core::status::{BUILD_PATHS, touches_build};
use athena_core::store::Records;
use athena_core::{Athena, Ui, steward, work_decisions};
use athena_data::JobId;
use athena_data::records::{AcceptedBy, OutcomeState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The rating at which the page counts as good enough, unless the user says otherwise.
pub const DEFAULT_TARGET_RATING: u8 = 4;

/// The most jobs one drain starts, unless the user says otherwise.
pub const DEFAULT_MAX_JOBS: u32 = 5;

/// How many times one item is tried before the loop gives up on it.
const ATTEMPTS: u32 = 2;

/// How many times one check of the installed build builds it ([`Drain::rebuild_current`]): a second build
/// covers a head that moved during the first, and a build still behind after that ends the run.
const REBUILDS: u32 = 2;

/// What the user set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// The most money to spend on model calls in this run, in US dollars.
    pub budget_usd: f64,
    /// The rating, from 1 to 5, at or above which the target is met.
    pub target_rating: u8,
    /// The most jobs to start. A retry of an item is a job.
    pub max_jobs: u32,
}

/// The most one model call of each kind may cost: the caps in `athena.toml`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caps {
    pub read: f64,
    pub run: f64,
    pub rate: f64,
}

/// What the budget says to a call that is about to start: see [`Budget::room`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    /// What is spent, plus the caps in flight, plus this cap is within the budget, or nothing is in flight and
    /// what is spent is below the budget: the call may start.
    Fits,
    /// What is spent is below the budget, but the cap does not fit beside the caps of calls still in flight
    /// (so some are in flight). Once those calls end it fits, or the budget is spent, by what they cost.
    Wait,
    /// What is spent has reached the budget. No call that ends can change that, so the run stops.
    Short,
}

/// Money spent against a budget. What is added is what a call cost, which may be more than its cap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Budget {
    total: f64,
    spent: f64,
    /// Caps reserved by calls that are in flight and have not yet reported their cost. With one job at a time
    /// this is zero whenever a call is about to start. A call that does not fit beside them waits for them
    /// ([`Budget::room`]); it is the spend reaching the budget, not these, that ends the run.
    held: f64,
}

impl Budget {
    pub fn new(total: f64) -> Budget {
        Budget {
            total,
            spent: 0.0,
            held: 0.0,
        }
    }

    /// The slack allowed in a comparison, so float residue does not decide it.
    const EPS: f64 = 1e-9;

    /// True when no call is in flight (what is held is zero, to the tolerance).
    fn idle(&self) -> bool {
        self.held <= Self::EPS
    }

    /// True when what is spent has reached the budget.
    fn spent_up(&self) -> bool {
        self.spent >= self.total - Self::EPS
    }

    /// Whether a call capped at `cap` may start: either what is spent, plus the caps of the calls in flight,
    /// plus this cap does not exceed the budget; or nothing is in flight and what is spent is still below the
    /// budget. The second case lets one call that starts alone cost more than what is left, so the budget is
    /// spent up to the last call and not left over; a call beside others never starts past the budget.
    pub fn fits(&self, cap: f64) -> bool {
        self.spent + self.held + cap <= self.total + Self::EPS || (self.idle() && !self.spent_up())
    }

    /// Whether a call capped at `cap` may start now, must wait for calls in flight, or can never start.
    /// [`Room::Short`] only once what is spent has reached the budget. Money only goes out when a call ends,
    /// so that cannot change; [`Room::Wait`] can, because it means caps are held by calls in flight.
    pub fn room(&self, cap: f64) -> Room {
        if self.fits(cap) {
            Room::Fits
        } else if self.spent_up() {
            Room::Short
        } else {
            Room::Wait
        }
    }

    pub fn add(&mut self, cost: f64) {
        self.spent += cost.max(0.0);
    }

    /// Reserves the cap of a call that is starting, so a call running beside it counts it in [`Budget::fits`].
    pub fn hold(&mut self, cap: f64) {
        self.held += cap;
    }

    /// Gives a reservation back once the call has ended and its real cost was added.
    pub fn release(&mut self, cap: f64) {
        self.held = (self.held - cap).max(0.0);
    }

    pub fn spent(&self) -> f64 {
        self.spent
    }
}

/// A queued request the loop may work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub job: String,
    pub title: String,
    /// True when the job was already read (a job waiting in state proposed whose stored reading passes the
    /// reading checks, or an approved job), so it is run without a reading. A proposed request with no stored
    /// reading is not marked read: the drain reads it. A retry after a failed run still reads again.
    #[serde(skip)]
    pub read: bool,
    /// True when the job was interrupted (dispatched, no process, no closing record): its first attempt is
    /// `athena retry`, not a reading of the request.
    #[serde(skip)]
    pub interrupted: bool,
}

impl Item {
    /// A queued request that has not been read.
    pub fn queued(job: &str, title: &str) -> Item {
        Item {
            job: job.into(),
            title: title.into(),
            read: false,
            interrupted: false,
        }
    }
}

/// An open proposal. It is waiting for a person unless its rung is within its role's limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Waiting {
    pub id: String,
    pub title: String,
    pub rung: String,
}

/// What is in the queue when the loop starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueueView {
    /// Jobs to work: approved jobs already read, then queued requests.
    pub items: Vec<Item>,
    /// Open proposals above their role's limit, or from an unknown role: they need a person.
    pub waiting: Vec<Waiting>,
    /// Open proposals within their role's limit: the loop approves them.
    pub approvable: Vec<Waiting>,
    /// The fleshed-out plan entry of each open request, oldest first (see [`athena_core::plan`]). The loop
    /// plans them together and works their items in plan order. An item with no entry keeps its place ahead
    /// of the planned items.
    pub plan: Vec<PlanEntry>,
}

/// The result of approving a proposal: the job that carries it out, which is read and waits to run.
#[derive(Debug, Clone, Default)]
pub struct Approval {
    pub job: Option<String>,
    pub cost: f64,
    pub error: Option<String>,
}

/// What to read: a queued request for the first time, or a failed job again (`athena retry`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOf<'a> {
    Queued(&'a str),
    Retry(&'a str),
}

/// The result of a reading.
#[derive(Debug, Clone, Default)]
pub struct Read {
    /// The job that was read; a retry is a new job. None when the reading could not be made.
    pub job: Option<String>,
    pub cost: f64,
    /// Whether a capability fits, so the job can run.
    pub runnable: bool,
    pub error: Option<String>,
    /// True when the read was refused before any money was spent because the job's budget does not cover
    /// the whole path ([`athena_core::reading::BudgetShort`]). The error says by how much. The item is left
    /// queued: it is neither a failure nor tried again in this run, and the next item runs.
    pub held: bool,
}

/// The result of running a job to its end.
#[derive(Debug, Clone, Default)]
pub struct Run {
    /// None when the job did not reach an outcome.
    pub outcome: Option<OutcomeState>,
    pub reason: String,
    pub cost: f64,
    /// True when the job was read again and the new reading's scope differs from the one it replaces, so it
    /// is not run until a person accepts it. The job is still proposed: it is neither retried nor counted as
    /// a failure.
    pub needs_accepting: bool,
    /// True when the job was held for lack of free disk space (`environment: low disk`), because no build
    /// slot came free in time (`environment: build slot wait`), or because the job's budget does not cover
    /// the whole path still to run (`budget short`). The job is not retried in this run and is not counted as
    /// a failure; a later drain runs the same job once space or a build slot is free or the budget is raised.
    pub held: bool,
    /// The job the run ended on, when it is not the job given: a job the plan critic stopped as a misread
    /// is read again as a retry job in the same run, and that job is the one to land or to retry. None
    /// means the job given.
    pub job: Option<String>,
}

/// The paths whose change can change the explainer page: the studies it is written from (`studies/`, the
/// page sources), the site generator (`xtask/`) and the workflow that publishes the page. A landing counts
/// toward "target met" only if it changed at least one path under these.
pub const OUTCOME_PATHS: [&str; 3] = ["studies/", "xtask/", ".github/workflows/pages.yml"];

/// Whether a landing that changed `paths` can have changed the explainer page.
pub fn changes_outcome(paths: &[String]) -> bool {
    paths
        .iter()
        .any(|p| OUTCOME_PATHS.iter().any(|root| p.starts_with(root)))
}

/// What a rebuild did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rebuild {
    /// Athena was built from the landed tree and installed.
    Installed,
    /// The repository is not Athena's own source (it has no `setup.sh`), so there is nothing to rebuild.
    NotApplicable,
}

/// What is left of a run that stopped to rebuild: the new binary continues with this.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Restart {
    /// The budget not yet spent, in US dollars.
    pub budget_usd: f64,
    pub target_rating: u8,
    /// The job limit minus the jobs this pass started.
    pub max_jobs: u32,
}

impl Restart {
    pub fn limits(&self) -> Limits {
        Limits {
            budget_usd: self.budget_usd,
            target_rating: self.target_rating,
            max_jobs: self.max_jobs,
        }
    }
}

/// The file, in the state directory, that carries a run's tallies across the re-exec of a rebuild
/// ([`run_pass`]). It sits beside the pid file and the stop file.
pub fn carry_file(state_root: &Path) -> PathBuf {
    state_root.join("drain.carry")
}

/// The arguments the new binary is run with to carry on: `athena drain` with the remaining budget and job
/// limit, and the same rating threshold.
pub fn reexec_args(limits: &Limits, json: bool) -> Vec<String> {
    let mut args = vec![
        "drain".to_string(),
        "--budget".into(),
        format!("{}", limits.budget_usd),
        "--rating-threshold".into(),
        limits.target_rating.to_string(),
        "--job-limit".into(),
        limits.max_jobs.to_string(),
    ];
    if json {
        args.push("--json".into());
    }
    args
}

/// The result of landing a verified job through the pull-request path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    /// Merged and verified: the change is on the default branch. `changed` is every path the change touched.
    Landed { changed: Vec<String> },
    /// Anything short of that, with why. An open pull request is not a landing.
    NotLanded(String),
    /// The pull request is still open with its checks pending when the land step's poll ends: not a failure.
    /// A poll that turns green merges in the same locked step and is [`Landing::Landed`], never this. The
    /// drain reports the job as waiting to merge, does not retry the item, and goes on to the next item. The
    /// merge is not tied to this run: the sweeps ([`Drain::sweep_unmerged`]) before each later wave and at the
    /// end of the run look once more, and the next run's start sweep lands the job once every check has
    /// finished, as does `athena land --pr`.
    Waiting(String),
}

/// A job that passed verification and whose pull request is not merged: [`Steps::unmerged`] lists it so the
/// drain lands it. It is never run again, unless it is blocked, when its landing is retried first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmerged {
    pub job: String,
    pub title: String,
    /// The job is blocked: the sweep retries its landing with [`Steps::run`] (no model call) before it lands.
    pub blocked: bool,
    /// Older verified jobs on the same line of work. Only `job`, the newest, is landed; these are noted.
    pub also: Vec<String>,
}

/// The result of one audience rating of the live page.
#[derive(Debug, Clone, Default)]
pub struct Rate {
    pub rating: Option<u8>,
    pub cost: f64,
    pub error: Option<String>,
}

/// The result of checking the page against the pinned source, which a rating cannot do: a reader who sees only
/// the page cannot tell that a fact on it is wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub passed: bool,
    /// What the check found, or what it covered when it passed.
    pub detail: String,
    /// What the check's model calls cost, in US dollars; zero for a check that made none.
    pub cost: f64,
}

impl Check {
    pub fn pass(detail: impl Into<String>) -> Check {
        Check {
            passed: true,
            detail: detail.into(),
            cost: 0.0,
        }
    }

    pub fn fail(detail: impl Into<String>) -> Check {
        Check {
            passed: false,
            detail: detail.into(),
            cost: 0.0,
        }
    }

    /// The same check, with what its model calls cost.
    pub fn costing(self, cost: f64) -> Check {
        Check { cost, ..self }
    }
}

/// The world the loop acts on. Every method that can spend money says what it cost.
pub trait Steps {
    fn caps(&self) -> anyhow::Result<Caps>;
    fn queue(&self) -> anyhow::Result<QueueView>;
    /// The latest rating recorded before this run, if any. It is stale: never a result of this run.
    fn previous_rating(&self) -> Option<u8>;
    fn read(&self, what: ReadOf<'_>) -> Read;
    /// Approves an in-limit open proposal by its id, as `athena approve-work` does. Refuses one that is not.
    fn approve(&self, proposal: &str) -> Approval;
    fn run(&self, job: &str) -> Run;
    /// Removes the build directories of interrupted jobs (dispatched, no process, free job lock), keeping their
    /// work trees and candidates. It is asked at the start of the drain and before each run, so interrupted jobs
    /// do not hold the disk. The default removes nothing, as for steps that have no state directory.
    fn reclaim_interrupted(&self) {}
    fn land(&self, job: &str) -> Landing;
    /// Lands `job` with one look at its pull request's checks and no wait: a green pull request merges, a
    /// pending one is [`Landing::Waiting`] at once. The sweep of unmerged jobs uses it so that a pending pull
    /// request cannot hold up new work. The default is [`Steps::land`].
    fn land_once(&self, job: &str) -> Landing {
        self.land(job)
    }
    /// The verified jobs whose pull request is unmerged, oldest first ([`Unmerged`]): the work a run
    /// started earlier left. Asked by the sweeps at the start of a run, before each wave after the first, and
    /// at the end of the run. The default lists
    /// none, as for steps with no records.
    fn unmerged(&self) -> Vec<Unmerged> {
        Vec::new()
    }
    /// Why the configuration at the branch head cannot be read, asked only right after a [`Landing::Landed`].
    /// The configuration was readable when the run started, so a landing that makes it unreadable has brought
    /// in something this build does not understand (a key or section from a newer Athena). The default is
    /// that it can be read, as for steps with no configuration.
    fn config_after_landing(&self) -> Option<String> {
        None
    }
    fn rate(&self) -> Rate;
    /// Checks every text input of the page against the pinned source, with a model call per study. It is asked
    /// only when a rating reaches the target after a landing that changed the outcome, and the target is met
    /// only if it passes. It reports what it cost in [`Check::cost`].
    fn check_page(&self) -> Check;
    /// The most [`Steps::check_page`] may cost: the cap of one call times the number of studies it checks. The
    /// loop asks the budget for this much before it calls the check.
    fn check_cap(&self) -> f64;
    /// Builds and installs Athena from the tree a landing just advanced, the steps of `./setup.sh`. It is asked
    /// after a landing that touched [`BUILD_PATHS`] or that left the installed build behind the checkout
    /// ([`Steps::build_stale`]), and a second time when the first build left it behind. An error is the build
    /// output. The default builds nothing, as for a repository that is not Athena's own source.
    fn rebuild(&self) -> Result<Rebuild, String> {
        Ok(Rebuild::NotApplicable)
    }
    /// The stale-build line when the installed build is behind the checkout for [`BUILD_PATHS`], the same
    /// rule the start check applies ([`athena_core::status::stale_build_line`]), here applied to the installed
    /// binary. The drain asks it after a landing and before a restart, so a run never carries on, or
    /// restarts, onto a build older than the code it landed. The default is None: nothing can be built, so
    /// nothing is stale.
    fn build_stale(&self) -> Option<String> {
        None
    }
    /// The plan entry of `job` as the records stand now. The planning pass asks for it after it has read an
    /// unread request, because a reading gives the entry its goal, acceptance and touched paths. None (the
    /// default) keeps the entry the queue view carried.
    fn plan_entry(&self, _job: &str) -> Option<PlanEntry> {
        None
    }
    /// How earlier jobs ended, for the plan's dependency rule: a dependency on a job that was rejected or failed
    /// holds the item unless a landed job is linked to it as its retry. The default is no history, so every
    /// dependency outside the queue counts as done.
    fn job_history(&self) -> Vec<JobEnd> {
        Vec::new()
    }
    /// How many items the plan keeps at urgent and at high (`[priority_caps]`); items over a cap are demoted one
    /// tier in memory when the plan is built. The default is no cap, so the plan follows the items' own tiers.
    fn priority_caps(&self) -> athena_core::plan::TierCaps {
        athena_core::plan::TierCaps::UNLIMITED
    }
    /// The queued jobs whose priority a person set with a priority record. A plan never demotes them. The
    /// default is none.
    fn person_set(&self) -> Vec<String> {
        Vec::new()
    }
    /// Athena's own improvement requests among the queue (the Steward's and Hestia's), which the plan gives a
    /// guaranteed turn: [`athena_core::hestia::improvement_of`]. Only `items` and `cause_jobs` are read; the
    /// drain fills in its own count of dispatches. The default is none, so the plan is the plain one.
    fn improvement(&self) -> athena_core::plan::Improvement {
        athena_core::plan::Improvement::default()
    }
    /// Whether the user asked the loop to stop. It is asked only between jobs, never during one, so a job
    /// that has started is finished (and landed and rated) first. Not asking to stop is the default.
    fn stop_requested(&self) -> bool {
        false
    }
    /// Athena's own housekeeping before the queue is read: the error review backfill and the evidence-label
    /// derivation, so no person has to run `athena hestia review --backfill` or `athena score-jev --derive`.
    /// Returns one summary line for each pass. Both are idempotent, and a pass that fails says so in its line
    /// without stopping the drain. The default runs nothing, as for steps that have no records.
    fn review_passes(&self) -> Vec<String> {
        Vec::new()
    }
    /// How many items ahead of the running batch [`drain_concurrent`] may read (and plan, for hard jobs) while
    /// jobs run, with one job at a time or several. 0 (the default) reads nothing ahead. [`drain`] reads each
    /// item at its turn whatever this says. The real steps keep the default until the drain's pipeline
    /// settings are wired in.
    fn read_ahead(&self) -> u32 {
        0
    }
    /// The most one [`Steps::plan_ahead`] call may cost; held against the budget while it runs.
    fn plan_cap(&self) -> f64 {
        0.0
    }
    /// Plans `job` after it was read ahead, if it is a hard job. `Some` means it is hard and was planned (with
    /// what that cost); `None` (the default) means there is nothing to plan.
    fn plan_ahead(&self, _job: &str) -> Option<Planned> {
        None
    }
    /// Whether the reading of `job`, made ahead, still holds now that the landings in `changed` touched paths
    /// it touches. Asked when the job starts. `true` (the default) keeps the reading.
    fn recheck(&self, _job: &str, _changed: &[String]) -> bool {
        true
    }
    /// A fresh reading of `job` whose earlier reading [`Steps::recheck`] said no longer holds. It must not run
    /// the job. The default refuses, so steps that override `recheck` to say no but cannot read again fail the
    /// job with that reason and never run it on a reading that was found stale.
    fn reread(&self, _job: &str) -> Read {
        Read {
            job: None,
            cost: 0.0,
            runnable: false,
            error: Some("this Steps cannot read an already-read job again".into()),
            held: false,
        }
    }
    /// What an earlier run left in the in-flight table, one line per leftover row, and a line when the file
    /// could not be read. Asked once, at the start of a drain. Each row's line states what the drain does with
    /// it (retries the interrupted job, or leaves the row alone and why); the drain notes the lines. The
    /// default has no table.
    fn in_flight(&self) -> Vec<String> {
        Vec::new()
    }
    /// Told after the retry of the interrupted job `old` was read as the new job `new`: the line to note that
    /// says which stage `old` was in and that `new` took over, or None when `old` left no row. The default
    /// has no table, so it says nothing.
    fn recovered(&self, _old: &str, _new: &str) -> Option<String> {
        None
    }
    /// Told once when the work on an item ends, with the last job the item had (a retry is a new job), so the
    /// table row of a job that did not land can be removed. The default does nothing.
    fn item_over(&self, _job: &str) {}
    /// Rebases `job`'s branch onto the latest main before it lands and says what that moved. Asked under the
    /// landing lock, before [`Steps::land`]. The default does not rebase ([`Rebased::Unchanged`]). The real
    /// steps keep the default until the drain wiring of the landing rebase exists; a rebase conflict is also
    /// that wiring's matter (it holds the job), not this method's.
    fn rebase(&self, _job: &str) -> Rebased {
        Rebased::Unchanged
    }
    /// For `job`, a verified job that went stale: the files its kept candidate changed and the governed files
    /// the branch changed since its base ([`StaleChanges`]), when a retry can merge that candidate onto the
    /// tip. `None` (the default) means the drain does not retry a stale job: it ends as it always did, as
    /// failed after its second attempt. The real steps ask `Athena::stale_changes`.
    fn stale_changes(&self, _job: &str) -> Option<StaleChanges> {
        None
    }
    /// Runs the checks of `job` again after a rebase that touched what its candidate changed. Asked before
    /// [`Steps::land`], and again on the landing retry while the last answer was a failure. It reports what it
    /// cost in [`Check::cost`]. The default passes at no cost.
    fn rerun_checks(&self, _job: &str) -> Check {
        Check::pass("no checks to run again")
    }
    /// The most [`Steps::rerun_checks`] may cost; held against the budget while it runs. It waits for calls
    /// in flight when it fits only once they end. If spend has reached the budget, the checks are not run
    /// and the run ends as [`Stop::BudgetSpent`].
    fn rerun_cap(&self) -> f64 {
        0.0
    }
    /// Which of `jobs` are on a line the scope guard has paused, each with the reason to show: the line, how
    /// to lift the pause and the pause file. Only a pause that still holds counts. The drain asks before it
    /// reads or runs an item, so an item on a paused line is passed over and never fails. The default has no
    /// paused line, as for steps that have no scope guard.
    fn paused(&self, _jobs: &[String]) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Which of `jobs` are on a line the scope guard has only flagged (not paused), each with the reason to
    /// show: the line, the signals and why. Only a flag that still holds counts. Unlike [`Steps::paused`] this
    /// is asked only after an item's last failed attempt and never before a read, so a flagged line is still
    /// dispatched; an item that failed twice on such a line is passed over ([`ItemEnd::Flagged`]) instead of
    /// stopping the batch. A flag alone does not stop the next item, but a flagged line that also has two
    /// attempts that did not land is held ([`Steps::held`]) and its next item is not dispatched. The default
    /// has no flagged line, as for steps that have no scope guard.
    fn flagged(&self, _jobs: &[String]) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Which of `jobs` are on a line that waits for the landing sweep, each with the reason to show: the line
    /// has two attempts that did not land and none accepted, and a verified job of it has an open pull
    /// request, so its next retry is the sweep and running the line again would open a competing pull request.
    /// Asked before an item is read or run, and after its last failed attempt (after the paused check), but
    /// never between an item's verified job and its landing, so an item's own landing retry is not refused.
    /// The item is passed over ([`ItemEnd::Awaiting`]); it is not a failure. A line that failed twice or three
    /// times is not held: it is retried ([`Steps::owe_retry`]), and one that failed `GIVE_UP_ATTEMPTS` (4) times
    /// is [`Steps::impossible`]. The default holds nothing, as for steps that have no scope guard.
    fn held(&self, _jobs: &[String]) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Which of `jobs` are on a line that used up its attempts (`GIVE_UP_ATTEMPTS` that were rejected or
    /// failed), each with the reason to show. The drain closes such a line as deemed impossible
    /// ([`Steps::deem_impossible`]) and does not run it. Asked at the same places as [`Steps::held`]. The
    /// default has none, as for steps that have no scope guard.
    fn impossible(&self, _jobs: &[String]) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Closes the line of `job`, or the set-aside request `job`, with a recorded reason that it is deemed
    /// impossible, and says what was written. An error is a failed write; the drain then passes the item over
    /// with the error shown. The default writes nothing and fails, as for steps that write no records.
    fn deem_impossible(&self, _job: &str) -> anyhow::Result<String> {
        anyhow::bail!("these steps write no records")
    }
    /// Queues the retry the line of `job` is owed, when the line has two or three attempts that did not land
    /// and no open request, and says what it wrote (the new request, which attempt it is, the diagnosis); when
    /// the line already has an open request, names it as the next retry and writes nothing. `None` when the
    /// line is not at the retry stage. The drain reads its queue again before each wave, so the next wave runs
    /// the request, and a run that ends first leaves it standing for the next drain. An error is a failed
    /// write. The default owes nothing, as for steps that have no scope guard.
    fn owe_retry(&self, _job: &str) -> anyhow::Result<Option<String>> {
        Ok(None)
    }
    /// Which of `jobs` are requests set aside as needing rewording, each with the reason to show: no stored
    /// reading, and the last two reads were refused by the same reading rule. The answer is derived from the
    /// stored records each time, so it holds across drains. Asked before an item is read, and after each of
    /// its reads that gave no reading, so a request is read at most twice over its whole life. The drain
    /// closes the request as deemed impossible as worded ([`Steps::deem_impossible`]), which ends it as
    /// [`ItemEnd::Impossible`]; when the close fails, the item is passed over ([`ItemEnd::SetAside`]), stays
    /// in the queue listing with the reason, and the batch goes on to the next item. The default sets nothing
    /// aside, as for steps that read no records.
    fn set_aside(&self, _jobs: &[String]) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Which of `jobs` are structural passes that code health retired because their file is back under every
    /// limit, each with the reason. `go` closes such a request as dropped instead of reading or dispatching it,
    /// and returns an error saying so; this tells that apart from a failure, so the item is passed over once
    /// ([`ItemEnd::Retired`]) and not read again. Derived from the stored records each time. The default
    /// retires nothing, as for steps that read no records.
    fn retired(&self, _jobs: &[String]) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// What rebasing a verified job's branch onto the latest main did, as far as the re-check rule needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rebased {
    /// The branch was already on the latest main, or there was nothing to rebase. Not counted as a rebase.
    Unchanged,
    /// The branch moved. `candidate` is the paths the candidate changed; `touched` the paths the rebase
    /// changed (what main gained since the candidate's base).
    Moved {
        candidate: Vec<String>,
        touched: Vec<String>,
    },
}

/// How many rebases moved a branch in a drain, and how many of them needed the checks run again. Kept in
/// memory for the run and printed in the drain summary; no record is written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RebaseTally {
    pub total: u32,
    pub rechecked: u32,
}

/// The rule behind the share, as the summary line names it.
const RECHECK_RULE: &str = "measured by candidate paths and any Cargo.toml or Cargo.lock";

/// Whether a rebase that touched `touched` needs the checks of a candidate that changed `candidate` run
/// again: some touched path overlaps a candidate path by the rule of [`stale_paths`] (equal, or one holds the
/// other as a directory; the shared append-only files are ignored), or a touched path is a `Cargo.toml` or
/// `Cargo.lock` at any depth, because a manifest change can break a candidate that never touched it.
fn rebase_needs_recheck(candidate: &[String], touched: &[String]) -> bool {
    let manifest = |p: &String| {
        matches!(
            p.rsplit('/').next(),
            Some("Cargo.toml") | Some("Cargo.lock")
        )
    };
    !stale_paths(candidate, touched).is_empty() || touched.iter().any(manifest)
}

/// The file name of the in-flight table and one row of it. They live in `athena_core::state`, so `athena
/// status` reads the same row shape the drain writes.
pub use athena_core::state::{IN_FLIGHT_FILE, InFlightRow};

/// What reading the table found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InFlightRead {
    pub rows: Vec<InFlightRow>,
    /// Set when the file could not be read: where it was moved to, and why.
    pub corrupt: Option<String>,
}

/// The local in-flight table: a file of job id, stage and worktree, rewritten at each stage change. Every
/// update takes one process-wide lock, reads the whole file and writes it back through a temporary file and a
/// rename, so workers of [`drain_concurrent`] do not lose each other's rows.
#[derive(Debug, Clone)]
pub struct InFlight {
    path: PathBuf,
}

static TABLE_LOCK: Mutex<()> = Mutex::new(());

impl InFlight {
    /// The table in the state directory `state_root`.
    pub fn at(state_root: &Path) -> InFlight {
        InFlight {
            path: state_root.join(IN_FLIGHT_FILE),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The rows now. A missing file is an empty table. A file that is not a table is moved to
    /// `in-flight.json.corrupt` and reported in [`InFlightRead::corrupt`]; the rows are then empty.
    pub fn read(&self) -> InFlightRead {
        let _guard = TABLE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        self.load()
    }

    fn load(&self) -> InFlightRead {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return InFlightRead::default(),
            Err(e) => {
                return InFlightRead {
                    rows: Vec::new(),
                    corrupt: Some(format!("{} could not be read: {e}", self.path.display())),
                };
            }
        };
        match serde_json::from_slice::<Vec<InFlightRow>>(&bytes) {
            Ok(rows) => InFlightRead {
                rows,
                corrupt: None,
            },
            Err(why) => {
                let aside = self.path.with_extension("json.corrupt");
                let moved = match std::fs::rename(&self.path, &aside) {
                    Ok(()) => format!("moved to {}", aside.display()),
                    Err(e) => format!("could not be moved aside: {e}"),
                };
                InFlightRead {
                    rows: Vec::new(),
                    corrupt: Some(format!(
                        "{} is not a table of rows ({why}); {moved}",
                        self.path.display()
                    )),
                }
            }
        }
    }

    fn store(&self, rows: &[InFlightRow]) -> anyhow::Result<()> {
        if rows.is_empty() {
            return match std::fs::remove_file(&self.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                _ => Ok(()),
            };
        }
        let temp = self.path.with_extension("json.tmp");
        std::fs::write(&temp, serde_json::to_vec_pretty(rows)?)?;
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }

    fn update(&self, change: impl FnOnce(&mut Vec<InFlightRow>)) -> anyhow::Result<()> {
        let _guard = TABLE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let mut rows = self.load().rows;
        change(&mut rows);
        self.store(&rows)
    }

    /// Writes the row of `row.job`, replacing the one it has.
    pub fn set(&self, row: InFlightRow) -> anyhow::Result<()> {
        self.update(|rows| {
            rows.retain(|r| r.job != row.job);
            rows.push(row);
        })
    }

    /// Gives the row of `old`, if there is one, to `new` with `worktree`, keeping its stage.
    pub fn move_row(&self, old: &str, new: &str, worktree: PathBuf) -> anyhow::Result<()> {
        self.update(|rows| {
            if let Some(at) = rows.iter().position(|r| r.job == old) {
                let mut row = rows.remove(at);
                rows.retain(|r| r.job != new);
                row.job = new.to_string();
                row.worktree = worktree;
                rows.push(row);
            }
        })
    }

    /// Removes the row of `job`, if there is one.
    pub fn remove(&self, job: &str) -> anyhow::Result<()> {
        self.update(|rows| rows.retain(|r| r.job != job))
    }
}

/// The sink the real steps give `Athena::go_with_stages`: each stage the run enters becomes the job's row.
struct TableSink<'a> {
    table: InFlight,
    athena: &'a Athena,
    ui: &'a dyn Ui,
}

impl StageSink for TableSink<'_> {
    fn enter(&self, job: &JobId, stage: Stage) {
        let row = InFlightRow {
            job: job.as_str().to_string(),
            stage,
            worktree: self.athena.state.work_dir(job),
        };
        if let Err(e) = self.table.set(row) {
            self.ui.line(&format!(
                "warning: could not write the in-flight table: {e:#}"
            ));
        }
    }
}

/// What planning a hard job ahead of its turn did ([`Steps::plan_ahead`]).
#[derive(Debug, Clone, Default)]
pub struct Planned {
    pub cost: f64,
    /// Why the job could not be planned. The reading made ahead is then dropped and the job is read again
    /// when it starts.
    pub error: Option<String>,
}

/// A reading made ahead of its job's turn, kept until the job starts.
#[derive(Debug, Clone)]
struct Ahead {
    read: Read,
    /// How many landings had been recorded when its reading began; only later ones can make it stale.
    seen: usize,
}

/// Where the reading of a job comes from when it starts.
#[derive(Default)]
enum Source {
    /// Read it as the drain always did.
    #[default]
    Read,
    /// A reading made ahead, which is run as it is.
    Given(Read),
    /// A reading made ahead that no longer holds: read the job again with [`Steps::reread`].
    Reread,
}

/// The shared append-only files that many jobs edit. The plan does not group by them
/// (`athena_core::plan`'s `SHARED_APPEND_ONLY`), so neither does read-ahead.
const SHARED_APPEND_ONLY: [&str; 3] = ["CHANGELOG.md", "docs/decisions.md", "README.md"];

/// The paths that count when comparing two sets: without the shared append-only files.
fn group_paths(paths: &[String]) -> Vec<&str> {
    paths
        .iter()
        .map(String::as_str)
        .filter(|p| !SHARED_APPEND_ONLY.contains(p))
        .collect()
}

/// Whether two paths overlap: equal, or one is a directory holding the other.
fn overlap(a: &str, b: &str) -> bool {
    let inside = |dir: &str, path: &str| {
        let dir = dir.trim_end_matches('/');
        path == dir || path.strip_prefix(dir).is_some_and(|r| r.starts_with('/'))
    };
    inside(a, b) || inside(b, a)
}

/// Whether two jobs may be in play side by side: both name some path besides the shared append-only files,
/// and nothing of that overlaps. This is the rule of `athena_core::plan` (`disjoint`, `overlap` and
/// `SHARED_APPEND_ONLY`), copied because those are private to that crate; a test checks the copy against
/// `Plan::build` so the two cannot drift apart.
fn paths_disjoint(a: &[String], b: &[String]) -> bool {
    let (pa, pb) = (group_paths(a), group_paths(b));
    !pa.is_empty() && !pb.is_empty() && !pa.iter().any(|x| pb.iter().any(|y| overlap(x, y)))
}

/// The paths in `changed` (what landings changed) that can make a reading that touches `touches` stale: the
/// ones that overlap a touched path, by the rule of [`paths_disjoint`]. A reading with no touched paths besides
/// the shared files is of unknown scope, so any landed path besides those counts. Sorted, without repeats.
fn stale_paths(touches: &[String], changed: &[String]) -> Vec<String> {
    let mine = group_paths(touches);
    let mut hit: Vec<String> = group_paths(changed)
        .into_iter()
        .filter(|p| mine.is_empty() || mine.iter().any(|m| overlap(m, p)))
        .map(String::from)
        .collect();
    hit.sort();
    hit.dedup();
    hit
}

/// The file whose presence asks a running drain to stop at the next job boundary, inside the repository's
/// state directory. `athena drain-stop` creates it and the next `athena drain` removes any left over.
pub fn stop_file(state_root: &std::path::Path) -> std::path::PathBuf {
    state_root.join("drain.stop")
}

/// Why the loop stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stop {
    /// A rating taken after a landing reached the target, and two more things hold. (1) At least one landing in
    /// this run changed what the explainer is built from ([`OUTCOME_PATHS`]: `studies/`, the site generator or
    /// the publish workflow); a landing that changed only other paths leaves the page as it was, so its rating
    /// proves nothing. (2) Every text input of every study (all files but those in
    /// `athena_core::pin::STRUCTURAL_FILES`: claims, the intro, its transition and glossary, and the rest)
    /// passed a model-backed check against the pinned source, which fails on a contradicted or omitted
    /// statement; the model-free self-consistency check of each model stays as a floor under it.
    TargetMet,
    /// What is spent has reached the budget. A call may start while spend is below the budget, even when its
    /// cap is more than what is left, if nothing is in flight; so spend can end a little over the budget.
    /// A call whose cap does not fit beside the caps of calls still running waits for them first, so a
    /// refused reading, or a cap that a sibling holds for the moment, does not end the run.
    BudgetSpent,
    /// The environment, not the item, is at fault: an item failed twice and the closing reason of its second
    /// failure says the producer's login expired or free disk space is low
    /// ([`athena_core::disk::StopCause`]). Every later item would fail the same way, so nothing more starts.
    /// An item that fails twice for any other reason is not this: it is passed over and
    /// the batch goes on, as it does for an item whose reader gave no reading twice, or whose line the
    /// scope guard has paused or flagged.
    Environment,
    /// A job's producer reply said a usage limit was reached (a weekly or session limit, or an API error 429;
    /// [`athena_core::disk::StopCause::UsageLimit`]). Every later item would hit the same limit, so the run
    /// ends at the first such job, without a second attempt, and a note gives the reset time.
    UsageLimit,
    /// Nothing is queued (or everything queued was worked). This is not success.
    QueueEmpty,
    /// The job limit was reached.
    JobLimit,
    /// The user asked the loop to stop (`athena drain-stop`). The job in progress was finished first and no
    /// further job was started; nothing was killed.
    Requested,
    /// A landing changed Athena's own code and Athena was rebuilt and installed. The pass ends so that the new
    /// binary can carry on with what is left ([`Report::restart`]); [`follow_restart`] does that.
    Rebuilt,
    /// A landing changed Athena's own code and the rebuild failed, or it ran twice and the installed build is
    /// still behind the checkout. Nothing more starts, and [`Report::rebuild_output`] holds the build output
    /// or the reason the installed build is still behind.
    RebuildFailed,
    /// A job landed and its `athena.toml` can no longer be read by the running build, because the landing
    /// added something only a newer build understands. The job stays landed and no failure is counted; nothing
    /// more starts, and the user reinstalls Athena and runs the drain again. It is reported whenever the
    /// landed config was unreadable and no rebuild followed, even when another worker stopped the run first
    /// (only [`Stop::RebuildFailed`] keeps its own place).
    NeedsReinstall,
}

impl Stop {
    pub const ALL: [Stop; 10] = [
        Stop::TargetMet,
        Stop::BudgetSpent,
        Stop::Environment,
        Stop::UsageLimit,
        Stop::QueueEmpty,
        Stop::JobLimit,
        Stop::Requested,
        Stop::Rebuilt,
        Stop::RebuildFailed,
        Stop::NeedsReinstall,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Stop::TargetMet => "target met",
            Stop::BudgetSpent => "budget spent",
            Stop::Environment => "environment",
            Stop::UsageLimit => "usage limit",
            Stop::QueueEmpty => "queue empty",
            Stop::JobLimit => "job limit",
            Stop::Requested => "stop requested",
            Stop::Rebuilt => "rebuilt",
            Stop::RebuildFailed => "rebuild failed",
            Stop::NeedsReinstall => "reinstall needed",
        }
    }

    pub fn meaning(self) -> &'static str {
        match self {
            Stop::TargetMet => {
                "a rating taken after a landing in this run reached the target rating, a landing in this run changed what the explainer is built from, and all of the page's text passed its check against the pinned source"
            }
            Stop::BudgetSpent => {
                "spend has reached the budget once the calls still running have ended (a call may start while spend is below it, and waits for calls running beside it first); the rest stays queued"
            }
            Stop::Environment => {
                "an item failed twice because the producer's login expired or free disk space is low, so every later item would fail the same way; fix that and run the drain again (an item that fails twice for any other reason is passed over and does not stop the batch)"
            }
            Stop::UsageLimit => {
                "a job's reply said the model's usage limit was reached, so every later item would fail the same way and nothing more started; the note gives when the limit resets; run the drain again after that"
            }
            Stop::QueueEmpty => "nothing was left to work; this is not success",
            Stop::JobLimit => "the job limit was reached",
            Stop::Requested => {
                "a stop was asked for; the job in progress was finished and no further job was started, so the rest stays queued"
            }
            Stop::Rebuilt => {
                "a landing changed Athena's own code, so Athena was rebuilt and installed; the new binary carries on with the remaining budget and job limit"
            }
            Stop::RebuildFailed => {
                "a landing changed Athena's own code and rebuilding it failed; the build output follows and the rest stays queued"
            }
            Stop::NeedsReinstall => {
                "a job landed and its athena.toml needs a newer Athena than the one running; the job is landed and not a failure, so reinstall Athena (./setup.sh) and run the drain again"
            }
        }
    }
}

/// One job the loop started, and what became of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobLine {
    /// The queued request this job works on.
    pub item: String,
    /// The job itself; a retry of an item is a job with another id.
    pub job: String,
    /// How the job ended: `passed` (landed on the local branch), `rejected`, `failed`, `blocked`, `not read`,
    /// `not run` or `no outcome`. For `not read`, `reason` is the reader's error.
    pub outcome: String,
    pub reason: Option<String>,
    pub cost_usd: f64,
    /// `landed`, `not landed: <why>`, `waiting to merge: <why>` (the pull request is open and waits on its
    /// checks; not a failure) or `not attempted`.
    pub landing: String,
}

/// A rating and where it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatingLine {
    pub value: u8,
    /// True only for a rating this run took after at least one landing. False means the rating is the last one
    /// recorded before the run, of a page this run did not change.
    pub after_landing: bool,
    pub met_target: bool,
}

/// What a drain did.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub stop: Stop,
    pub jobs: Vec<JobLine>,
    pub spent_usd: f64,
    pub budget_usd: f64,
    pub target_rating: u8,
    /// Items landed in this run.
    pub landed: u32,
    /// True when nothing landed, so the page is as it was.
    pub page_unchanged: bool,
    /// Whether a landing in this run changed a path the explainer is built from ([`OUTCOME_PATHS`]). When
    /// something landed and this is false, the landings did not change the outcome.
    pub outcome_changed: bool,
    pub rating: Option<RatingLine>,
    /// Set when a rating reached the target but the check of the page against the pinned source failed, so
    /// drain kept running: what the check found.
    pub held_back: Option<String>,
    /// Queued requests not landed, left for a later run.
    pub queued: Vec<Item>,
    /// Open proposals waiting for a person. The loop did not touch them.
    pub waiting: Vec<Waiting>,
    /// The plan the loop followed: the planned items in groups, built from the plan order (flattened they equal
    /// it). Items of one group have no dependency and touch disjoint paths; they run side by side up to
    /// `[parallel] max_concurrency`, group after group in this order (exactly the plan order when the bound is 1).
    pub plan_groups: Vec<Vec<String>>,
    /// How many items each of the plan's groups held when the run started, in group order. It measures how
    /// much parallel work the plan offered, so it is the same whatever `[parallel] max_concurrency` was.
    pub plan_group_sizes: Vec<usize>,
    /// Queued items that had no plan entry when the run started. They belong to no group: they are counted
    /// here and never as a group of one, so a lone planned item and an unplanned one stay apart.
    pub unplanned: usize,
    /// Items refused for design or code because their plan lacks a goal, a ladder rung or acceptance.
    pub refused: Vec<Refusal>,
    /// Anything that went wrong beside the stop reason, such as a rating that could not be taken.
    pub notes: Vec<String>,
    /// The build output, when `stop` is `rebuild-failed`.
    pub rebuild_output: Option<String>,
    /// What is left to carry on with, when `stop` is `rebuilt` ([`follow_restart`]).
    pub restart: Option<Restart>,
    /// The rebases before landing that moved the branch, and how many of them touched a path that needed the
    /// checks run again. Kept for this run only; also stated in [`Report::notes`] when there was one.
    pub rebases: RebaseTally,
    /// The improvement requests (Steward or Hestia) that took the guaranteed turn: dispatched in the place the
    /// plan gave them after two dispatches to other work ([`athena_core::plan::Plan::turns`]). Empty when
    /// none did.
    pub improvement_turns: Vec<ImprovementTaken>,
}

/// An improvement request that the drain handed to a worker in its guaranteed turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImprovementTaken {
    pub job: String,
    pub title: String,
    /// Which dispatch of the run it was, counted from 1.
    pub dispatch: u32,
    /// True when the request ranked later and was moved up to the turn; false when it already stood there.
    pub moved: bool,
}

impl Report {
    /// The target was met by a rating taken after a landing. The only way to be true.
    pub fn target_met(&self) -> bool {
        self.stop == Stop::TargetMet && self.rating.is_some_and(|r| r.after_landing && r.met_target)
    }
}

/// Everything the workers of one drain share, behind one lock. A lock is never held across a call into
/// [`Steps`], so a slow model call never blocks another worker's bookkeeping.
struct State {
    budget: Budget,
    jobs: Vec<JobLine>,
    started: u32,
    landed: Vec<String>,
    /// Landings in this run that changed a path in [`OUTCOME_PATHS`].
    outcome_landings: u32,
    rating: Option<RatingLine>,
    held_back: Option<String>,
    notes: Vec<String>,
    /// Set by a landing that touched [`BUILD_PATHS`] and cleared by the rebuild that follows it. One of two
    /// triggers: the other is an installed build behind the checkout ([`Steps::build_stale`]).
    rebuild_due: bool,
    /// The build output of a failed rebuild.
    rebuild_output: Option<String>,
    /// Why the configuration could not be read after a landing ([`Steps::config_after_landing`]). This is the
    /// one fact the rating and the report key on, whatever the stored stop reason is (the stop keeps only the
    /// first reason, so another worker's earlier stop must not hide it). Cleared by a rebuild that runs after
    /// the landing, because the installed build then reads the landed config.
    unreadable_config: Option<String>,
    /// What the planning pass spent reading an item, charged to that item's job line when it runs.
    read_cost: std::collections::BTreeMap<String, f64>,
    /// Why the run is ending, once any worker has found a reason (the first reason found stands). No worker
    /// starts a job once this is set; jobs already started are finished.
    stop: Option<Stop>,
    // Read-ahead. All of this stays empty unless `drain_concurrent` runs and `Steps::read_ahead` is above 0.
    /// Readings made ahead and not yet claimed by a job that starts.
    ahead: BTreeMap<String, Ahead>,
    /// Items the read-ahead is reading or planning right now.
    reading: BTreeSet<String>,
    /// Items the read-ahead has already tried once, so a dropped reading is not made again.
    pumped: BTreeSet<String>,
    /// Items that have started a job, so the money their job needs is held.
    begun: BTreeSet<String>,
    /// Items whose work is over (landed, failed or left queued).
    done: BTreeSet<String>,
    /// The paths of each landing in this run, in order.
    landings: Vec<Vec<String>>,
    /// The paths each item's plan entry says it touches.
    touches: BTreeMap<String, Vec<String>>,
    /// The index of the batch that is running.
    batch: usize,
    /// The batches are over (or the run is ending): the read-ahead stops.
    pump_done: bool,
    /// The read-ahead has ended, so no worker waits on a reading that will not finish.
    pump_gone: bool,
    /// A worker or the read-ahead panicked, so a cap it held may never be released: no call waits for room.
    crashed: bool,
    /// Items this run has handed to a worker; a new plan never offers them again.
    tried: BTreeSet<String>,
    /// How many items this run has handed to a worker.
    dispatched: u32,
    /// How many items in a row the run has handed to a worker that were not improvement requests: the count
    /// the plan's guaranteed turn is measured from ([`athena_core::plan::Improvement::since_turn`]).
    since_turn: usize,
    /// The improvement requests the last plan knew ([`Steps::improvement`]).
    improving: BTreeSet<String>,
    /// The improvement requests this run handed to a worker in the place the plan's guaranteed turn gave them.
    improvement_turns: Vec<ImprovementTaken>,
    /// Items that have a "passed over" line, so none gets two.
    passed_over: BTreeSet<String>,
    /// Items the last plan held back because their line is paused (or they wait on one that is), with the
    /// reason. Replaced by each plan: a lifted pause frees the item.
    pause_held: BTreeMap<String, String>,
    /// The items in `pause_held` that are held because their request is set aside as needing rewording, or
    /// wait on one (the dependents' reasons are in `pause_held`), with the set-aside reason. Replaced by each plan.
    set_aside_held: BTreeMap<String, String>,
    /// The items in `pause_held` whose line used up its attempts ([`Steps::impossible`]), with the reason. The
    /// drain closes each as deemed impossible ([`Drain::close_terminal`]) right after a plan; a plan that is
    /// only asked for (`athena plan`) writes nothing. Replaced by each plan.
    impossible_held: BTreeMap<String, String>,
    /// What each new plan of this run needs to remember from the ones before.
    carry: Carry,
    /// Workers whose run passed and whose job is not landed yet, in the order the runs passed.
    queue: LandingQueue,
    /// The rebases of this run's landings that moved the branch, and how many of them needed a re-check.
    rebases: RebaseTally,
    /// Jobs whose checks after a rebase are still owed: decided at the rebase, cleared when the re-check
    /// passes. The landing retry asks `Steps::rebase` again, and a branch already moved answers `Unchanged`,
    /// so without this a candidate whose re-check failed would land unchecked on the second try.
    owing: BTreeSet<String>,
    /// The index in `jobs` of the first line of the wave being dispatched. The between-waves sweep leaves the
    /// lines at or after it, because that wave's own landing step looked at its pull request moments ago.
    wave_from: usize,
}

/// What a drain keeps from one plan to the next, merged into each fresh queue view by `Drain::prepare`. A
/// fresh view may not list a job the drain approved, and must not make it read or pay for an item twice.
#[derive(Clone, Default)]
struct Carry {
    /// Jobs approved in this run, with their plan entries.
    approved: Vec<(Item, Option<PlanEntry>)>,
    /// Items already read by the planning pass: whether the item counts as read, and its entry after reading.
    prepared: BTreeMap<String, (bool, PlanEntry)>,
    /// Items the planning pass refused after trying to read them.
    forced: Vec<Refusal>,
}

/// Sets a flag of the shared state and wakes every waiter when it is dropped, so it happens on every way out
/// of a scope, a panic included.
struct FlagOnDrop<'a> {
    state: &'a Mutex<State>,
    wake: &'a Condvar,
    set: fn(&mut State),
}

impl Drop for FlagOnDrop<'_> {
    fn drop(&mut self) {
        (self.set)(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner));
        self.wake.notify_all();
    }
}

/// Marks the drain crashed and wakes every waiter when it is dropped by a panic. A thread that panics
/// between holding a cap and releasing it leaves that cap held for good, so a call waiting for room beside
/// it would never be told the room will not come.
struct CrashOnDrop<'a> {
    state: &'a Mutex<State>,
    wake: &'a Condvar,
}

impl Drop for CrashOnDrop<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .crashed = true;
            self.wake.notify_all();
        }
    }
}

/// The first-in, first-out line of workers whose run passed and whose job is not yet landed. It is a plain
/// value: it holds no lock and starts no thread, so it is driven by the state lock of the drain and by unit
/// tests alike. The line is ordered by `join`, which a worker calls when its run passes, so the order is the
/// order runs passed.
#[derive(Default)]
struct LandingQueue {
    /// The ticket the next join gets.
    next: u64,
    /// The tickets in line, the head first.
    line: VecDeque<u64>,
}

impl LandingQueue {
    /// Takes a place at the back of the line and returns its ticket.
    fn join(&mut self) -> u64 {
        let ticket = self.next;
        self.next += 1;
        self.line.push_back(ticket);
        ticket
    }

    /// Whether `ticket` is first in line.
    fn is_head(&self, ticket: u64) -> bool {
        self.line.front() == Some(&ticket)
    }

    /// Gives up the place of `ticket`, wherever it is in the line. A ticket that is not in line is ignored.
    fn leave(&mut self, ticket: u64) {
        self.line.retain(|t| *t != ticket);
    }
}

/// A place in the [`LandingQueue`] of a drain. Dropping it gives the place up and wakes every waiter, so the
/// next in line goes on whichever way the holder leaves its scope, a panic included.
struct LandingSlot<'a> {
    state: &'a Mutex<State>,
    wake: &'a Condvar,
    ticket: u64,
}

impl Drop for LandingSlot<'_> {
    fn drop(&mut self) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .queue
            .leave(self.ticket);
        self.wake.notify_all();
    }
}

/// What the read-ahead does next.
enum Pick {
    /// Nothing is left to read ahead.
    Done,
    /// Something could be read, but not yet.
    Wait,
    /// Read the item at this index of the upcoming items.
    Start(usize),
}

struct Drain<'a, S: ?Sized, U: ?Sized> {
    steps: &'a S,
    ui: &'a U,
    caps: Caps,
    limits: Limits,
    state: Mutex<State>,
    /// Held while a job is landed and while the page is rated: landings and ratings go one at a time even
    /// when jobs run side by side, because each pushes a branch and rates the page as it then stands. Workers
    /// join the landing queue when their run passes, and only the head of the queue takes this lock.
    landing: Mutex<()>,
    /// Woken when a reading made ahead is stored, a job ends or a landing is recorded.
    wake: Condvar,
}

enum ItemEnd {
    Landed,
    /// The item failed twice on a line that is neither paused nor flagged. It is passed over for the rest of
    /// the batch, left for the scope guard and Hestia, and the next item runs. Only an environment cause of
    /// the failure also ends the run ([`Stop::Environment`]).
    Failed,
    Budget,
    JobLimit,
    /// A stop was asked for and no further job was started.
    Stop,
    /// Another worker had already ended the run, so nothing was started.
    Idle,
    /// The item's reading was made again with a different scope; it stays queued, and nothing else stops.
    NeedsAccepting,
    /// Dispatch was held for lack of free disk space, or the job's budget did not cover the whole path; the
    /// item stays queued, and nothing else stops.
    Held,
    /// The item's reader gave no reading twice. It is skipped with its reason and the next item runs; this
    /// is not a failed run, so it does not stop the drain.
    Skipped,
    /// The job passed and its pull request is open, with checks that had not finished when the land step's
    /// poll ended. (Checks that finish green during the poll merge in that same locked step and are not
    /// this.) It is not retried and is not a failure: the next item runs, and the job merges on a later
    /// `athena land --pr`.
    Waiting,
    /// The item's line is paused by the scope guard, with the reason. It is passed over before it is read or
    /// run: not a failed attempt. The batch goes on to the next item.
    Paused(String),
    /// The item failed twice on a line the scope guard has flagged but not paused, with the flag reason. It is
    /// passed over for the rest of the batch, and the batch goes on to the next item.
    Flagged(String),
    /// The item's line waits for the landing sweep ([`Steps::held`]): it has two attempts that did not land
    /// and none accepted, and a verified job of it has an open pull request. The reason names the pull request
    /// and how long it has waited. It is passed over, unread and unrun when the hold was found before an
    /// attempt, and when its own failed attempt made the hold. Not a failed attempt; the batch goes on to the
    /// next item.
    Awaiting(String),
    /// The item's line failed twice or three times and is at the retry stage ([`Steps::owe_retry`]). The text
    /// names the request that is the next retry (new, or already open) and the diagnosis. Passed over like
    /// [`ItemEnd::Failed`], with the same stop for an environment cause; the batch goes on to the next item,
    /// and a later wave runs the retry.
    Retrying(String),
    /// The item's line used up its attempts, or the item is set aside as needing rewording, and the drain
    /// closed it as deemed impossible ([`Steps::deem_impossible`]). The text is what was recorded. Not a failed
    /// attempt; the batch goes on to the next item.
    Impossible(String),
    /// The item is set aside as needing rewording ([`Steps::set_aside`]), with the reason: its last two reads
    /// were refused by the same reading rule, so it is not read again. It is passed over because the close as
    /// deemed impossible could not be written (the error is in the reason); it stays in the queue listing, and
    /// the batch goes on to the next item.
    SetAside(String),
    /// The item is a structural pass that code health retired ([`Steps::retired`]), with the reason: its file
    /// is under every limit, so `go` closed it and did not dispatch it. Not a failed attempt and not read
    /// again; the batch goes on to the next item.
    Retired(String),
}

/// What one call of [`Drain::land`] came to.
enum LandStep {
    Landed,
    Waiting,
    NotLanded,
    /// The checks owed after a rebase could not start: spend has reached the budget.
    Budget,
}

/// When the sweep of unmerged jobs runs ([`Drain::sweep_unmerged`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sweep {
    /// Before the queue is read, so before any new work.
    Start,
    /// Before each wave after the first: one look at each waiting pull request, so one that turned green
    /// while the last wave ran is merged before the next job starts.
    Between,
    /// After the last item.
    End,
}

impl Sweep {
    fn name(self) -> &'static str {
        match self {
            Sweep::Start => "start",
            Sweep::Between => "between",
            Sweep::End => "end",
        }
    }
}

/// The outcome of an item held because its job's budget does not cover the whole path still to run; also the
/// start of the reason a run held for it gives.
const BUDGET_SHORT: &str = "budget short";

enum RunStep {
    /// The job passed; its line is at this index.
    Passed(String, usize),
    /// The job did not pass. `retry` is whether it ended rejected or failed, the only states `athena retry`
    /// accepts; the next attempt then reads it again. `read` is whether the job was read, so that when it
    /// is not retried its next attempt is a run of that reading and not a second reading.
    Failed {
        job: String,
        retry: bool,
        read: bool,
        /// The job was verified and went stale: governed content changed on the branch before it could land.
        /// It is read again (carried onto the new tip) when [`Steps::stale_changes`] says its candidate can be
        /// merged; see [`Drain::carry_stale`].
        stale: bool,
    },
    /// The job was read again with a different scope and waits for a person to accept it. It is not a
    /// failure and not tried again.
    NeedsAccepting,
    /// The job was held for lack of free disk space or of budget. It is not a failure and not tried again in
    /// this run.
    Held,
    /// A job's reader gave no reading, with this reason. The job is recorded without a reading; its next
    /// attempt reads it again. It is not a failure of a run. `retried` is the new job when the read was a
    /// retry of an interrupted job: that retry job exists, so the next attempt reads it and does not retry
    /// the interrupted job a second time.
    Unread {
        reason: String,
        retried: Option<String>,
    },
    /// What is spent has reached the budget, which no call in flight can change.
    Budget,
    JobLimit,
    /// Another worker had already ended the run.
    Ended,
    /// A stop was asked for while the job waited for room beside the calls in flight.
    Requested,
}

/// `text` on one line, for a line of the drain's log.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl<S: Steps + ?Sized, U: Ui + ?Sized> Drain<'_, S, U> {
    fn st(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn push(&self, line: JobLine) -> usize {
        // A job that was not read says why on its line: the reader's error is what the person needs.
        let why = match (&line.reason, line.outcome.as_str()) {
            (Some(reason), "not read") => format!(": {}", one_line(reason)),
            _ => String::new(),
        };
        self.ui.line(&format!(
            "drain      {} → {} ({}){why}",
            line.item, line.job, line.outcome
        ));
        let mut st = self.st();
        st.jobs.push(line);
        st.jobs.len() - 1
    }

    fn note(&self, text: String) {
        self.st().notes.push(text);
    }

    /// A note that a new plan of the same run would only repeat.
    fn note_once(&self, text: String) {
        let mut st = self.st();
        if !st.notes.contains(&text) {
            st.notes.push(text);
        }
    }

    /// Logs that the planned item `id` is not worked, with the reason: one line per item per run.
    fn pass_over(&self, id: &str, reason: &str) {
        let first = self.st().passed_over.insert(id.to_string());
        if first {
            self.ui.line(&format!(
                "plan       {id} passed over: {}",
                one_line(reason)
            ));
        }
    }

    /// The landing text on the last job line of `item`; a waiting job's line says why it waits to merge.
    fn last_landing(&self, item: &str) -> String {
        let st = self.st();
        st.jobs
            .iter()
            .rev()
            .find(|l| l.item == item && l.landing.starts_with("waiting to merge"))
            .map(|l| l.landing.clone())
            .unwrap_or_else(|| "waiting to merge: its pull request waits on checks".to_string())
    }

    /// The landing text of the last job line of `item` when that line's landing did not merge
    /// (`not landed: <why>`), else none.
    fn last_landing_failure(&self, item: &str) -> Option<String> {
        let st = self.st();
        st.jobs
            .iter()
            .rev()
            .find(|l| l.item == item)
            .filter(|l| l.landing.starts_with("not landed"))
            .map(|l| l.landing.clone())
    }

    /// The reason on the last job line of `item`, else `default`.
    fn last_reason(&self, item: &str, default: &str) -> String {
        let st = self.st();
        st.jobs
            .iter()
            .rev()
            .find(|l| l.item == item)
            .and_then(|l| l.reason.clone())
            .unwrap_or_else(|| default.to_string())
    }

    /// Ends the run for `stop`, unless another worker already found a reason.
    fn set_stop(&self, stop: Stop) {
        let mut st = self.st();
        if st.stop.is_none() {
            st.stop = Some(stop);
        }
    }

    /// Ends the run with [`Stop::UsageLimit`] and notes when the limit resets, as the reply worded it.
    fn stop_for_usage_limit(&self, item: &str, reason: &str) {
        let note = match athena_core::disk::usage_limit_reset(reason) {
            Some(resets) => format!("usage limit reached; it resets {resets}"),
            None => "usage limit reached; the reply gave no reset time".to_string(),
        };
        self.note(format!("{note} (item {item})"));
        self.set_stop(Stop::UsageLimit);
    }

    fn stopped(&self) -> bool {
        self.st().stop.is_some()
    }

    /// Reads and runs one job. Starts when the reading and the run both fit the budget, counting the caps
    /// that jobs already in flight hold, or when nothing is in flight and spend is still below the budget.
    fn run_job(&self, item: &Item, from: ReadOf<'_>, source: Source) -> RunStep {
        // An approved job was read when it was approved; its first attempt is only a run. So is a job whose
        // reading was made ahead and still holds.
        let pre_read = item.read && matches!(from, ReadOf::Queued(_));
        let (ReadOf::Queued(target) | ReadOf::Retry(target)) = from;
        let needed = if pre_read || matches!(source, Source::Given(_)) {
            self.caps.run
        } else {
            self.caps.read + self.caps.run
        };
        {
            let mut st = self.st();
            loop {
                if st.stop.is_some() || st.crashed {
                    return RunStep::Ended;
                }
                if st.started >= self.limits.max_jobs {
                    return RunStep::JobLimit;
                }
                match st.budget.room(needed) {
                    Room::Fits => break,
                    // Spend has reached the budget: nothing in flight can change that.
                    Room::Short => return RunStep::Budget,
                    // Only the caps of calls in flight stand in the way: wait for them, and give up the wait
                    // when a stop is asked for, as the start of any job does.
                    Room::Wait => {
                        drop(st);
                        if self.steps.stop_requested() {
                            return RunStep::Requested;
                        }
                        st = self.pause(self.st());
                    }
                }
            }
            st.started += 1;
            st.begun.insert(item.job.clone());
            st.budget.hold(needed);
        }
        let read = match source {
            Source::Given(read) => read,
            Source::Reread => self.steps.reread(target),
            Source::Read if pre_read => Read {
                job: Some(target.to_string()),
                cost: 0.0,
                runnable: true,
                error: None,
                held: false,
            },
            Source::Read => {
                let read = self.steps.read(from);
                // An interrupted job is retried as a new job: say which job took over and from which stage.
                if let (ReadOf::Retry(old), Some(new)) = (from, &read.job)
                    && let Some(line) = self.steps.recovered(old, new)
                {
                    self.note(line);
                }
                read
            }
        };
        let runnable = matches!(
            (&read.job, &read.error, read.runnable),
            (Some(_), None, true)
        );
        let (planned_read_cost, room) = {
            let mut st = self.st();
            st.budget.release(needed);
            st.budget.add(read.cost);
            let planned = st.read_cost.remove(&item.job).unwrap_or(0.0);
            // A reading that is not runnable holds nothing: it is passed over below and the run goes on. A
            // runnable one holds the cap of its run. The reading's real cost may have used up the room the
            // run needs; it waits for calls in flight, and is not run only when the budget is really short.
            let room = if runnable {
                let (st, room) = self.reserve(st, self.caps.run);
                drop(st);
                room
            } else {
                false
            };
            (planned, room)
        };
        let mut line = JobLine {
            item: item.job.clone(),
            job: read.job.clone().unwrap_or_else(|| item.job.clone()),
            outcome: "not read".into(),
            reason: None,
            cost_usd: read.cost + planned_read_cost,
            landing: "not attempted".into(),
        };
        let job = match (&read.job, &read.error, read.runnable) {
            (Some(job), None, true) => job.clone(),
            (_, error, _) => {
                line.reason = Some(error.clone().unwrap_or_else(|| {
                    "no capability fits the request, so there is nothing to run".into()
                }));
                // Refused before any money was spent because the budget does not cover the whole path: the
                // item stays queued with its reason on one line, and the next item runs.
                if read.held {
                    line.outcome = BUDGET_SHORT.into();
                    self.note(format!(
                        "item {} is left queued: {}",
                        item.job,
                        one_line(line.reason.as_deref().unwrap_or("its budget is short"))
                    ));
                    self.push(line);
                    return RunStep::Held;
                }
                // A queued job whose reader failed is recorded with no reading: it is read once more, not
                // counted as a failed run. So is a retry whose reader failed: the retry job is recorded,
                // and its next read is of that job, not a second retry of the interrupted one.
                let unread = ((matches!(from, ReadOf::Queued(_)) && !pre_read)
                    || matches!(from, ReadOf::Retry(_)))
                    && read.job.is_some()
                    && read.error.is_some();
                let retried = matches!(from, ReadOf::Retry(_))
                    .then(|| read.job.clone())
                    .flatten();
                let reason = line.reason.clone().unwrap_or_default();
                self.push(line);
                if unread {
                    return RunStep::Unread { reason, retried };
                }
                return RunStep::Failed {
                    job: item.job.clone(),
                    retry: false,
                    read: false,
                    stale: false,
                };
            }
        };
        if !room {
            line.outcome = "not run".into();
            line.reason = Some("the budget did not leave room for the run".into());
            self.push(line);
            return RunStep::Budget;
        }
        // A job interrupted since the last sweep gives up its build directory before the next one builds.
        self.steps.reclaim_interrupted();
        let run = self.steps.run(&job);
        // A job stopped as a misread is read again as a retry job inside the run: that job is the one that
        // landed or failed, so it is the one landed or retried from here.
        let job = run.job.clone().unwrap_or(job);
        line.job = job.clone();
        {
            let mut st = self.st();
            st.budget.release(self.caps.run);
            st.budget.add(run.cost);
        }
        line.cost_usd += run.cost;
        line.reason = (!run.reason.is_empty()).then(|| run.reason.clone());
        match run.outcome {
            Some(OutcomeState::Landed) => {
                line.outcome = "passed".into();
                let at = self.push(line);
                RunStep::Passed(job, at)
            }
            _ if run.needs_accepting => {
                line.outcome = "needs accepting".into();
                self.note(format!(
                    "item {} is left queued: {}",
                    item.job,
                    line.reason
                        .as_deref()
                        .unwrap_or("its reading needs accepting")
                ));
                self.push(line);
                RunStep::NeedsAccepting
            }
            _ if run.held => {
                // The reason says which hold it is, so a slot wait is never counted as low disk.
                let (outcome, fallback) = if run.reason.starts_with(BUDGET_SHORT) {
                    (
                        BUDGET_SHORT,
                        "the job's budget does not cover the whole path",
                    )
                } else if run.reason.starts_with(athena_core::disk::BUILD_SLOT_WAIT) {
                    (
                        athena_core::disk::BUILD_SLOT_WAIT,
                        "no build slot became free in time",
                    )
                } else {
                    (
                        athena_core::disk::LOW_DISK,
                        "free disk space is below the minimum",
                    )
                };
                line.outcome = outcome.into();
                self.note(format!(
                    "item {} is left queued: {}",
                    item.job,
                    line.reason.as_deref().unwrap_or(fallback)
                ));
                self.push(line);
                RunStep::Held
            }
            other => {
                line.outcome = other.map_or("no outcome", OutcomeState::as_str).to_string();
                // A usage limit is the model's, not this item's: every later item would hit it too, so the
                // run ends at the first job that did, and the reset time is put where the report shows it.
                if other == Some(OutcomeState::Failed)
                    && StopCause::of(&run.reason) == StopCause::UsageLimit
                {
                    self.stop_for_usage_limit(&item.job, &run.reason);
                }
                self.push(line);
                RunStep::Failed {
                    job,
                    retry: matches!(
                        other,
                        Some(
                            OutcomeState::Rejected | OutcomeState::Failed | OutcomeState::TimedOut
                        )
                    ),
                    read: true,
                    stale: other == Some(OutcomeState::Stale),
                }
            }
        }
    }

    /// Takes the next place in the landing queue. The place is kept until the returned slot is dropped.
    fn enter_queue(&self) -> LandingSlot<'_> {
        let ticket = self.st().queue.join();
        LandingSlot {
            state: &self.state,
            wake: &self.wake,
            ticket,
        }
    }

    /// Returns when `slot` is the head of the landing queue. A worker that has to wait says so once, outside
    /// the state lock; the head returns at once and says nothing.
    fn await_head(&self, job: &str, slot: &LandingSlot<'_>) {
        if self.st().queue.is_head(slot.ticket) {
            return;
        }
        self.ui
            .line(&format!("drain      {job} waits in the landing queue"));
        let mut st = self.st();
        while !st.queue.is_head(slot.ticket) {
            st = self.pause(st);
        }
    }

    /// The re-check rule after a rebase, run under the landing lock before the job is landed. Asks
    /// [`Steps::rebase`]; a rebase that moved the branch is counted, and one that touched a path the candidate
    /// changed ([`rebase_needs_recheck`]) puts the job in `owing`. A job in `owing` has its checks run again
    /// ([`Steps::rerun_checks`]) before it lands. None means the landing goes on; Some ends this attempt.
    fn recheck_after_rebase(&self, job: &str, at: usize) -> Option<LandStep> {
        if let Rebased::Moved { candidate, touched } = self.steps.rebase(job) {
            let needed = rebase_needs_recheck(&candidate, &touched);
            let mut st = self.st();
            st.rebases.total += 1;
            if needed {
                st.rebases.rechecked += 1;
                st.owing.insert(job.to_string());
            }
        }
        if !self.st().owing.contains(job) {
            return None;
        }
        let cap = self.steps.rerun_cap();
        {
            // Under the landing lock: the call waits for calls in flight, which need nothing this lock keeps.
            let (mut st, room) = self.reserve(self.st(), cap);
            if !room {
                let why =
                    "not landed: the re-check after the rebase does not fit the budget".to_string();
                st.jobs[at].landing = why.clone();
                st.jobs[at].reason = Some(why.clone());
                drop(st);
                self.ui.line(&format!("drain      {job} {why}"));
                return Some(LandStep::Budget);
            }
        }
        self.ui.line(&format!(
            "drain      {job} re-running checks after the rebase"
        ));
        let check = self.steps.rerun_checks(job);
        {
            let mut st = self.st();
            st.budget.release(cap);
            st.budget.add(check.cost);
            if check.passed {
                st.owing.remove(job);
            }
        }
        if check.passed {
            return None;
        }
        let why = format!("not landed: checks failed after rebase: {}", check.detail);
        self.ui.line(&format!("drain      {job} {why}"));
        self.st().jobs[at].landing = why;
        Some(LandStep::NotLanded)
    }

    /// Lands `job`, whose line is `at`. With `once` the pull request's checks are looked at once and not
    /// waited for ([`Steps::land_once`]); the sweep of unmerged jobs asks for that.
    fn land(&self, job: &str, at: usize, once: bool) -> LandStep {
        let _one_at_a_time = self.landing.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(step) = self.recheck_after_rebase(job, at) {
            return step;
        }
        let landing = if once {
            self.steps.land_once(job)
        } else {
            self.steps.land(job)
        };
        match landing {
            Landing::Landed { changed } => {
                let outcome = changes_outcome(&changed);
                let build = touches_build(&changed);
                {
                    let mut st = self.st();
                    st.jobs[at].landing = "landed".into();
                    st.rebuild_due |= build;
                    if outcome {
                        st.outcome_landings += 1;
                    }
                    st.landings.push(changed);
                }
                // Root cause of a landed job being recorded as failed: a landing never checked that the
                // running build can read the config it lands. A job can add a config field with the code
                // that reads it, and the build that keeps running is the older one. Every `Steps::land`
                // funnels through here under the landing lock, so this is the one place the landed head is
                // read. The configuration was readable when the run started, so if it is not now, the
                // landing is what changed it. A newer schema cannot be told cheaply from other damage, so
                // any read error is taken as "the landed config is newer than this build". The fact is kept
                // in `unreadable_config`, which the rating and the report read; the stop reason is only the
                // signal that ends the run, and it keeps the first reason found, so it cannot carry the fact.
                if let Some(why) = self.steps.config_after_landing() {
                    self.ui.line(&format!(
                        "drain      {job} landed, but its athena.toml cannot be read by this build; stopping, reinstall Athena"
                    ));
                    self.st().unreadable_config = Some(why);
                    self.set_stop(Stop::NeedsReinstall);
                }
                self.wake.notify_all();
                if !outcome {
                    self.ui.line(&format!(
                        "drain      {job} landed but changed nothing the explainer is built from"
                    ));
                }
                LandStep::Landed
            }
            Landing::NotLanded(why) => {
                self.ui.line(&format!("drain      {job} not landed: {why}"));
                self.st().jobs[at].landing = format!("not landed: {why}");
                LandStep::NotLanded
            }
            Landing::Waiting(why) => {
                self.ui
                    .line(&format!("drain      {job} waiting to merge: {why}"));
                self.st().jobs[at].landing = format!("waiting to merge: {why}");
                LandStep::Waiting
            }
        }
    }

    /// True once the run has a stop that no landing of the sweep should outlive: a requested stop, a rebuild
    /// (done or failed), a landed config this build cannot read, or an environment cause.
    fn sweep_blocked(&self) -> bool {
        matches!(
            self.st().stop,
            Some(
                Stop::Requested
                    | Stop::Rebuilt
                    | Stop::RebuildFailed
                    | Stop::NeedsReinstall
                    | Stop::Environment
            )
        )
    }

    /// Lands the verified jobs whose pull request is unmerged ([`Steps::unmerged`]), before new work (`Start`),
    /// before each wave after the first (`Between`) and after the last item (`End`). Root cause this closes:
    /// a merge was tied to the run that opened the job's pull request, so a verified job whose pull request
    /// was pending when that run's poll ended was in no later run's work list and stayed unmerged; and the
    /// sweep ran only at run start and run end, so a pull request that turned green while a long run worked
    /// waited for the whole run to end (pull request 727: every check green at 18:59 UTC and unmerged at
    /// 22:51 UTC on 18 December).
    ///
    /// Each job goes through [`Drain::land`], the ordinary landing step, and is never run again. A blocked job
    /// first has its landing retried through [`Steps::run`]; it is landed only if that lands it locally. The
    /// start and between sweeps look once at each pull request ([`Steps::land_once`]), so a pending one cannot
    /// hold up new work. The end sweep waits for the checks once ([`Steps::land`]) for the first job this run
    /// did not poll, and looks once at every other, so a sweep waits at most one full window. Only the newest
    /// verified job of a line is landed (the older ones are noted), so a second copy of the same work cannot
    /// merge. The end sweep leaves a job this run's own landing step found not landed, which would only
    /// repeat it.
    ///
    /// The between sweep also leaves three kinds of job, because a look would only repeat work or could hold
    /// the next job: a blocked job (its retry runs [`Steps::run`], which `Start` and `End` keep), a job whose
    /// line says `landed` or `not landed`, and a job of the wave that just ran (its own landing poll ended
    /// moments ago; the next between sweep and the end sweep look at it). Only the jobs it looks at are
    /// listed in its output line.
    ///
    /// A job that stays unmerged is not a failure: it is a note with its job id, and the next run lists it
    /// again. The sweep ends at a stop request, at a stop that ends the run, and at a spent budget.
    fn sweep_unmerged(&self, phase: Sweep) {
        if self.sweep_blocked() {
            return;
        }
        let mut list = self.steps.unmerged();
        if phase == Sweep::Between {
            let st = self.st();
            list.retain(|work| {
                if work.blocked {
                    return false;
                }
                match st.jobs.iter().position(|l| l.job == work.job) {
                    None => true,
                    Some(at) => {
                        let landing = &st.jobs[at].landing;
                        at < st.wave_from
                            && !landing.starts_with("landed")
                            && !landing.starts_with("not landed")
                    }
                }
            });
        }
        if list.is_empty() {
            return;
        }
        let ids: Vec<&str> = list.iter().map(|w| w.job.as_str()).collect();
        self.ui.line(&format!(
            "drain      sweep ({}): {} verified job(s) with an unmerged pull request: {}",
            phase.name(),
            list.len(),
            ids.join(", ")
        ));
        for work in &list {
            for older in &work.also {
                self.note_once(format!(
                    "job {older} is verified and its pull request is unmerged; job {}, the newest verified job of its line, is landed first",
                    work.job
                ));
            }
        }
        // A full wait in this sweep ended with the pull request still pending: the rest get one look.
        let mut waited = false;
        for work in &list {
            if self.steps.stop_requested() {
                self.set_stop(Stop::Requested);
            }
            if self.sweep_blocked() {
                break;
            }
            let seen = self
                .st()
                .jobs
                .iter()
                .find(|l| l.job == work.job)
                .map(|l| l.landing.clone());
            let this_run = |text: &str| seen.as_deref().is_some_and(|l| l.starts_with(text));
            if this_run("landed") || (phase == Sweep::End && this_run("not landed")) {
                continue;
            }
            let mut cost = 0.0;
            if work.blocked {
                let run = self.steps.run(&work.job);
                cost = run.cost;
                self.st().budget.add(run.cost);
                if run.outcome != Some(OutcomeState::Landed) {
                    self.note_once(format!(
                        "job {} is verified and blocked, and retrying its landing did not land it: {}",
                        work.job,
                        one_line(&run.reason)
                    ));
                    self.steps.item_over(&work.job);
                    continue;
                }
            }
            let found = self.st().jobs.iter().position(|l| l.job == work.job);
            let at = match found {
                Some(at) => at,
                None => self.push(JobLine {
                    item: work.job.clone(),
                    job: work.job.clone(),
                    outcome: "passed".into(),
                    reason: None,
                    cost_usd: cost,
                    landing: "not attempted".into(),
                }),
            };
            let once = phase != Sweep::End || waited || this_run("waiting to merge");
            let item = Item::queued(&work.job, &work.title);
            let step = self.land(&work.job, at, once);
            let shown = self.st().jobs[at].landing.clone();
            let why = shown
                .split_once(": ")
                .map_or("", |(_, why)| why)
                .to_string();
            self.steps.item_over(&work.job);
            match step {
                LandStep::Landed => {
                    self.st().landed.push(work.job.clone());
                    self.finish(&item, ItemEnd::Landed);
                }
                LandStep::Waiting => {
                    self.note_once(format!(
                        "job {} is verified and its pull request is still unmerged: {why}",
                        work.job
                    ));
                    waited |= !once;
                }
                LandStep::NotLanded => self.note_once(format!(
                    "job {} is verified and its pull request is unmerged, and landing it failed: {why}",
                    work.job
                )),
                LandStep::Budget => {
                    self.finish(&item, ItemEnd::Budget);
                    break;
                }
            }
        }
    }

    /// Works one item through its attempts: read and run, land, and on a failure try once more.
    ///
    /// `ahead` is the reading the read-ahead made of this item, if it did; it is used by the first attempt.
    fn work(&self, item: &Item, ahead: Option<Ahead>) -> ItemEnd {
        let mut last_job = item.job.clone();
        let end = self.attempts(item, ahead, &mut last_job);
        self.settle_cut_short(item, &last_job, &end);
        // Whatever the end, the item's table row goes with it: the job it last had, and the item's own.
        self.steps.item_over(&last_job);
        if last_job != item.job {
            self.steps.item_over(&item.job);
        }
        end
    }

    /// The attempts of [`Drain::work`]; `last_job` ends as the last job the item had.
    fn attempts(&self, item: &Item, mut ahead: Option<Ahead>, last_job: &mut String) -> ItemEnd {
        // Once the job is read, an attempt that is not a retry only runs it.
        let mut item = item.clone();
        let item = &mut item;
        // An interrupted job has no finished attempt to run: its first attempt reads it again.
        let mut retry = item.interrupted;
        // The job that passed, its line, and its place in the landing queue. The place is kept through both
        // land calls below and given up when this function returns or unwinds.
        let mut passed: Option<(String, usize, LandingSlot<'_>)> = None;
        let mut failures = 0;
        // Reads that gave no reading. One is read again; a second skips the item.
        let mut unread = 0;
        // Set when the attempt just made was verified and went stale and is carried onto the new tip. That
        // attempt is verified work, not a bad one, so it does not count toward the hold of the next read.
        let mut carrying = false;
        loop {
            if passed.is_none() {
                // A job boundary: the previous attempt, if any, is over and the next has not started.
                if self.steps.stop_requested() {
                    return ItemEnd::Stop;
                }
                // A line the scope guard paused (possibly by this item's own last attempt) refuses a read
                // or run with the pause text. That is not a failure of the item: pass it over unread.
                if let Some(reason) = self.paused_reason(item) {
                    return ItemEnd::Paused(reason);
                }
                // A line that used up its attempts is closed as deemed impossible, and one that waits for the
                // landing sweep is passed over. A line with two or three attempts that did not land is neither:
                // it is retried, so the loop goes on to the next attempt. This is checked only here, while no
                // job of this item has passed: once one has, the loop skips this block, so the item's own
                // landing retry is never refused. The one carry of a stale job skips these checks, once.
                if !std::mem::take(&mut carrying) {
                    if let Some(reason) = self.impossible_reason(item) {
                        return self.deem(&item.job, reason, false);
                    }
                    if let Some(reason) = self.held_reason(item) {
                        return ItemEnd::Awaiting(reason);
                    }
                }
                // A request whose last two reads were refused by the same rule is not read a third time,
                // here or in a later drain: the drain closes it as deemed impossible as worded. This catches
                // an item that was set aside before its turn, so a request has at most two refused reads over
                // its whole life.
                if let Some((job, reason)) = self.set_aside_reason(item, last_job) {
                    return self.deem(&job, reason, true);
                }
                let from = if retry {
                    ReadOf::Retry(last_job.as_str())
                } else {
                    ReadOf::Queued(last_job.as_str())
                };
                let source = match ahead.take() {
                    Some(made) => self.vet(item, made),
                    None => Source::Read,
                };
                match self.run_job(item, from, source) {
                    RunStep::Budget => return ItemEnd::Budget,
                    RunStep::JobLimit => return ItemEnd::JobLimit,
                    RunStep::Ended => return ItemEnd::Idle,
                    RunStep::Requested => return ItemEnd::Stop,
                    RunStep::NeedsAccepting => return ItemEnd::NeedsAccepting,
                    RunStep::Held => return ItemEnd::Held,
                    RunStep::Unread { reason, retried } => {
                        // A retry job was made: read that job next, not a second retry of the old one.
                        if let Some(job) = retried {
                            *last_job = job;
                            retry = false;
                        }
                        // The read that just ended may be the second refusal by one rule. That ends the item
                        // as set aside, with the reason, not as skipped: the next drain would not read it.
                        if let Some((job, reason)) = self.set_aside_reason(item, last_job) {
                            return self.deem(&job, reason, true);
                        }
                        unread += 1;
                        if unread >= 2 {
                            self.note(format!(
                                "item {} is skipped: the reader gave no reading twice: {}",
                                item.job,
                                one_line(&reason)
                            ));
                            return ItemEnd::Skipped;
                        }
                        continue;
                    }
                    RunStep::Passed(job, at) => passed = Some((job, at, self.enter_queue())),
                    RunStep::Failed {
                        job,
                        retry: again,
                        read,
                        stale,
                    } => {
                        // A structural pass whose file is under every limit was closed by `go`, not run:
                        // that is a retirement, not a failed attempt, and it is not read again.
                        if let Some(reason) = self.retired_reason(item, last_job) {
                            return ItemEnd::Retired(reason);
                        }
                        // A verified job that went stale is carried once: read again as a retry, which
                        // merges its kept candidate onto the new tip and checks and verifies it there. It is
                        // asked only while an attempt is left, so a second stale outcome ends the item.
                        let carry = stale && failures + 1 < ATTEMPTS && self.carry_stale(&job);
                        carrying = carry;
                        // Only a rejected or failed job (or a stale one that is carried, above) is read again
                        // (`athena retry`); a job that ended any other way is still proposed or blocked, so
                        // its next attempt runs it.
                        // An interrupted job whose retry could not be read is still interrupted.
                        retry = again || carry || (item.interrupted && !read);
                        if read {
                            *last_job = job;
                            item.read = true;
                        }
                    }
                }
            }
            if let Some((job, at, slot)) = &passed {
                self.await_head(job, slot);
                match self.land(job, *at, false) {
                    LandStep::Landed => {
                        self.st().landed.push(item.job.clone());
                        return ItemEnd::Landed;
                    }
                    // Not a failed attempt: nothing is retried, and no failure is counted.
                    LandStep::Waiting => return ItemEnd::Waiting,
                    // The run ends for the budget; the job is not tried again and no failure is counted.
                    LandStep::Budget => return ItemEnd::Budget,
                    LandStep::NotLanded => {}
                }
            }
            failures += 1;
            if failures >= ATTEMPTS {
                // The last failure may itself have paused the line. That is the scope guard's doing: pass
                // the item over and let the batch go on. A line the guard has only flagged (a flag still
                // dispatches, so the item had both attempts) is passed over the same way, with the flag
                // reason. An item whose line is neither paused nor flagged is passed over too (see
                // `ItemEnd::Failed`): one item's failures are not a reason to end the batch.
                if let Some(reason) = self.paused_reason(item) {
                    return ItemEnd::Paused(reason);
                }
                // The item's own failures may have used up the line's attempts: it is then closed as deemed
                // impossible, with the diagnosis, and not "failed twice".
                if let Some(reason) = self.impossible_reason(item) {
                    return self.deem(&item.job, reason, false);
                }
                // A line with two or three attempts that did not land is owed a retry. It is written down as a
                // queued request before the flag is looked at, so a flagged line still retries: the next wave
                // of this drain runs it, and a drain that ends first leaves it for the next one.
                match self.steps.owe_retry(last_job) {
                    Ok(Some(note)) => return ItemEnd::Retrying(note),
                    Ok(None) => {}
                    Err(e) => self.note(format!(
                        "item {} did not land and its retry could not be queued: {e:#}; run `athena retry {last_job}` to retry it",
                        item.job
                    )),
                }
                if let Some(reason) = self.flagged_reason(item) {
                    return ItemEnd::Flagged(reason);
                }
                // The item's own failure may have made the landing hold: it is then waiting for the sweep and
                // not "failed twice".
                return match self.held_reason(item) {
                    Some(reason) => ItemEnd::Awaiting(reason),
                    None => ItemEnd::Failed,
                };
            }
        }
    }

    /// The reason the line of `item` waits for the landing sweep, if it does.
    fn held_reason(&self, item: &Item) -> Option<String> {
        self.steps
            .held(std::slice::from_ref(&item.job))
            .into_iter()
            .next()
            .map(|(_, reason)| reason)
    }

    /// The reason the line of `item` used up its attempts, if it did.
    fn impossible_reason(&self, item: &Item) -> Option<String> {
        self.steps
            .impossible(std::slice::from_ref(&item.job))
            .into_iter()
            .next()
            .map(|(_, reason)| reason)
    }

    /// Closes `job` (the item's line, or a set-aside request when `set_aside`) as deemed impossible and says
    /// so as the item's end. A write that fails leaves the item passed over with the old reason and the error:
    /// nothing is closed, and the next drain asks again.
    fn deem(&self, job: &str, reason: String, set_aside: bool) -> ItemEnd {
        match self.steps.deem_impossible(job) {
            Ok(text) => ItemEnd::Impossible(text),
            Err(e) => {
                let shown = format!(
                    "{reason}; it could not be closed as deemed impossible: {}",
                    one_line(&format!("{e:#}"))
                );
                if set_aside {
                    ItemEnd::SetAside(shown)
                } else {
                    ItemEnd::Awaiting(shown)
                }
            }
        }
    }

    /// An item that ended before its attempts did (the budget, the job limit, a stop, a held dispatch and the
    /// like) may leave its line with two or three attempts that did not land and no open request: nothing
    /// would then run the line again. The retry it is owed is queued, or, when the line used up its attempts,
    /// the line is closed as deemed impossible, and the report says so. A line whose own request is still open
    /// writes nothing: that request is the retry. A write that fails is shown, with the way to retry by hand.
    fn settle_cut_short(&self, item: &Item, last_job: &str, end: &ItemEnd) {
        if !matches!(
            end,
            ItemEnd::Budget
                | ItemEnd::JobLimit
                | ItemEnd::Stop
                | ItemEnd::Idle
                | ItemEnd::Held
                | ItemEnd::NeedsAccepting
                | ItemEnd::Skipped
        ) {
            return;
        }
        if self.impossible_reason(item).is_some() {
            match self.steps.deem_impossible(last_job) {
                Ok(text) => self.note_once(format!("item {} was cut short: {}", item.job, one_line(&text))),
                Err(e) => self.note(format!(
                    "item {} was cut short and its line could not be closed as deemed impossible: {e:#}",
                    item.job
                )),
            }
            return;
        }
        match self.steps.owe_retry(last_job) {
            Ok(Some(text)) => self.note_once(format!("item {} was cut short: {}", item.job, one_line(&text))),
            Ok(None) => {}
            Err(e) => self.note(format!(
                "item {} was cut short and its retry could not be queued: {e:#}; run `athena retry {last_job}` to retry it",
                item.job
            )),
        }
    }

    /// Decides whether the verified job `job`, which went stale, is carried: `true` when
    /// [`Steps::stale_changes`] says its kept candidate can be merged onto the new tip, so the next attempt
    /// reads it again as a retry (`athena retry`). The drain notes what the changed files mean for that retry,
    /// by the rule of [`stale_paths`]. Disjoint: a clean merge is expected, with no producer run. Overlapping:
    /// the shared paths are named, and git's merge decides whether a producer runs. Unknown scope: the
    /// candidate changed only the shared append-only files, so no path can be called disjoint or overlapping.
    /// Either way what lands has been checked and verified on the merged tree, so the verdict decides only what
    /// the note promises. `false` leaves the attempt to end as a failed one.
    fn carry_stale(&self, job: &str) -> bool {
        let Some(changes) = self.steps.stale_changes(job) else {
            return false;
        };
        let overlapping = stale_paths(&changes.candidate, &changes.main);
        let text = if group_paths(&changes.candidate).is_empty() {
            format!(
                "{job} went stale: governed files changed on the branch, and its candidate changes only shared files, so its scope is unknown; carrying it onto the new tip with one retry, checked and verified again there"
            )
        } else if overlapping.is_empty() {
            format!(
                "{job} went stale: no governed file changed on the branch overlaps its files; carrying its candidate onto the new tip with one retry, checked and verified again there (a clean merge needs no producer run)"
            )
        } else {
            format!(
                "{job} went stale: {} changed on the branch and overlap its files; one retry carries its candidate onto the new tip, where git's merge decides whether a producer runs, and what lands is checked and verified again there",
                overlapping.join(", ")
            )
        };
        self.note(text);
        true
    }

    /// The request that `item` is set aside as needing rewording, if it is, with the reason: asked for its own
    /// job and for the job it last had (a retry job made in this drain is read in place of an interrupted one).
    fn set_aside_reason(&self, item: &Item, last_job: &str) -> Option<(String, String)> {
        let mut jobs = vec![item.job.clone()];
        if last_job != item.job {
            jobs.push(last_job.to_string());
        }
        self.steps.set_aside(&jobs).into_iter().next()
    }

    /// The reason `item` is a structural pass that code health retired, if it is: asked for its own job and
    /// for the job it last had.
    fn retired_reason(&self, item: &Item, last_job: &str) -> Option<String> {
        let mut jobs = vec![item.job.clone()];
        if last_job != item.job {
            jobs.push(last_job.to_string());
        }
        self.steps
            .retired(&jobs)
            .into_iter()
            .next()
            .map(|(_, reason)| reason)
    }

    /// The reason the scope guard has only flagged the line of `item`, if it has.
    fn flagged_reason(&self, item: &Item) -> Option<String> {
        self.steps
            .flagged(std::slice::from_ref(&item.job))
            .into_iter()
            .next()
            .map(|(_, reason)| reason)
    }

    /// The reason the scope guard has paused the line of `item`, if it has.
    fn paused_reason(&self, item: &Item) -> Option<String> {
        self.steps
            .paused(std::slice::from_ref(&item.job))
            .into_iter()
            .next()
            .map(|(_, reason)| reason)
    }

    /// The stale-reading re-check, made when the job of a reading made ahead starts. A landing since the
    /// reading began may have changed a path the reading touches; if none did, the reading is used as it is.
    /// Otherwise the drain notes which paths and asks [`Steps::recheck`]: a reading that still holds is kept,
    /// and one that does not is replaced by [`Steps::reread`].
    fn vet(&self, item: &Item, made: Ahead) -> Source {
        // The plan entry as the records stand now, else the one the queue view carried.
        let touches = match self.steps.plan_entry(&item.job) {
            Some(entry) => entry.touches,
            None => self
                .st()
                .touches
                .get(&item.job)
                .cloned()
                .unwrap_or_default(),
        };
        let landed: Vec<String> = {
            let st = self.st();
            st.landings
                .iter()
                .skip(made.seen)
                .flatten()
                .cloned()
                .collect()
        };
        // What was paid for the reading was charged when it was made.
        let read = Read {
            cost: 0.0,
            ..made.read
        };
        let hit = stale_paths(&touches, &landed);
        if hit.is_empty() {
            return Source::Given(read);
        }
        self.note(format!(
            "the reading of {} is stale: it was made before a landing changed {}, which it touches; checking that it still holds",
            item.job,
            hit.join(", ")
        ));
        if self.steps.recheck(&item.job, &hit) {
            Source::Given(read)
        } else {
            self.note(format!(
                "the reading of {} no longer holds; reading it again",
                item.job
            ));
            Source::Reread
        }
    }

    /// Approves the proposals the ladder lets their role change. Each approval reads a job, so it must leave
    /// room for that job's run and stay under the job limit. Returns the jobs it made, and the proposals it
    /// left open (with a note saying why).
    fn approve_all(&self, proposals: Vec<Waiting>) -> (Vec<Item>, Vec<Waiting>) {
        let mut approved = Vec::new();
        let mut left = Vec::new();
        for proposal in proposals {
            let room = {
                let st = self.st();
                (st.started as usize + approved.len()) < self.limits.max_jobs as usize
                    && st.budget.fits(self.caps.read + self.caps.run)
            };
            if !room {
                self.note(format!(
                    "proposal {} is within its role's limit but was not approved: no room in the job limit or the budget",
                    proposal.id
                ));
                left.push(proposal);
                continue;
            }
            let approval = self.steps.approve(&proposal.id);
            self.st().budget.add(approval.cost);
            match (approval.job, approval.error) {
                (Some(job), None) => {
                    self.ui
                        .line(&format!("drain      approved {} → {job}", proposal.id));
                    approved.push(Item {
                        job,
                        title: proposal.title,
                        read: true,
                        interrupted: false,
                    });
                }
                (_, error) => {
                    self.note(format!(
                        "proposal {} could not be approved: {}",
                        proposal.id,
                        error.unwrap_or_else(|| "no job was made".into())
                    ));
                    left.push(proposal);
                }
            }
        }
        (approved, left)
    }

    /// The planning pass. Reads every unread request whose plan from its own words is incomplete, so that the
    /// reading (not a default) can fill the plan: without this an unread vague request would be refused for
    /// being unread and stay in the queue forever. Each such read must fit the budget and the job limit like
    /// any other. An item whose plan is still incomplete after its reading is refused with the reason; one
    /// whose plan is complete is marked read and runs without a second reading. Unread items whose plan is
    /// already complete are left for the loop to read when it works them, in plan order.
    ///
    /// Returns the coordinated plan; its `refused` also holds the items that could not be read.
    ///
    /// `reserve` is what must fit the budget besides what is spent before an item is read: the read cap plus
    /// the run cap for `drain`, which goes on to run the item, and the read cap alone for `plan`, which runs
    /// nothing.
    fn prepare(&self, view: &mut QueueView, reserve: f64) -> Plan {
        // A view made after this run began is joined with what the run remembers: the jobs it approved (a
        // queue may not list them), the readings it made and the items it could not read.
        let carry = self.st().carry.clone();
        let absent: Vec<Item> = carry
            .approved
            .iter()
            .map(|(item, _)| item)
            .filter(|item| !view.items.iter().any(|i| i.job == item.job))
            .cloned()
            .collect();
        if !absent.is_empty() {
            let (read, unread): (Vec<Item>, Vec<Item>) = view.items.drain(..).partition(|i| i.read);
            view.items = read.into_iter().chain(absent).chain(unread).collect();
        }
        let mut entry_added = false;
        for entry in carry.approved.iter().filter_map(|(_, e)| e.as_ref()) {
            if !view.plan.iter().any(|p| p.id == entry.id) {
                view.plan.push(entry.clone());
                entry_added = true;
            }
        }
        if entry_added {
            let items = &view.items;
            let place = |id: &str| items.iter().position(|i| i.job == id).unwrap_or(usize::MAX);
            view.plan.sort_by_key(|e| place(&e.id));
        }
        for item in &mut view.items {
            if let Some((read, _)) = carry.prepared.get(&item.job) {
                item.read = *read;
            }
        }
        for entry in &mut view.plan {
            if let Some((_, stored)) = carry.prepared.get(&entry.id)
                && !entry.missing().is_empty()
            {
                // The stored entry is from this run's earlier read; whether the user holds the item is read
                // again each time.
                let on_hold = entry.on_hold;
                *entry = stored.clone();
                entry.on_hold = on_hold;
            }
        }
        let mut forced: Vec<Refusal> = carry.forced.clone();
        // Items on a line the scope guard has paused: asked once for the whole queue, before any read. Such an
        // item is not read to fill its plan, and is held back below.
        let paused: BTreeMap<String, String> = {
            let ids: Vec<String> = view.items.iter().map(|i| i.job.clone()).collect();
            self.steps.paused(&ids).into_iter().collect()
        };
        // Items on a line that waits for the landing sweep are held the same way, unless the line is also
        // paused (the pause reason wins). Nothing is written here: `athena plan` calls this too, and the
        // lines that used up their attempts are closed by `close_terminal`, which only the drain calls.
        let awaiting: BTreeMap<String, String> = {
            let ids: Vec<String> = view.items.iter().map(|i| i.job.clone()).collect();
            self.steps
                .held(&ids)
                .into_iter()
                .filter(|(id, _)| !paused.contains_key(id))
                .collect()
        };
        // Items on a line that used up its attempts are held back too: the drain closes them as deemed
        // impossible, and they are never read to fill a plan.
        let impossible: BTreeMap<String, String> = {
            let ids: Vec<String> = view.items.iter().map(|i| i.job.clone()).collect();
            self.steps
                .impossible(&ids)
                .into_iter()
                .filter(|(id, _)| !paused.contains_key(id) && !awaiting.contains_key(id))
                .collect()
        };
        // Items set aside as needing rewording (their last two reads were refused by the same rule) are held
        // back the same way, and never read to fill a plan. A line that is paused, waits for the landing
        // sweep or used up its attempts keeps its own reason.
        let rewording: BTreeMap<String, String> = {
            let ids: Vec<String> = view.items.iter().map(|i| i.job.clone()).collect();
            self.steps
                .set_aside(&ids)
                .into_iter()
                .filter(|(id, _)| {
                    !paused.contains_key(id)
                        && !awaiting.contains_key(id)
                        && !impossible.contains_key(id)
                })
                .filter(|(id, _)| !forced.iter().any(|f| &f.id == id))
                .collect()
        };
        for idx in 0..view.items.len() {
            // An interrupted job was read before it ran; its retry reads the request again.
            if view.items[idx].read || view.items[idx].interrupted {
                continue;
            }
            let id = view.items[idx].job.clone();
            if paused.contains_key(&id)
                || awaiting.contains_key(&id)
                || impossible.contains_key(&id)
                || rewording.contains_key(&id)
            {
                continue;
            }
            // Read by an earlier plan of this run: not read or paid for again.
            if carry.prepared.contains_key(&id) {
                continue;
            }
            let Some(pos) = view.plan.iter().position(|e| e.id == id) else {
                continue;
            };
            // An item the user put on hold is not read or paid for: it is not worked until released.
            if view.plan[pos].on_hold || view.plan[pos].missing().is_empty() {
                continue;
            }
            if self.steps.stop_requested() {
                break;
            }
            let room = {
                let st = self.st();
                st.started < self.limits.max_jobs && st.budget.fits(reserve)
            };
            if !room {
                self.note_once(format!(
                    "item {id} was not read to fill its plan: no room in the job limit or the budget"
                ));
                continue;
            }
            self.ui.line(&format!(
                "plan       {id} is underspecified ({}); reading it",
                view.plan[pos].missing().join(", ")
            ));
            let read = self.steps.read(ReadOf::Queued(&id));
            {
                let mut st = self.st();
                st.budget.add(read.cost);
                st.read_cost.insert(id.clone(), read.cost);
            }
            if let Some(entry) = self.steps.plan_entry(&id) {
                view.plan[pos] = entry;
            }
            let title = view.plan[pos].title.clone();
            if read.job.is_none() || read.error.is_some() {
                let why = read.error.as_deref().unwrap_or("no job was made");
                let mut r = Refusal::lacking(&id, &title, vec!["reading".into()]);
                r.reason = format!("the request could not be read: {why}");
                // This read may have been the second refusal by one rule: the request then needs rewording.
                if let Some((_, reason)) = self.steps.set_aside(std::slice::from_ref(&id)).pop() {
                    r.reason = reason;
                }
                self.remember_reading(&id, false, &view.plan[pos], Some(&r));
                forced.push(r);
                continue;
            }
            view.items[idx].read = read.runnable;
            let mut refusal = None;
            if !read.runnable && view.plan[pos].missing().is_empty() {
                let mut r = Refusal::lacking(&id, &title, vec!["capability".into()]);
                r.reason =
                    "it was read, but no capability fits the request, so there is nothing to run"
                        .into();
                refusal = Some(r.clone());
                forced.push(r);
            } else if !view.plan[pos].missing().is_empty() {
                self.note(format!(
                    "item {id} was read, but its plan is still incomplete; correct or answer it with `athena correct {id}`"
                ));
            }
            self.remember_reading(&id, view.items[idx].read, &view.plan[pos], refusal.as_ref());
        }
        // A paused item is held back, and so is everything that depends on it, as `Plan::build_with` holds the
        // dependents of an item it holds: a dependency on an id outside the entries would count as met.
        let mut held: BTreeMap<String, String> = paused
            .into_iter()
            .chain(awaiting.iter().map(|(id, r)| (id.clone(), r.clone())))
            .chain(impossible.iter().map(|(id, r)| (id.clone(), r.clone())))
            .chain(rewording.iter().map(|(id, r)| (id.clone(), r.clone())))
            .filter(|(id, _)| !forced.iter().any(|f| &f.id == id))
            .collect();
        // The held items, and what depends on them, whose line waits for the landing sweep and is not paused.
        let mut awaiting_ids: BTreeSet<String> = awaiting
            .keys()
            .filter(|id| held.contains_key(*id))
            .cloned()
            .collect();
        // The held items, and what depends on them, whose line used up its attempts.
        let mut impossible_ids: BTreeSet<String> = impossible
            .keys()
            .filter(|id| held.contains_key(*id))
            .cloned()
            .collect();
        // The held items, and what depends on them, that wait for a person to reword a request.
        let mut rewording_ids: BTreeSet<String> = rewording
            .keys()
            .filter(|id| held.contains_key(*id))
            .cloned()
            .collect();
        loop {
            // (item, the item it waits on)
            let more: Vec<(String, String)> = view
                .plan
                .iter()
                .filter(|e| !held.contains_key(&e.id) && !forced.iter().any(|f| f.id == e.id))
                .filter_map(|e| {
                    let on = e.depends_on.iter().find(|d| held.contains_key(*d))?;
                    Some((e.id.clone(), on.clone()))
                })
                .collect();
            if more.is_empty() {
                break;
            }
            for (id, on) in more {
                let reason = if rewording_ids.contains(&on) {
                    rewording_ids.insert(id.clone());
                    format!("depends on {on}, which needs rewording")
                } else {
                    let why = if awaiting_ids.contains(&on) {
                        awaiting_ids.insert(id.clone());
                        "waiting for the landing sweep"
                    } else if impossible_ids.contains(&on) {
                        impossible_ids.insert(id.clone());
                        "deemed impossible"
                    } else {
                        "paused"
                    };
                    format!("depends on {on}, which is held back: its line is {why}")
                };
                held.insert(id, reason);
            }
        }
        {
            let mut st = self.st();
            st.set_aside_held = rewording
                .into_iter()
                .filter(|(id, _)| rewording_ids.contains(id))
                .collect();
            st.impossible_held = impossible
                .into_iter()
                .filter(|(id, _)| impossible_ids.contains(id))
                .collect();
        }
        let entries: Vec<PlanEntry> = view
            .plan
            .iter()
            .filter(|e| !forced.iter().any(|f| f.id == e.id) && !held.contains_key(&e.id))
            .cloned()
            .collect();
        // Items over a priority cap are demoted one tier in memory; the order is judged against the tiers it
        // was built from, so a demotion is not reported as a contradiction.
        // Athena's own improvement requests get a guaranteed turn: the run's count of dispatches since the last
        // one, and what it has dispatched, decide whose place is due.
        let mut improvement = self.steps.improvement();
        {
            let mut st = self.st();
            improvement.since_turn = st.since_turn;
            improvement.tried = st.tried.clone();
            st.improving = improvement.items.iter().cloned().collect();
        }
        let (mut plan, entries) = Plan::build_improving(
            &entries,
            &self.steps.job_history(),
            self.steps.priority_caps(),
            &self.steps.person_set(),
            &improvement,
        );
        for contradiction in plan.priority_violations(&entries) {
            self.note_once(format!("plan order contradicts priority: {contradiction}"));
        }
        for d in &plan.demoted {
            let title = entries
                .iter()
                .find(|e| e.id == d.id)
                .map_or("", |e| e.title.as_str());
            self.note_once(format!(
                "demoted {} · {title} from {} to {}: over the {} cap of {}",
                d.id,
                d.from.as_str(),
                d.to.as_str(),
                d.from.as_str(),
                d.cap
            ));
        }
        plan.refused.extend(forced);
        // In queue order, so the list does not depend on the map.
        for (id, title) in view.items.iter().map(|i| (&i.job, &i.title)) {
            if let Some(reason) = held.get(id) {
                let title = view
                    .plan
                    .iter()
                    .find(|e| &e.id == id)
                    .map_or(title.as_str(), |e| e.title.as_str());
                plan.refused.push(Refusal::held(id, title, reason));
            }
        }
        self.st().pause_held = held;
        plan
    }

    /// Counts the items of `wave` as dispatched, in wave order: an improvement request restarts the count the
    /// plan's guaranteed turn is measured from, any other item adds to it. An improvement request that `plan`
    /// (the plan the wave came from) gave a turn is recorded for the report with its title from `entries`.
    fn note_dispatch(&self, wave: &[String], plan: &Plan, entries: &[PlanEntry]) {
        let mut st = self.st();
        for id in wave {
            st.dispatched += 1;
            if !st.improving.contains(id) {
                st.since_turn += 1;
                continue;
            }
            st.since_turn = 0;
            if let Some(turn) = plan.turns.iter().find(|t| &t.id == id) {
                let title = entries
                    .iter()
                    .find(|e| &e.id == id)
                    .map_or_else(String::new, |e| e.title.clone());
                let dispatch = st.dispatched;
                st.improvement_turns.push(ImprovementTaken {
                    job: id.clone(),
                    title,
                    dispatch,
                    moved: turn.moved,
                });
            }
        }
    }

    /// Closes, as deemed impossible, the items the last plan held back because their line used up its attempts
    /// or because their request is set aside as needing rewording ([`Steps::deem_impossible`]). An item held
    /// back never reaches [`Drain::attempts`], so this is where the backlog is closed. What was recorded
    /// replaces the plan's reason for the item, so the report shows it once. A close that fails leaves the item
    /// passed over with its old reason, and the error is noted; the next plan asks again. Only the drain calls
    /// this: `athena plan` writes nothing.
    fn close_terminal(&self) {
        let (impossible, set_aside) = {
            let st = self.st();
            (st.impossible_held.clone(), st.set_aside_held.clone())
        };
        for (id, _) in impossible.iter().chain(set_aside.iter()) {
            match self.steps.deem_impossible(id) {
                Ok(text) => {
                    self.note_once(format!(
                        "item {id} is deemed impossible: {}",
                        one_line(&text)
                    ));
                    let mut st = self.st();
                    st.pause_held.insert(id.clone(), text);
                    st.set_aside_held.remove(id);
                    st.impossible_held.remove(id);
                }
                Err(e) => self.note_once(format!(
                    "item {id} could not be closed as deemed impossible: {}",
                    one_line(&format!("{e:#}"))
                )),
            }
        }
    }

    /// One "passed over" line for each item the last plan held for a paused line, unless this run has worked it.
    /// It names the line and how to lift the pause, and is printed as soon as the plan is made, before any other
    /// item runs.
    fn pass_over_paused(&self) {
        let (held, tried) = {
            let st = self.st();
            (st.pause_held.clone(), st.tried.clone())
        };
        for (id, reason) in held.iter().filter(|(id, _)| !tried.contains(*id)) {
            self.pass_over(id, reason);
        }
    }

    /// Records that the planning pass read `id`, so a later plan of the run neither reads nor pays for it again.
    fn remember_reading(&self, id: &str, read: bool, entry: &PlanEntry, refusal: Option<&Refusal>) {
        let mut st = self.st();
        st.carry
            .prepared
            .insert(id.to_string(), (read, entry.clone()));
        st.carry.forced.extend(refusal.cloned());
    }

    /// At the end of the run, one "passed over" line for every item of the last plan that was not worked and
    /// has none yet: the refused (which includes the held and the unreadable), the cyclic, an item of the last
    /// wave that never started, and the planned items the run ended before reaching. `wave` is the ids of
    /// the last wave worked. An item is logged only now, not when first seen, because a new plan can make it
    /// workable.
    fn sweep(&self, view: &QueueView, plan: &Plan, wave: &[String]) {
        let tried = self.st().tried.clone();
        for refusal in &plan.refused {
            if !tried.contains(&refusal.id) {
                self.pass_over(&refusal.id, &refusal.reason);
            }
        }
        for id in plan.cyclic.iter().filter(|id| !tried.contains(*id)) {
            self.pass_over(
                id,
                &format!(
                    "it waits on other items in a loop ({}), so none of them is worked",
                    plan.cyclic.join(", ")
                ),
            );
        }
        let why = self.st().stop.map_or(Stop::QueueEmpty.label(), Stop::label);
        let not_started: Vec<&String> = {
            let st = self.st();
            wave.iter().filter(|id| !st.done.contains(*id)).collect()
        };
        for id in not_started {
            self.pass_over(id, &format!("run ended first: {why}"));
        }
        let entry_of = |id: &str| view.plan.iter().find(|e| e.id == id);
        let last_wave: Vec<&PlanEntry> = wave.iter().filter_map(|id| entry_of(id)).collect();
        for batch in batches_for(&view.items, &view.plan, plan, &tried) {
            for item in batch {
                let mut reason = format!("run ended first: {why}");
                let clash = entry_of(&item.job).and_then(|mine| {
                    last_wave
                        .iter()
                        .find_map(|other| shared_path(mine, other).map(|p| (p, other.id.clone())))
                });
                if let Some((path, other)) = clash {
                    reason.push_str(&format!(
                        "; it shares {path} with {other}, so it was waiting for it"
                    ));
                }
                self.pass_over(&item.job, &reason);
            }
        }
    }

    /// Rates the page after a landing. Returns the stop reason when the rating ends the run.
    fn rate(&self) -> Option<Stop> {
        let _one_at_a_time = self.landing.lock().unwrap_or_else(PoisonError::into_inner);
        // The landing lock stays held while the rating waits for calls in flight: they need nothing it keeps.
        if !self.reserve(self.st(), self.caps.rate).1 {
            return Some(Stop::BudgetSpent);
        }
        let rate = self.steps.rate();
        {
            let mut st = self.st();
            st.budget.release(self.caps.rate);
            st.budget.add(rate.cost);
        }
        match rate.rating {
            Some(value) => {
                // The only place a rating of this run is made, and it is made after a landing.
                let (after_landing, outcome_landings) = {
                    let mut st = self.st();
                    let after_landing = !st.landed.is_empty();
                    st.held_back = None;
                    st.rating = Some(RatingLine {
                        value,
                        after_landing,
                        met_target: false,
                    });
                    (after_landing, st.outcome_landings)
                };
                let rated_enough = after_landing && value >= self.limits.target_rating;
                if !rated_enough {
                    return None;
                }
                // A rating after landings that left the page's sources alone says nothing new about the page.
                if outcome_landings == 0 {
                    self.ui.line(&format!(
                        "drain      rating {value} reached the target but no landing changed the outcome"
                    ));
                    return None;
                }
                // A rating cannot catch a wrong fact, so it ends the run only with a passing source check. The
                // check is a model call per study, so its whole cap must fit before it starts.
                let cap = self.steps.check_cap();
                {
                    let (mut st, room) = self.reserve(self.st(), cap);
                    if !room {
                        st.notes.push(format!(
                            "the source check was not made: the budget is spent (its cap is ${cap:.2})"
                        ));
                        return Some(Stop::BudgetSpent);
                    }
                }
                let check = self.steps.check_page();
                {
                    let mut st = self.st();
                    st.budget.release(cap);
                    st.budget.add(check.cost);
                }
                if !check.passed {
                    self.ui.line(&format!(
                        "drain      rating {value} reached the target but the source check failed: {}",
                        check.detail
                    ));
                    self.st().held_back = Some(check.detail);
                    return None;
                }
                self.st().rating = Some(RatingLine {
                    value,
                    after_landing,
                    met_target: true,
                });
                Some(Stop::TargetMet)
            }
            None => {
                self.note(format!(
                    "the page could not be rated: {}",
                    rate.error.as_deref().unwrap_or("no rating")
                ));
                None
            }
        }
    }
}

impl<S: Steps + ?Sized, U: Ui + ?Sized> Drain<'_, S, U> {
    fn new<'a>(steps: &'a S, ui: &'a U, caps: Caps, limits: Limits) -> Drain<'a, S, U> {
        Drain {
            steps,
            ui,
            caps,
            limits,
            state: Mutex::new(State {
                budget: Budget::new(limits.budget_usd),
                jobs: Vec::new(),
                started: 0,
                landed: Vec::new(),
                outcome_landings: 0,
                rating: None,
                held_back: None,
                notes: Vec::new(),
                rebuild_due: false,
                rebuild_output: None,
                unreadable_config: None,
                read_cost: Default::default(),
                stop: None,
                ahead: BTreeMap::new(),
                reading: BTreeSet::new(),
                pumped: BTreeSet::new(),
                begun: BTreeSet::new(),
                done: BTreeSet::new(),
                landings: Vec::new(),
                touches: BTreeMap::new(),
                batch: 0,
                pump_done: false,
                pump_gone: false,
                crashed: false,
                tried: BTreeSet::new(),
                dispatched: 0,
                since_turn: 0,
                improving: BTreeSet::new(),
                improvement_turns: Vec::new(),
                passed_over: BTreeSet::new(),
                pause_held: BTreeMap::new(),
                set_aside_held: BTreeMap::new(),
                impossible_held: BTreeMap::new(),
                carry: Carry::default(),
                queue: LandingQueue::default(),
                rebases: RebaseTally::default(),
                owing: BTreeSet::new(),
                wave_from: 0,
            }),
            landing: Mutex::new(()),
            wake: Condvar::new(),
        }
    }

    /// Rebuilds and installs Athena after a landing when one is due: a landing touched [`BUILD_PATHS`] since
    /// the last rebuild (the flag), or the installed build is behind the checkout ([`Steps::build_stale`]).
    /// The second trigger catches what the path list misses, such as a landing whose changed paths could not
    /// be read, or a head another process moved. Returns whether it installed a new build, or None when the
    /// rebuild failed (the run is then ended with [`Stop::RebuildFailed`], which replaces any other reason: the
    /// installed binary is stale, and the build output is what the user needs). Landings wait while it builds,
    /// because a landing moves the checkout the build reads.
    fn rebuild_if_due(&self) -> Option<bool> {
        let _one_at_a_time = self.landing.lock().unwrap_or_else(PoisonError::into_inner);
        let flagged = std::mem::take(&mut self.st().rebuild_due);
        if !flagged && self.steps.build_stale().is_none() {
            return Some(false);
        }
        self.rebuild_current(flagged)
    }

    /// Builds and installs Athena until the installed build matches the checkout, at most [`REBUILDS`] times,
    /// and returns as [`Drain::rebuild_if_due`] does. The caller holds the landing lock. A build that fails
    /// ends the run at once, because the same source fails the same way. A build that installs but leaves the
    /// installed build behind the checkout is tried once more (the head may have moved while it ran); if it
    /// is still behind, the run ends with [`Stop::RebuildFailed`] and the output says so, because a restart
    /// onto that build would meet the start check's refusal. `flagged` says whether a landing touched
    /// [`BUILD_PATHS`], which only changes the line printed.
    fn rebuild_current(&self, flagged: bool) -> Option<bool> {
        self.ui.line(if flagged {
            "drain      the landing changed Athena's own code; rebuilding and installing it (setup.sh)"
        } else {
            "drain      the installed build is behind the checkout; rebuilding and installing it (setup.sh)"
        });
        let mut built = 0;
        loop {
            built += 1;
            match self.steps.rebuild() {
                Ok(Rebuild::Installed) => {
                    self.ui.line("drain      Athena rebuilt and installed");
                    let Some(behind) = self.steps.build_stale() else {
                        return Some(true);
                    };
                    if built < REBUILDS {
                        self.ui.line(
                            "drain      the installed build is still behind the checkout; rebuilding once more",
                        );
                        continue;
                    }
                    self.ui.line(
                        "drain      the installed build is still behind the checkout; stopping",
                    );
                    let mut st = self.st();
                    st.rebuild_output = Some(format!(
                        "the installed build is still behind the checkout after {built} rebuilds: {behind}"
                    ));
                    st.stop = Some(Stop::RebuildFailed);
                    return None;
                }
                Ok(Rebuild::NotApplicable) => return Some(false),
                Err(output) => {
                    self.ui.line("drain      rebuild failed; stopping");
                    let mut st = self.st();
                    st.rebuild_output = Some(output);
                    st.stop = Some(Stop::RebuildFailed);
                    return None;
                }
            }
        }
    }

    /// The last look before a pass that ended as [`Stop::Rebuilt`] hands over to the new binary: the installed
    /// build is compared with the checkout once more, and rebuilt if it is behind, because the restart would
    /// otherwise be refused by the start check. A head can move after the per-landing rebuild (another worker's
    /// landing, another process). Called once the workers have joined, before the report takes the state, as
    /// the build takes the landing lock and must not hold the state. Nothing is built for a run that does not
    /// restart: another stop reason, or a stop asked for.
    fn last_look_before_restart(&self) {
        let _one_at_a_time = self.landing.lock().unwrap_or_else(PoisonError::into_inner);
        if self.st().stop != Some(Stop::Rebuilt) || self.steps.stop_requested() {
            return;
        }
        if self.steps.build_stale().is_some() {
            self.rebuild_current(false);
        }
    }

    /// Ends the run when `reason`, the last failure of an item, was caused by the environment (the login or the
    /// disk), not by the item: the next item would fail the same way.
    fn stop_for_environment(&self, reason: &str) {
        if matches!(
            StopCause::of(reason),
            StopCause::ProducerAuth | StopCause::LowDisk
        ) {
            self.set_stop(Stop::Environment);
        }
    }

    /// What a worker does when its item has ended: a landed item is followed by a rating, and a reason to
    /// stop ends the run for every worker. One item's failure stops no job already in flight.
    fn finish(&self, item: &Item, end: ItemEnd) {
        match end {
            ItemEnd::Landed => {
                let Some(rebuilt) = self.rebuild_if_due() else {
                    return;
                };
                // Keyed on the fact that the landed config is unreadable, not on the stop reason: the stop
                // keeps the first reason found, so another worker's earlier stop must not hide this.
                let unreadable = self.st().unreadable_config.is_some();
                if unreadable {
                    // Rating reads the config this running build cannot parse, so it is skipped.
                    if rebuilt {
                        // The installed binary is now the newer build, which reads the landed config: the
                        // reinstall advice no longer applies. Only a reinstall stop becomes the restart;
                        // another worker's earlier reason stands.
                        let mut st = self.st();
                        st.unreadable_config = None;
                        if st.stop == Some(Stop::NeedsReinstall) {
                            st.stop = Some(Stop::Rebuilt);
                        }
                    }
                    return;
                }
                if let Some(reason) = self.rate() {
                    self.set_stop(reason);
                }
                // The first reason found stands; a run that is ending anyway has still been rebuilt.
                if rebuilt {
                    self.set_stop(Stop::Rebuilt);
                }
            }
            ItemEnd::Failed => {
                // One item's double failure is the scope guard's and Hestia's to judge: record it and go on.
                // A cause in the environment (the login, the usage limit, the disk) is not about this item:
                // the next item would fail the same way, so the run ends.
                let reason = self.last_reason(&item.job, "its last attempt did not pass");
                // An attempt that passed but did not land has its landing text on its line, not its run's.
                let shown = self
                    .last_landing_failure(&item.job)
                    .unwrap_or_else(|| reason.clone());
                self.pass_over(
                    &item.job,
                    &format!("failed twice; left for the scope guard and Hestia: {shown}"),
                );
                // (A usage limit never gets here: `run_job` ends the run at its first job, [`Stop::UsageLimit`].)
                self.stop_for_environment(&reason);
            }
            ItemEnd::Retrying(note) => {
                // The item failed and its line is owed a retry, which is queued: a later wave runs it. A cause
                // in the environment is still not about this item, so the run ends as for a plain failure.
                let reason = self.last_reason(&item.job, "its last attempt did not pass");
                self.pass_over(&item.job, &format!("failed; {}", one_line(&note)));
                self.note_once(format!("item {} failed: {}", item.job, one_line(&note)));
                self.stop_for_environment(&reason);
            }
            ItemEnd::Impossible(text) => {
                self.note_once(format!(
                    "item {} is deemed impossible: {}",
                    item.job,
                    one_line(&text)
                ));
                self.pass_over(&item.job, &text);
            }
            ItemEnd::Budget => {
                self.pass_over(
                    &item.job,
                    &self.last_reason(&item.job, "the budget was spent before its read and run"),
                );
                self.set_stop(Stop::BudgetSpent);
            }
            ItemEnd::JobLimit => {
                self.pass_over(&item.job, "over the job limit");
                self.set_stop(Stop::JobLimit);
            }
            ItemEnd::Stop => {
                self.pass_over(&item.job, "run ended first: stop requested");
                self.set_stop(Stop::Requested);
            }
            ItemEnd::Idle => {
                self.pass_over(&item.job, "run ended first: another job ended the run")
            }
            ItemEnd::NeedsAccepting => self.pass_over(
                &item.job,
                &format!(
                    "not ready: {}",
                    self.last_reason(&item.job, "its reading needs accepting")
                ),
            ),
            ItemEnd::Held => self.pass_over(
                &item.job,
                &format!(
                    "held: {}",
                    self.last_reason(&item.job, "it was held and a later pass runs it")
                ),
            ),
            ItemEnd::Waiting => self.pass_over(&item.job, &self.last_landing(&item.job)),
            ItemEnd::Paused(reason) | ItemEnd::Flagged(reason) | ItemEnd::Awaiting(reason) => {
                self.pass_over(&item.job, &reason)
            }
            ItemEnd::SetAside(reason) => {
                self.note_once(format!(
                    "item {} is set aside: {}",
                    item.job,
                    one_line(&reason)
                ));
                self.pass_over(&item.job, &reason);
            }
            ItemEnd::Retired(reason) => {
                self.note_once(format!(
                    "item {} is retired: {}",
                    item.job,
                    one_line(&reason)
                ));
                self.pass_over(&item.job, &format!("retired: {reason}"));
            }
            ItemEnd::Skipped => self.pass_over(
                &item.job,
                &format!(
                    "skipped: {}",
                    self.last_reason(&item.job, "the reader gave no reading twice")
                ),
            ),
        }
    }

    /// Takes items from `queue`, oldest first, until it is empty or the run has ended.
    fn take_until_done(&self, queue: &Mutex<VecDeque<Item>>) {
        let _crash = CrashOnDrop {
            state: &self.state,
            wake: &self.wake,
        };
        loop {
            if self.stopped() {
                return;
            }
            let next = queue
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front();
            let Some(item) = next else { return };
            let made = self.claim(&item);
            let end = self.work(&item, made);
            self.st().done.insert(item.job.clone());
            self.wake.notify_all();
            self.finish(&item, end);
        }
    }

    /// A worker takes `item`. If the read-ahead is reading it right now, waits for that reading to end (it is
    /// never read twice), then takes the reading made ahead, if there is one.
    fn claim(&self, item: &Item) -> Option<Ahead> {
        let mut st = self.st();
        while st.reading.contains(&item.job) && !st.pump_gone {
            st = self.pause(st);
        }
        st.ahead.remove(&item.job)
    }

    /// Waits a short while for a change of the shared state. Waiters check their condition again afterwards, so
    /// a wake-up that comes early or not at all costs only a few milliseconds.
    fn pause<'g>(&self, guard: MutexGuard<'g, State>) -> MutexGuard<'g, State> {
        self.wake
            .wait_timeout(guard, Duration::from_millis(20))
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }

    /// Holds `cap` against the budget for a call that is about to start, and returns true; the guard comes
    /// back with it. When the cap does not fit beside the calls in flight but would fit once they end
    /// ([`Room::Wait`]), waits for them. Returns false, holding nothing, when what is spent has reached
    /// the budget ([`Room::Short`]) or when a thread has panicked, since a cap it held may never come back.
    fn reserve<'g>(
        &self,
        mut st: MutexGuard<'g, State>,
        cap: f64,
    ) -> (MutexGuard<'g, State>, bool) {
        loop {
            match st.budget.room(cap) {
                Room::Fits => {
                    st.budget.hold(cap);
                    return (st, true);
                }
                Room::Short => return (st, false),
                Room::Wait if st.crashed => return (st, false),
                Room::Wait => st = self.pause(st),
            }
        }
    }

    /// One job at a time, in order, on the calling thread.
    fn run_serial(&self, batches: Vec<Vec<Item>>) {
        for batch in batches {
            self.take_until_done(&Mutex::new(VecDeque::from(batch)));
        }
    }
}

impl<S: Steps + Sync + ?Sized, U: Ui + Sync + ?Sized> Drain<'_, S, U> {
    /// Runs each batch with up to `workers` jobs at once; the next batch starts when the batch before it is
    /// done. A batch holds items that no dependency links and whose touched paths are disjoint.
    ///
    /// With [`Steps::read_ahead`] above 0, one more thread reads (and plans) the items of the batches to come
    /// while the batch runs; see the module text. This holds for one worker as well as for several.
    ///
    /// `batches` is one wave (at most `workers` items of a group; the drain plans again before the next): the
    /// batch to run. `later` is the rest of the group and the batches of the same plan after it; it only
    /// chooses what to read ahead and is never dispatched.
    fn run_parallel(&self, batches: Vec<Vec<Item>>, later: Vec<Vec<Item>>, workers: usize) {
        let window = self.steps.read_ahead() as usize;
        if window == 0 {
            return self.run_batches(batches, workers);
        }
        let upcoming: Vec<(usize, Item)> = batches
            .iter()
            .chain(&later)
            .enumerate()
            .flat_map(|(n, batch)| batch.iter().cloned().map(move |item| (n, item)))
            .collect();
        {
            // A new wave: the read-ahead of the last one has ended. Readings it made stay for their jobs.
            let mut st = self.st();
            st.pump_done = false;
            st.pump_gone = false;
            st.batch = 0;
        }
        std::thread::scope(|scope| {
            scope.spawn(|| self.read_ahead_pump(&upcoming, window));
            // However the batches end (all run, a reason to stop, a worker's panic), the read-ahead is told to
            // end, so the scope can close.
            let _end = FlagOnDrop {
                state: &self.state,
                wake: &self.wake,
                set: |st| st.pump_done = true,
            };
            self.run_batches(batches, workers);
        });
    }

    fn run_batches(&self, batches: Vec<Vec<Item>>, workers: usize) {
        for (n, batch) in batches.into_iter().enumerate() {
            if self.stopped() {
                return;
            }
            self.st().batch = n;
            let count = workers.min(batch.len()).max(1);
            let queue = Mutex::new(VecDeque::from(batch));
            std::thread::scope(|scope| {
                for _ in 0..count {
                    scope.spawn(|| self.take_until_done(&queue));
                }
            });
        }
    }

    /// What the read-ahead does next. It considers the items of the batches after the running one, in plan
    /// order, that it has not tried and that are not read already (nor interrupted). It starts one only when
    /// every job of the running batch has started, fewer than `window` readings are held or being made, the job limit leaves room for another job and the
    /// budget fits a read and a run (as a job is started only when both fit, so nothing is read for want of
    /// money to run it), and the item's touched paths are disjoint from every job of the running batch that has
    /// not finished (an item whose paths are unknown is not read ahead beside a job in flight).
    fn pick_ahead(&self, st: &State, upcoming: &[(usize, Item)], window: usize) -> Pick {
        let touches = |item: &Item| st.touches.get(&item.job).map_or(&[][..], Vec::as_slice);
        let held = st.ahead.len() + st.reading.len();
        // The running batch starts its own jobs first: a read made ahead must not take the money, or the
        // place in the job limit, that one of them has not yet held.
        let unstarted = upcoming.iter().any(|(b, i)| {
            *b <= st.batch && !st.begun.contains(&i.job) && !st.done.contains(&i.job)
        });
        let no_room = unstarted
            || held >= window
            || st.started as usize + held >= self.limits.max_jobs as usize
            || !st.budget.fits(self.caps.read + self.caps.run);
        let mut any = false;
        for (at, (batch, item)) in upcoming.iter().enumerate() {
            if *batch <= st.batch || item.read || item.interrupted || st.pumped.contains(&item.job)
            {
                continue;
            }
            any = true;
            if no_room {
                break;
            }
            let clear = upcoming
                .iter()
                .filter(|(b, other)| *b <= st.batch && !st.done.contains(&other.job))
                .all(|(_, other)| paths_disjoint(touches(item), touches(other)));
            if clear {
                return Pick::Start(at);
            }
        }
        if any { Pick::Wait } else { Pick::Done }
    }

    /// The read-ahead thread: reads, and for a hard job plans, items of the batches to come while the running
    /// batch works, never holding more than `window` readings that no job has claimed. Every read and plan
    /// holds its cap against the budget while it runs and adds what it cost, as any other call does, and no
    /// lock is held across a call into [`Steps`]. It ends when there is nothing left to read ahead, a stop was
    /// asked for, or the batches are over.
    fn read_ahead_pump(&self, upcoming: &[(usize, Item)], window: usize) {
        let _crash = CrashOnDrop {
            state: &self.state,
            wake: &self.wake,
        };
        // If this thread ends in any way, a worker must not wait for a reading it will never finish.
        let _gone = FlagOnDrop {
            state: &self.state,
            wake: &self.wake,
            set: |st| st.pump_gone = true,
        };
        loop {
            let (at, seen) = {
                let mut st = self.st();
                loop {
                    if st.pump_done || st.stop.is_some() {
                        return;
                    }
                    match self.pick_ahead(&st, upcoming, window) {
                        Pick::Done => return,
                        Pick::Wait => st = self.pause(st),
                        Pick::Start(at) => {
                            let job = upcoming[at].1.job.clone();
                            st.pumped.insert(job.clone());
                            st.reading.insert(job);
                            st.budget.hold(self.caps.read);
                            break (at, st.landings.len());
                        }
                    }
                }
            };
            let job = upcoming[at].1.job.as_str();
            if self.steps.stop_requested() {
                let mut st = self.st();
                st.reading.remove(job);
                st.budget.release(self.caps.read);
                drop(st);
                self.wake.notify_all();
                return;
            }
            let read = self.steps.read(ReadOf::Queued(job));
            let usable = matches!(
                (&read.job, &read.error, read.runnable),
                (Some(_), None, true)
            );
            {
                let mut st = self.st();
                st.budget.release(self.caps.read);
                st.budget.add(read.cost);
                *st.read_cost.entry(job.to_string()).or_insert(0.0) += read.cost;
            }
            let mut problem = (!usable).then(|| {
                read.error
                    .clone()
                    .unwrap_or_else(|| "no capability fits the request".into())
            });
            if usable {
                // A hard job is planned too. The plan is paid for like the reading; with no room for its cap
                // it is left for when the job starts.
                let cap = self.steps.plan_cap();
                let room = {
                    let mut st = self.st();
                    let room = st.budget.fits(cap);
                    if room {
                        st.budget.hold(cap);
                    }
                    room
                };
                if room {
                    let planned = self.steps.plan_ahead(job);
                    let mut st = self.st();
                    st.budget.release(cap);
                    if let Some(planned) = planned {
                        st.budget.add(planned.cost);
                        *st.read_cost.entry(job.to_string()).or_insert(0.0) += planned.cost;
                        problem = planned.error;
                    }
                }
            }
            {
                let mut st = self.st();
                match problem {
                    None => {
                        st.ahead.insert(job.to_string(), Ahead { read, seen });
                    }
                    Some(why) => st.notes.push(format!(
                        "the reading made ahead of {job} was dropped ({why}); it is read again when it starts"
                    )),
                }
                st.reading.remove(job);
            }
            self.wake.notify_all();
        }
    }
}

/// Works the queue within `limits`, one job at a time. See the module text for the rules.
pub fn drain(steps: &dyn Steps, limits: Limits, ui: &dyn Ui) -> anyhow::Result<Report> {
    let caps = steps.caps()?;
    let d = Drain::new(steps, ui, caps, limits);
    drain_with(&d, steps, 1, |d, wave, _| d.run_serial(wave))
}

/// Works the queue like [`drain`], running up to `max_concurrency` jobs at once. The jobs of one group of the
/// plan (no dependency between them, disjoint touched paths) run side by side, at most `max_concurrency` of
/// them per wave; the drain reads the queue and plans again before the next wave, so an urgent item added
/// meanwhile starts before the rest of the group. The next group starts when the group before it is done, so
/// an item that depends on another starts only after it has finished. Landing
/// and rating stay one at a time. With `max_concurrency` 1 it runs like [`drain`], one job at a time, except
/// that it reads (and plans) the next items while the job runs when [`Steps::read_ahead`] is above 0. A worker
/// that panics ends the drain with that panic once the other workers have finished their jobs; its item is
/// not isolated.
pub fn drain_concurrent(
    steps: &(dyn Steps + Sync),
    limits: Limits,
    ui: &(dyn Ui + Sync),
    max_concurrency: u32,
) -> anyhow::Result<Report> {
    let caps = steps.caps()?;
    let d = Drain::new(steps, ui, caps, limits);
    let workers = max_concurrency.max(1) as usize;
    drain_with(&d, steps, workers, move |d, wave, later| {
        if workers == 1 && d.steps.read_ahead() == 0 {
            d.run_serial(wave);
        } else {
            d.run_parallel(wave, later, workers);
        }
    })
}

/// The batches to work from `plan`, in the order to work them: items with no plan entry first, each alone,
/// then the plan's groups in the plan's own order, without what this run has `tried`. It only filters; the
/// order is the plan's, built by [`Plan::build_with`] in `Drain::prepare` (the function `athena plan` calls).
/// The plan builds its groups from its order, so the groups flattened equal the order and filtering them
/// keeps the dispatch order the plan shows.
fn batches_for(
    items: &[Item],
    entries: &[PlanEntry],
    plan: &Plan,
    tried: &BTreeSet<String>,
) -> Vec<Vec<Item>> {
    let mut batches: Vec<Vec<Item>> = items
        .iter()
        .filter(|i| {
            !tried.contains(&i.job)
                && !entries.iter().any(|e| e.id == i.job)
                // An item the plan held back (a paused line) is not worked, entry or not.
                && !plan.refused.iter().any(|r| r.id == i.job)
        })
        .cloned()
        .map(|i| vec![i])
        .collect();
    batches.extend(
        plan.groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .filter(|id| !tried.contains(*id))
                    .filter_map(|id| items.iter().find(|i| &i.job == id).cloned())
                    .collect::<Vec<Item>>()
            })
            .filter(|group| !group.is_empty()),
    );
    batches
}

fn drain_with<'a, S: Steps + ?Sized, U: Ui + ?Sized>(
    d: &Drain<'a, S, U>,
    steps: &S,
    wave_size: usize,
    mut run: impl FnMut(&Drain<'a, S, U>, Vec<Vec<Item>>, Vec<Vec<Item>>),
) -> anyhow::Result<Report> {
    let limits = d.limits;
    // Interrupted jobs' build directories first: they are the disk a run would otherwise need.
    steps.reclaim_interrupted();
    // Before the queue is read, so a request the backfill queues is worked in this drain.
    for line in steps.review_passes() {
        d.ui.line(&line);
    }
    // What an earlier run left in the in-flight table is stated row by row: the interrupted job is retried by
    // the queue below, and every other row is left alone with the reason.
    for line in steps.in_flight() {
        d.note(line);
    }
    // Verified jobs whose pull request an earlier run left unmerged are landed before any new work.
    d.sweep_unmerged(Sweep::Start);
    let view = steps.queue()?;
    let previous = steps.previous_rating();
    let mut view = view;
    let (approved, left) = d.approve_all(std::mem::take(&mut view.approvable));
    // Jobs already approved come first, then the ones approved now, then queued requests. This is only their
    // age order (the tiebreak of the plan); it does not put them ahead of anything.
    let (read, unread): (Vec<Item>, Vec<Item>) = view.items.drain(..).partition(|i| i.read);
    // A job approved now enters the plan like one approved earlier. Root cause of the starvation of urgent
    // requests: it had no plan entry, so it kept its place ahead of every planned item and used the job slots.
    let any_approved = !approved.is_empty();
    for item in &approved {
        let entry = steps.plan_entry(&item.job);
        match &entry {
            Some(entry) => view.plan.push(entry.clone()),
            None => d.note(format!(
                "approved job {} has no plan entry, so it cannot be ordered with the rest",
                item.job
            )),
        }
        // Every later plan of this run puts the approved job back, as a fresh queue may not list it.
        d.st().carry.approved.push((item.clone(), entry));
    }
    view.items = read.into_iter().chain(approved).chain(unread).collect();
    if any_approved {
        // The plan's entries are oldest first, as the items are.
        let place = |id: &str| {
            view.items
                .iter()
                .position(|i| i.job == id)
                .unwrap_or(usize::MAX)
        };
        view.plan.sort_by_key(|e| place(&e.id));
    }
    view.waiting.extend(left);
    // Planning comes first: the open requests are planned together, and the items are worked in plan order,
    // not oldest first. Items with no plan entry keep their place ahead of the planned ones; items whose plan
    // is incomplete, or that wait on each other in a loop, are not worked.
    let reserve = d.caps.read + d.caps.run;
    let plan = d.prepare(&mut view, reserve);
    // Lines that used up their attempts and requests set aside as needing rewording are closed as deemed
    // impossible before anything is printed about them, so the report shows what was recorded.
    d.close_terminal();
    // Items on a paused line get their one "passed over" line now, so nothing else prints their reason.
    d.pass_over_paused();
    // The requests set aside as needing rewording are named in the report, with the reason, as the ones set
    // aside during this run are.
    let set_aside_held = d.st().set_aside_held.clone();
    for (id, reason) in &set_aside_held {
        d.note_once(format!("item {id} is set aside: {}", one_line(reason)));
    }
    let first_paused: BTreeSet<String> = d.st().pause_held.keys().cloned().collect();
    for refusal in plan
        .refused
        .iter()
        .filter(|r| !first_paused.contains(&r.id))
    {
        d.note(format!(
            "item {} is not worked: {}",
            refusal.id, refusal.reason
        ));
    }
    if !plan.cyclic.is_empty() {
        d.note(format!(
            "items {} wait on each other, so none of them is worked",
            plan.cyclic.join(", ")
        ));
    }
    // The plan is built again before each wave (at most `wave_size` items of the first group: one item under
    // `drain`, up to `max_concurrency` under `drain_concurrent`) from the queue as it then stands, by the
    // same `prepare` as `athena plan`. So an item added while a wave runs is ordered before the rest of the
    // group that was running. A reading made ahead is only a cache for its job; it never decides the order.
    // `tried` is what this run has already handed to a worker, so the loop ends.
    let first_plan = plan.clone();
    // Measured from the plan the run started with, before any item is worked, for both paths.
    let plan_group_sizes: Vec<usize> = first_plan.groups.iter().map(Vec::len).collect();
    let unplanned = view
        .items
        .iter()
        .filter(|i| !view.plan.iter().any(|e| e.id == i.job))
        .count();
    let mut plan = plan;
    let mut wave: Vec<String> = Vec::new();
    loop {
        {
            let mut st = d.st();
            for entry in &view.plan {
                st.touches.insert(entry.id.clone(), entry.touches.clone());
            }
        }
        let mut batches = {
            let st = d.st();
            batches_for(&view.items, &view.plan, &plan, &st.tried)
        };
        if batches.is_empty() || d.stopped() {
            break;
        }
        // A wave has run and another is about to start: a pull request that turned green while the last wave
        // ran is merged now, not at the end of the run. Not on the first pass (no wave has run) and not after
        // the last wave (the end sweep follows it).
        if !wave.is_empty() {
            d.sweep_unmerged(Sweep::Between);
            if d.stopped() {
                break;
            }
        }
        let mut now = batches.remove(0);
        // At most `wave_size` items of the group run now. The rest of the group is not dispatched (a later
        // wave takes it, after the queue is read and the plan built again, so an item added meanwhile can
        // come first); it is passed on as `later` so the read-ahead can read it while the wave runs.
        let rest = now.split_off(now.len().min(wave_size.max(1)));
        if !rest.is_empty() {
            batches.insert(0, rest);
        }
        wave = now.iter().map(|i| i.job.clone()).collect();
        d.st().tried.extend(wave.iter().cloned());
        d.note_dispatch(&wave, &plan, &view.plan);
        let from = d.st().jobs.len();
        d.st().wave_from = from;
        run(d, vec![now], batches);
        if d.stopped() {
            break;
        }
        match steps.queue() {
            Ok(mut next) => {
                next.waiting = std::mem::take(&mut view.waiting);
                view = next;
                plan = d.prepare(&mut view, reserve);
                d.close_terminal();
                d.pass_over_paused();
            }
            Err(error) => {
                d.note(format!(
                    "the queue could not be read again, so the plan is not rebuilt: {error}"
                ));
                break;
            }
        }
    }
    // A pull request that turned green while this run worked is merged before the run ends.
    d.sweep_unmerged(Sweep::End);
    d.sweep(&view, &plan, &wave);
    d.last_look_before_restart();
    let plan = first_plan;
    let mut st = d.st();
    // A reading made ahead that no job used (the run ended first) was paid for; say so.
    for (item, made) in std::mem::take(&mut st.ahead) {
        let job = made.read.job.as_deref().unwrap_or("?");
        st.notes.push(format!(
            "the reading of {item} (job {job}) was made ahead but not used: the run ended first"
        ));
    }
    if st.rebases.total > 0 {
        let line = format!(
            "rebases: {} of {} needed a re-check ({RECHECK_RULE})",
            st.rebases.rechecked, st.rebases.total
        );
        st.notes.push(line);
    }
    let mut stop = st.stop.unwrap_or(Stop::QueueEmpty);
    // The landed config being unreadable is a fact of its own, and the stop keeps only the first reason, so
    // it is read here from the state and not from the stop. Whatever else ended the run, the user's first
    // action is to reinstall: a stored `Rebuilt` was built before that landing, so it would restart onto the
    // old schema. A failed rebuild keeps its own stop, because its build output is what the user needs.
    if let Some(why) = st.unreadable_config.clone()
        && stop != Stop::RebuildFailed
    {
        stop = Stop::NeedsReinstall;
        st.notes.push(reinstall_note(&why));
    }
    // A rebuilt Athena carries on with what is left, unless there is nothing left or a stop was asked for.
    let mut restart = None;
    if stop == Stop::Rebuilt {
        let jobs_left = limits.max_jobs.saturating_sub(st.started);
        let budget_left = limits.budget_usd - st.budget.spent();
        if steps.stop_requested() {
            stop = Stop::Requested;
        } else if jobs_left == 0 {
            stop = Stop::JobLimit;
        } else if budget_left <= 0.0 {
            stop = Stop::BudgetSpent;
        } else {
            restart = Some(Restart {
                budget_usd: budget_left,
                target_rating: limits.target_rating,
                max_jobs: jobs_left,
            });
        }
    }
    let landed = st.landed.len() as u32;
    // With nothing landed the only rating there is, if any, is the stale one, and it says so.
    let rating = st.rating.or_else(|| {
        previous.map(|value| RatingLine {
            value,
            after_landing: false,
            met_target: false,
        })
    });
    Ok(Report {
        stop,
        spent_usd: st.budget.spent(),
        budget_usd: limits.budget_usd,
        target_rating: limits.target_rating,
        landed,
        page_unchanged: landed == 0,
        outcome_changed: st.outcome_landings > 0,
        rating,
        held_back: st.held_back.clone(),
        queued: view
            .items
            .into_iter()
            .filter(|i| !st.landed.contains(&i.job))
            .collect(),
        waiting: view.waiting,
        plan_groups: plan.groups,
        plan_group_sizes,
        unplanned,
        refused: plan
            .refused
            .into_iter()
            .filter(|r| !first_paused.contains(&r.id))
            .collect(),
        notes: st.notes.clone(),
        jobs: st.jobs.clone(),
        rebuild_output: st.rebuild_output.clone(),
        restart,
        rebases: st.rebases.clone(),
        improvement_turns: st.improvement_turns.clone(),
    })
}

/// What to tell the user when a landing made the configuration unreadable for the running build: the job is
/// landed, no failure is counted, and the user reinstalls Athena. `why` is the read error. Shared by the drain
/// and by `athena land`.
pub fn reinstall_note(why: &str) -> String {
    format!(
        "the landed athena.toml could not be read by this build ({why}); the job is landed and no failure is counted. Reinstall Athena (./setup.sh in the checkout) and run `athena drain` again"
    )
}

/// Carries a drain across a rebuild: when `report` ended in [`Stop::Rebuilt`], `restart` is called with what is
/// left of the budget and job limit and its result is the run's result. The real `restart` replaces this
/// process with the newly installed binary (`athena drain` with [`reexec_args`]) and returns only if that
/// failed. Any other report is returned as it is.
pub fn follow_restart(
    report: Report,
    ui: &dyn Ui,
    restart: &dyn Fn(Limits) -> anyhow::Result<Report>,
) -> anyhow::Result<Report> {
    let Some(left) = report.restart else {
        return Ok(report);
    };
    ui.line(&format!(
        "drain      continuing with the new build: ${:.2} and {} job(s) left",
        left.budget_usd, left.max_jobs
    ));
    restart(left.limits())
}

/// The tallies of the passes of one run that ended in a rebuild, handed on to the pass that continues it
/// through [`carry_file`]. The jobs started are the job lines: one per job the loop started.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Carried {
    pub spent_usd: f64,
    pub landed: u32,
    pub outcome_changed: bool,
    pub jobs: Vec<JobLine>,
    pub notes: Vec<String>,
    pub rebases: RebaseTally,
    pub improvement_turns: Vec<ImprovementTaken>,
    pub rating: Option<RatingLine>,
    pub held_back: Option<String>,
}

impl Carried {
    /// What `report` (already covering the run so far) hands on.
    pub fn from_report(report: &Report) -> Carried {
        Carried {
            spent_usd: report.spent_usd,
            landed: report.landed,
            outcome_changed: report.outcome_changed,
            jobs: report.jobs.clone(),
            notes: report.notes.clone(),
            rebases: report.rebases.clone(),
            improvement_turns: report.improvement_turns.clone(),
            rating: report.rating,
            held_back: report.held_back.clone(),
        }
    }

    /// The jobs the earlier passes started.
    pub fn started(&self) -> u32 {
        self.jobs.len() as u32
    }

    /// `report`, a pass that continued the run, with the earlier passes' tallies added, so it covers the whole
    /// run. The budget is the whole run's (what this pass was given plus what the earlier passes spent). The
    /// stop, the restart and everything that describes the queue and the plan as they now stand are the
    /// pass's own.
    pub fn apply(self, mut report: Report) -> Report {
        let own_rating_counts = report.rating.is_some_and(|r| r.after_landing);
        if !own_rating_counts && self.rating.is_some_and(|r| r.after_landing) {
            report.rating = self.rating;
        }
        if report.held_back.is_none() {
            report.held_back = self.held_back;
        }
        report.landed += self.landed;
        report.page_unchanged = report.landed == 0;
        report.outcome_changed |= self.outcome_changed;
        report.budget_usd += self.spent_usd;
        report.spent_usd += self.spent_usd;
        report.rebases.total += self.rebases.total;
        report.rebases.rechecked += self.rebases.rechecked;
        report.jobs.splice(0..0, self.jobs);
        report.notes.splice(0..0, self.notes);
        report
            .improvement_turns
            .splice(0..0, self.improvement_turns);
        report
    }
}

/// Writes `carried` as the carry file. The new file is complete when it appears.
pub fn store_carry(state_root: &Path, carried: &Carried) -> std::io::Result<()> {
    std::fs::create_dir_all(state_root)?;
    let file = carry_file(state_root);
    let temp = state_root.join(format!("drain.carry.{}.tmp", std::process::id()));
    std::fs::write(&temp, serde_json::to_vec_pretty(carried)?)?;
    std::fs::rename(&temp, file)
}

/// Reads and removes the carry file. A missing file, or one that cannot be read as a carry, is no carry.
pub fn take_carry(state_root: &Path) -> Option<Carried> {
    let file = carry_file(state_root);
    let text = std::fs::read_to_string(&file).ok();
    let _ = std::fs::remove_file(&file);
    serde_json::from_str(&text?).ok()
}

/// Runs one pass of a drain (`pass`) as part of a whole run, and follows a rebuild. A drain that carries on
/// after its own re-exec finds the earlier passes' tallies in [`carry_file`]: they are taken here and added to
/// the pass's report ([`Carried::apply`]), so the closing summary covers the whole run. A report that ends in
/// [`Stop::Rebuilt`] first writes the run's tallies so far to the carry file, then [`follow_restart`] hands
/// the remaining budget and job limit (unchanged by the carry) to `restart`, which replaces this process. If it
/// returns, the exec failed and the file is removed. [`guarded`] removes a carry that no continuing drain owns.
pub fn run_pass(
    state_root: &Path,
    ui: &dyn Ui,
    pass: impl FnOnce() -> anyhow::Result<Report>,
    restart: &dyn Fn(Limits) -> anyhow::Result<Report>,
) -> anyhow::Result<Report> {
    let carried = take_carry(state_root);
    let mut report = pass()?;
    if let Some(carried) = carried {
        report = carried.apply(report);
    }
    if report.restart.is_some() {
        store_carry(state_root, &Carried::from_report(&report)).map_err(|e| {
            anyhow::anyhow!("cannot write {}: {e}", carry_file(state_root).display())
        })?;
    }
    let out = follow_restart(report, ui, restart);
    let _ = std::fs::remove_file(carry_file(state_root));
    out
}

/// The coordinated plan of the open requests, as `athena plan` prints it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanReport {
    /// Every open request's entry, oldest first.
    pub entries: Vec<PlanEntry>,
    /// The order, the parallel groups, the flagged items and any loop of dependencies.
    pub plan: Plan,
    /// What the planning pass spent reading unread requests, in US dollars.
    pub spent_usd: f64,
    pub notes: Vec<String>,
}

/// `athena plan`: runs the same planning pass as `drain` (reading the unread requests whose plan is incomplete,
/// within `read_budget_usd`) and returns the plan without working anything.
pub fn plan(steps: &dyn Steps, read_budget_usd: f64, ui: &dyn Ui) -> anyhow::Result<PlanReport> {
    let caps = steps.caps()?;
    let mut view = steps.queue()?;
    let limits = Limits {
        budget_usd: read_budget_usd,
        target_rating: DEFAULT_TARGET_RATING,
        max_jobs: u32::MAX,
    };
    let d = Drain::new(steps, ui, caps, limits);
    // Planning runs nothing, so only the read has to fit `--budget`.
    let reserve = d.caps.read;
    let plan = d.prepare(&mut view, reserve);
    if !plan.cyclic.is_empty() {
        d.note(format!(
            "items {} wait on each other, so none of them is worked",
            plan.cyclic.join(", ")
        ));
    }
    let st = d.st();
    Ok(PlanReport {
        entries: view.plan,
        plan,
        spent_usd: st.budget.spent(),
        notes: st.notes.clone(),
    })
}

// ---------------------------------------------------------------------------------------------------------
// The real world

/// How a verified job is landed.
pub trait Lander {
    fn land(&self, athena: &Athena, job: &str, ui: &dyn Ui) -> Landing;
    /// As [`Lander::land`], with one look at the checks and no wait. The default is [`Lander::land`].
    fn land_once(&self, athena: &Athena, job: &str, ui: &dyn Ui) -> Landing {
        self.land(athena, job, ui)
    }
}

/// Lands through the pull-request path of `athena land --pr`: push the job's branch, open the pull request,
/// wait for every check run to finish and be green, merge only when `[landing] merge_via_rest` is on. The wait
/// and the merge are one call: checks that turn green during the poll are merged in that same call, in the
/// drain's locked step. Only a merged, verified pull request is a landing; one whose checks are still
/// unfinished when the poll ends is [`Landing::Waiting`].
#[derive(Debug)]
pub struct PrLander;

impl Lander for PrLander {
    fn land(&self, athena: &Athena, job: &str, ui: &dyn Ui) -> Landing {
        let report = athena.land_pr(
            job,
            &GhCli,
            crate::wiring::checks_poll(&std::thread::sleep),
            ui,
        );
        landing_from_report(report)
    }

    /// One look at the checks, no sleep: a green pull request merges, a pending one is [`Landing::Waiting`].
    fn land_once(&self, athena: &Athena, job: &str, ui: &dyn Ui) -> Landing {
        let report = athena.land_pr(
            job,
            &GhCli,
            athena_core::gh::Poll {
                attempts: 1,
                delay: Duration::ZERO,
                sleep: &std::thread::sleep,
            },
            ui,
        );
        landing_from_report(report)
    }
}

/// What the drain makes of the result of `athena land --pr` for one job. A merged pull request is a landing,
/// including one whose checks turned green during the poll: `land_pr` merges those in the same call, so the
/// drain sees them merged. An open one whose checks are still pending when the poll ends (including a merge the
/// host refused for its repository rules) is [`Landing::Waiting`], not a failure. Anything else is
/// [`Landing::NotLanded`].
fn landing_from_report(report: anyhow::Result<PrReport>) -> Landing {
    match report {
        // The paths it changed are read from the job's candidate record by `RealSteps::land`.
        Ok(report) if report.link.state == LinkState::Landed => Landing::Landed {
            changed: Vec::new(),
        },
        Ok(report)
            if report.link.state == LinkState::Open && report.checks == Some(Checks::Pending) =>
        {
            Landing::Waiting(format!(
                "pull request {} is open and its checks have not finished; it merges once they have",
                report.link.pr_number
            ))
        }
        Ok(report) => Landing::NotLanded(format!(
            "pull request {} is {:?}, checks {:?}; it is landed once it is merged",
            report.link.pr_number, report.link.state, report.checks
        )),
        Err(error) => Landing::NotLanded(format!("{error:#}")),
    }
}

/// Where a study model contradicts itself about its counters, as one sentence each. A retry edge that says a
/// counter changes (a text in `retry.changes` that names the counter) means the counter is taken by one
/// transition and freed by each event the text names; the events are its alternatives, split on " or ". The
/// counter's `changed_by` must then list at least one transition for taking and one for each such event. The
/// check reads only the model, so it needs no model call and no network. It is a floor, not a proof: the
/// pinned source is still the authority, and the study's own validation rules still apply.
pub fn model_contradictions(model: &serde_json::Value) -> Vec<String> {
    let list = |v: &serde_json::Value, key: &str| -> Vec<serde_json::Value> {
        v.get(key)
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for counter in list(model, "counters") {
        let Some(id) = counter.get("id").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let changed_by = list(&counter, "changed_by").len();
        for t in list(model, "transitions") {
            let tid = t
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("?");
            let Some(retry) = t.get("retry").filter(|r| !r.is_null()) else {
                continue;
            };
            for text in list(retry, "changes")
                .iter()
                .filter_map(serde_json::Value::as_str)
                .filter(|text| text.contains(id))
            {
                let needed = 1 + text.split(" or ").count();
                if changed_by < needed {
                    out.push(format!(
                        "counter {id} lists {changed_by} transition(s) in changed_by, but {tid}'s retry says \"{text}\", which needs {needed}: one that takes a place and one for each way it is freed"
                    ));
                }
            }
        }
    }
    out
}

/// One study directory's files: each file's path relative to the directory, with its bytes.
pub type StudyFiles = Vec<(String, Vec<u8>)>;

/// The files of each study directory under `studies/` at `commit`, with the study's name. Studies are in name
/// order.
pub fn study_files(
    git: &athena_git::Git,
    commit: &str,
) -> anyhow::Result<Vec<(String, StudyFiles)>> {
    let mut studies: std::collections::BTreeMap<String, StudyFiles> =
        std::collections::BTreeMap::new();
    for entry in git.ls_tree_under(commit, "studies")? {
        let Some((name, file)) = entry
            .path
            .strip_prefix("studies/")
            .and_then(|rest| rest.split_once('/'))
        else {
            continue;
        };
        if let Some(bytes) = git.show_file(commit, &entry.path)? {
            studies
                .entry(name.to_string())
                .or_default()
                .push((file.to_string(), bytes));
        }
    }
    Ok(studies.into_iter().collect())
}

/// A study's page text and pin, from its files. Every file but those in `athena_core::pin::STRUCTURAL_FILES`
/// is page text, so a text file added to a study is checked without anyone listing it. Errs, saying why, when
/// the study has no usable pin or a page file is not text.
pub fn study_text(
    name: &str,
    files: &[(String, Vec<u8>)],
) -> Result<athena_core::pin::StudyText, String> {
    let pin = files
        .iter()
        .find(|(f, _)| f == "pin.json")
        .ok_or("it has no pin.json, so there is no source to check against")?;
    let pin: serde_json::Value =
        serde_json::from_slice(&pin.1).map_err(|e| format!("pin.json is not valid JSON: {e}"))?;
    let field = |key: &str| {
        pin.get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .ok_or(format!("pin.json has no {key}"))
    };
    let sha = field("sha")?;
    if !athena_core::pin::is_full_sha(&sha) {
        return Err(format!("pin.json's sha {sha:?} is not a full commit id"));
    }
    let mut text = Vec::new();
    for (file, bytes) in files
        .iter()
        .filter(|(f, _)| athena_core::pin::is_page_text(f))
    {
        let body = String::from_utf8(bytes.clone())
            .map_err(|_| format!("{file} is not text, so it cannot be checked"))?;
        text.push(athena_core::pin::TextFile {
            name: file.clone(),
            text: body,
        });
    }
    Ok(athena_core::pin::StudyText {
        name: name.to_string(),
        repository_url: field("repository_url")?,
        sha,
        files: text,
    })
}

/// Whether the checkout at `dir` can build Athena: it has the `setup.sh` that does it.
fn has_setup_script(dir: &std::path::Path) -> bool {
    dir.join("setup.sh").is_file()
}

/// The stale-build line when the build at `binary` (the one `--version` names) is behind the checkout's head
/// for [`BUILD_PATHS`], else None. It is the start check's rule ([`athena_core::status::stale_build_line`])
/// applied to the installed binary instead of the running one. None also when the binary cannot run, names no
/// commit, or the head cannot be read: nothing is known to be behind, so nothing is rebuilt for it.
pub fn installed_build_stale(athena: &Athena, binary: &std::path::Path) -> Option<String> {
    let out = std::process::Command::new(binary)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let commit = commit_in_version(&String::from_utf8_lossy(&out.stdout))?;
    athena_core::status::stale_build_line(&athena.git, &commit, &athena.head().ok()?)
}

/// Builds and installs Athena from the checkout at `dir` by running its `setup.sh`, which is the one command
/// that does it (`./setup.sh`). A checkout with no `setup.sh` is not Athena's own source: nothing is built.
/// A failure is the exit status followed by what the script printed.
pub fn run_setup(dir: &std::path::Path) -> Result<Rebuild, String> {
    let script = dir.join("setup.sh");
    if !has_setup_script(dir) {
        return Ok(Rebuild::NotApplicable);
    }
    let out = std::process::Command::new("sh")
        .arg(&script)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("could not run {}: {e}", script.display()))?;
    if out.status.success() {
        return Ok(Rebuild::Installed);
    }
    Err(format!(
        "{} failed ({})\n{}{}",
        script.display(),
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

// ---------------------------------------------------------------------------------------------------------
// The drain's life cycle: one pid file, and the commands that read it.
//
// Root cause of the hand-written `pkill`, `pgrep` and wait loops that matched themselves: Athena kept no record
// of its own drain, so a person found it by matching text in the process list, and the command doing the
// matching contains that text. A drain now writes `drain.pid` in the state directory when it starts and removes
// it when it ends. Every command here finds the drain only through that file. Nothing reads or matches command
// text, and nothing sends a signal: a stop is the stop file, which the drain reads at a job boundary.
// ---------------------------------------------------------------------------------------------------------

/// The file that names the running drain, inside the repository's state directory, next to [`stop_file`].
pub fn pid_file(state_root: &Path) -> PathBuf {
    state_root.join("drain.pid")
}

/// Where a drain started as a detached worker (`athena drain`, `athena drain-restart`) writes what it prints.
pub fn log_file(state_root: &Path) -> PathBuf {
    state_root.join("drain.log")
}

/// The variable that marks a detached drain worker. `main` reads it only for the `drain` subcommand, and only
/// when it equals `1`, so a stray copy in a child's environment changes no other command. It is separate from
/// the job worker's marker, which carries who accepted the job.
pub const WORKER_ENV: &str = "ATHENA_DRAIN_WORKER";

/// How many bytes `drain.log` holds now (0 when there is no log). A drain started now owns what is written
/// after this offset, so an older run's lines for a reused pid are not read as its own.
pub fn log_len(log: &Path) -> u64 {
    std::fs::metadata(log).map_or(0, |meta| meta.len())
}

/// What `log` holds past byte `offset`, or empty when it cannot be read.
pub fn log_since(log: &Path, offset: u64) -> String {
    let Ok(bytes) = std::fs::read(log) else {
        return String::new();
    };
    let from = usize::try_from(offset).map_or(bytes.len(), |o| o.min(bytes.len()));
    String::from_utf8_lossy(&bytes[from..]).into_owned()
}

/// The exit code in the end line ([`athena_core::state::WORKER_END`]) that the worker with `pid` wrote, from
/// log text: the last end line after the last start line of that pid. `None` when that worker has no start
/// line or has not written an end line (it is still running, or was killed).
pub fn worker_end_code(text: &str, pid: u32) -> Option<u8> {
    let start = format!("{}{pid},", athena_core::state::WORKER_START);
    let lines: Vec<&str> = text.lines().collect();
    let begin = lines.iter().rposition(|line| line.starts_with(&start))?;
    lines[begin..]
        .iter()
        .rev()
        .find_map(|line| line.strip_prefix(athena_core::state::WORKER_END))
        .and_then(|code| code.trim().parse().ok())
}

/// What `drain.pid` holds: who the drain is, and when and as which build it started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PidRecord {
    /// The drain's process id.
    pub pid: u32,
    /// The process start marker taken when the file was written (see [`Procs::start_marker`]). A pid that
    /// another process has since been given has a different marker, so it is not mistaken for the drain.
    pub started: String,
    /// The build that runs the drain, as `athena --version` shows it.
    pub build: String,
    /// When the drain started (UTC).
    pub at: String,
}

/// The one way code asks whether a process is alive: by its pid, never by its name or command line.
pub trait Procs {
    /// A string that is the same for as long as process `pid` lives (and across an exec), and different for any
    /// later process that is given the same pid. `None` when there is no such process, or it has already
    /// exited and is only waiting to be reaped.
    fn start_marker(&self, pid: u32) -> Option<String>;
}

/// The real processes of this machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct RealProcs;

impl Procs for RealProcs {
    fn start_marker(&self, pid: u32) -> Option<String> {
        if cfg!(target_os = "linux") {
            linux_marker(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
        } else {
            let out = std::process::Command::new("ps")
                .args(["-o", "lstart=,stat=", "-p", &pid.to_string()])
                .stdin(std::process::Stdio::null())
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            ps_marker(&String::from_utf8_lossy(&out.stdout))
        }
    }
}

/// The start marker in the text of a Linux `/proc/<pid>/stat`: field 22, the start time in clock ticks since
/// boot. The command name (field 2) is in parentheses and may hold spaces and parentheses, so the fields are
/// counted after the last `)`. A zombie or dead process has no marker.
fn linux_marker(stat: &str) -> Option<String> {
    let rest = &stat[stat.rfind(')')? + 1..];
    let mut fields = rest.split_whitespace();
    let state = fields.next()?;
    if state.starts_with('Z') || state.starts_with('X') {
        return None;
    }
    // Field 3 is the state; field 22 is the 19th after it.
    fields.nth(18).map(str::to_string)
}

/// The start marker in the output of `ps -o lstart=,stat= -p <pid>` (macOS and other systems without
/// `/proc`): the start time and the state, such as `Thu Nov  5 20:59:32 2026 S`. A zombie has no marker.
fn ps_marker(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (state, start) = words.split_last()?;
    if start.is_empty() || state.starts_with('Z') {
        return None;
    }
    Some(start.join(" "))
}

/// Why no drain counts as running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotRunning {
    /// There is no pid file.
    Missing,
    /// The pid file could not be read or is not a pid record.
    Unreadable(String),
    /// The pid file names a process that no longer exists.
    Dead(u32),
    /// The pid file names a pid that another process now holds.
    Recycled(u32),
}

impl NotRunning {
    /// The reason in words.
    pub fn reason(&self) -> String {
        match self {
            NotRunning::Missing => {
                "there is no pid file, so no drain started by this build is running".into()
            }
            NotRunning::Unreadable(why) => {
                format!("the pid file cannot be used ({why}), so it names no drain")
            }
            NotRunning::Dead(pid) => format!(
                "the pid file names process {pid}, which has exited (the drain ended without removing it)"
            ),
            NotRunning::Recycled(pid) => format!(
                "the pid file names process {pid}, but that pid now belongs to a different process that started later; it is not the drain"
            ),
        }
    }
}

/// Whether a drain is running, from the pid file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrainState {
    Running(PidRecord),
    NotRunning(NotRunning),
}

impl DrainState {
    /// The exit code `athena drain-status` gives: 0 when a drain is running, 2 when none is.
    pub fn exit_code(&self) -> u8 {
        match self {
            DrainState::Running(_) => 0,
            DrainState::NotRunning(_) => 2,
        }
    }
}

/// Reads the pid file and checks the process it names by pid and start marker. A missing, unreadable, dead or
/// recycled entry is reported as not running, and no process is touched.
pub fn drain_state(state_root: &Path, procs: &dyn Procs) -> DrainState {
    let text = match std::fs::read_to_string(pid_file(state_root)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return DrainState::NotRunning(NotRunning::Missing);
        }
        Err(e) => return DrainState::NotRunning(NotRunning::Unreadable(e.to_string())),
    };
    let record: PidRecord = match serde_json::from_str(&text) {
        Ok(record) => record,
        Err(e) => return DrainState::NotRunning(NotRunning::Unreadable(e.to_string())),
    };
    match procs.start_marker(record.pid) {
        None => DrainState::NotRunning(NotRunning::Dead(record.pid)),
        Some(marker) if marker != record.started => {
            DrainState::NotRunning(NotRunning::Recycled(record.pid))
        }
        Some(_) => DrainState::Running(record),
    }
}

/// The notice for a drain that is gone while jobs were left interrupted: `None` while a drain runs or when no job
/// is interrupted. A job counts as interrupted when it is dispatched with no closing record and no process (and
/// no job lock holder) works on it, the same test the drain uses to retry it.
pub fn dead_drain_notice(athena: &Athena, procs: &dyn Procs) -> anyhow::Result<Option<String>> {
    let state = drain_state(athena.state.root(), procs);
    if matches!(state, DrainState::Running(_)) {
        return Ok(None);
    }
    athena.state.registry().reap();
    let records = Records::load(&athena.git, &athena.head()?)?;
    let jobs: Vec<(String, String)> = steward::interrupted_work(&records, &|j| athena.worked_on(j))
        .into_iter()
        .map(|w| (w.job.as_str().to_string(), w.title))
        .collect();
    Ok(crate::display::dead_drain_notice(&state, &jobs))
}

/// Writes `record` as the pid file, replacing any file there. The new file is complete when it appears.
pub fn write_record(state_root: &Path, record: &PidRecord) -> std::io::Result<()> {
    std::fs::create_dir_all(state_root)?;
    let temp = temp_pid_file(state_root);
    std::fs::write(&temp, serde_json::to_vec_pretty(record)?)?;
    std::fs::rename(&temp, pid_file(state_root))
}

fn temp_pid_file(state_root: &Path) -> PathBuf {
    state_root.join(format!("drain.pid.{}.tmp", std::process::id()))
}

/// Creates the pid file only if there is none. The file is complete when it appears, and of two starts at the
/// same moment only one succeeds (`AlreadyExists` for the other).
fn publish_record(state_root: &Path, record: &PidRecord) -> std::io::Result<()> {
    std::fs::create_dir_all(state_root)?;
    let temp = temp_pid_file(state_root);
    std::fs::write(&temp, serde_json::to_vec_pretty(record)?)?;
    let linked = std::fs::hard_link(&temp, pid_file(state_root));
    let _ = std::fs::remove_file(&temp);
    linked
}

/// The pid file while this drain runs. Dropping it removes the file, if the file still names this process.
#[derive(Debug)]
pub struct PidGuard {
    state_root: PathBuf,
    pid: u32,
}

impl PidGuard {
    /// Takes the pid file for process `pid`. A live drain already named there refuses the start. A file that is
    /// missing, unreadable, dead or recycled is replaced. A file that names `pid` itself is the drain that
    /// replaced its own image after a rebuild (`exec` keeps the pid): it is replaced too, and the second value
    /// is `true`.
    pub fn acquire(
        state_root: &Path,
        procs: &dyn Procs,
        pid: u32,
        build: &str,
    ) -> Result<(PidGuard, bool), String> {
        let started = procs
            .start_marker(pid)
            .ok_or_else(|| format!("cannot read the start time of process {pid}"))?;
        let record = PidRecord {
            pid,
            started,
            build: build.to_string(),
            at: jiff::Timestamp::now().to_string(),
        };
        let guard = || PidGuard {
            state_root: state_root.to_path_buf(),
            pid,
        };
        for _ in 0..3 {
            match publish_record(state_root, &record) {
                Ok(()) => return Ok((guard(), false)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => {
                    return Err(format!(
                        "cannot write {}: {e}",
                        pid_file(state_root).display()
                    ));
                }
            }
            let before = std::fs::read_to_string(pid_file(state_root)).ok();
            match drain_state(state_root, procs) {
                DrainState::Running(old) if old.pid == pid => {
                    return write_record(state_root, &record)
                        .map(|()| (guard(), true))
                        .map_err(|e| {
                            format!("cannot write {}: {e}", pid_file(state_root).display())
                        });
                }
                DrainState::Running(old) => return Err(already_running(&old, state_root)),
                DrainState::NotRunning(_) => {
                    // Remove it only if it is still the file judged stale.
                    if std::fs::read_to_string(pid_file(state_root)).ok() == before {
                        let _ = std::fs::remove_file(pid_file(state_root));
                    }
                }
            }
        }
        Err(format!(
            "could not take {}: it keeps changing; run `athena drain-status`",
            pid_file(state_root).display()
        ))
    }
}

impl Drop for PidGuard {
    fn drop(&mut self) {
        let file = pid_file(&self.state_root);
        let ours = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<PidRecord>(&text).ok())
            .is_some_and(|record| record.pid == self.pid);
        if ours {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// The refusal for a build older than the landed code; `line` is the stale-build line.
fn stale_refusal(line: &str) -> String {
    format!("refusing to start the drain, so nothing was dispatched: {line}")
}

/// The refusal for a second drain; `old` is the live one the pid file names.
fn already_running(old: &PidRecord, state_root: &Path) -> String {
    format!(
        "a drain is already running (pid {}, {}, started {}); it is named in {}. Run \
         `athena drain-status` to see it, or `athena drain-stop --wait` to stop it first",
        old.pid,
        old.build,
        old.at,
        pid_file(state_root).display()
    )
}

/// The two refusals a drain makes before it runs, made by the process that is about to start a drain worker:
/// a build older than the landed code, and a live drain. Nothing is written. The start is still decided by
/// [`guarded`] in the worker, which takes the pid file; this only lets the starting command refuse at once
/// and exit 1 instead of reporting a worker that would be refused. It is called only by a process that is not
/// itself a drain, so a pid file that names a live process always names a second drain (the carry-on of a
/// drain after its own rebuild is [`PidGuard::acquire`]'s case and never reaches here).
pub fn refuse_start(
    state_root: &Path,
    procs: &dyn Procs,
    stale: &dyn Fn() -> Option<String>,
) -> anyhow::Result<()> {
    if let Some(line) = stale() {
        anyhow::bail!(stale_refusal(&line));
    }
    if let DrainState::Running(old) = drain_state(state_root, procs) {
        anyhow::bail!(already_running(&old, state_root));
    }
    Ok(())
}

/// Runs a drain (`run`) as the one drain of this state directory. It refuses, and runs nothing, when `stale`
/// says the running build is older than the landed code (a drain on an old build lacks fixes that have
/// landed). It then takes the pid file (a second live drain is refused) and, unless this is a drain carrying on
/// after its own rebuild, removes a stop file left by an earlier run and any carry file ([`carry_file`]): a
/// carry belongs only to the drain that replaced its own image, so a fresh drain starts its tallies at zero.
/// The pid file is removed when `run` ends, however it ends.
pub fn guarded<T>(
    state_root: &Path,
    procs: &dyn Procs,
    build: &str,
    stale: &dyn Fn() -> Option<String>,
    run: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    if let Some(line) = stale() {
        anyhow::bail!(stale_refusal(&line));
    }
    let (guard, carried_over) = PidGuard::acquire(state_root, procs, std::process::id(), build)
        .map_err(anyhow::Error::msg)?;
    if !carried_over {
        // A stop asked for before this run started belongs to an earlier run. After an exec into the rebuilt
        // binary the stop belongs to this run, so it stays.
        let _ = std::fs::remove_file(stop_file(state_root));
        // Likewise the tallies of an earlier run: only the drain that exec'd into this one owns a carry.
        let _ = std::fs::remove_file(carry_file(state_root));
    }
    let result = run();
    drop(guard);
    result
}

/// How long the stop and restart commands wait, and how often they look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopWait {
    /// How long to wait for the old drain to exit; `None` waits as long as it takes (a job can run for hours).
    pub limit: Option<Duration>,
    /// How often the pid file is looked at.
    pub poll: Duration,
    /// How often a progress line is printed while waiting.
    pub notice: Duration,
    /// How long a new drain has to show itself in the pid file.
    pub start: Duration,
}

impl StopWait {
    pub fn new(limit: Option<Duration>) -> StopWait {
        StopWait {
            limit,
            poll: Duration::from_millis(500),
            notice: Duration::from_secs(30),
            start: Duration::from_secs(60),
        }
    }
}

/// What `athena drain-stop` found and did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopOutcome {
    /// The stop is asked for and a drain is running; no wait was asked for.
    Asked(PidRecord),
    /// The stop is asked for and the drain has exited.
    Exited(PidRecord),
    /// The stop is asked for and the drain was still running when the wait ended.
    TimedOut(PidRecord, Duration),
    /// No drain is running (the stop file is left; the next drain removes it).
    NotRunning(NotRunning),
}

/// Asks the drain to stop at the next job boundary by creating the stop file (always, so a drain started by
/// an older build that wrote no pid file still stops), and, when `wait` is given, waits until the drain named
/// in the pid file has exited. No signal is sent to any process.
pub fn stop_and_wait(
    state_root: &Path,
    procs: &dyn Procs,
    wait: Option<&StopWait>,
    ui: &dyn Ui,
) -> std::io::Result<StopOutcome> {
    std::fs::create_dir_all(state_root)?;
    std::fs::write(stop_file(state_root), "stop at the next job boundary\n")?;
    let old = match drain_state(state_root, procs) {
        DrainState::NotRunning(why) => return Ok(StopOutcome::NotRunning(why)),
        DrainState::Running(old) => old,
    };
    let Some(wait) = wait else {
        return Ok(StopOutcome::Asked(old));
    };
    let began = std::time::Instant::now();
    let mut told = began;
    loop {
        std::thread::sleep(wait.poll);
        match drain_state(state_root, procs) {
            DrainState::Running(now) if now.pid == old.pid && now.started == old.started => {}
            _ => return Ok(StopOutcome::Exited(old)),
        }
        let waited = began.elapsed();
        if wait.limit.is_some_and(|limit| waited >= limit) {
            return Ok(StopOutcome::TimedOut(old, waited));
        }
        if told.elapsed() >= wait.notice {
            told = std::time::Instant::now();
            ui.line(&format!(
                "still waiting: drain pid {} is finishing its job ({}s so far)",
                old.pid,
                waited.as_secs()
            ));
        }
    }
}

/// What `athena drain-restart` needs from the world, so the order of its steps can be tested.
pub trait Lifecycle {
    /// The state directory.
    fn state_root(&self) -> &Path;
    /// How processes are looked up.
    fn procs(&self) -> &dyn Procs;
    /// Builds and installs Athena from the checkout (`./setup.sh`).
    fn rebuild(&self) -> Result<Rebuild, String>;
    /// The stale-build line when the INSTALLED binary is older than the checkout, else `None`.
    fn installed_stale(&self) -> Option<String>;
    /// Starts the installed binary as a drain in the background.
    fn spawn(&self) -> Result<Spawned, String>;
}

/// A drain process that was started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spawned {
    pub pid: u32,
    /// The file its output goes to.
    pub log: PathBuf,
}

/// The new drain `athena drain-restart` started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartReport {
    /// The drain that was stopped, if one was running.
    pub old: Option<PidRecord>,
    /// The new drain, as its pid file records it: its pid and the build it runs.
    pub new: PidRecord,
    pub log: PathBuf,
}

/// What `athena drain-restart` ended with, short of an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestartOutcome {
    Started(RestartReport),
    /// The old drain was still on its job when the wait ended. The stop stays asked for and no new drain was
    /// started.
    StillStopping(PidRecord, Duration),
}

/// Restarts the drain on a fresh build, in this order: rebuild (a failure ends it, with the running drain left
/// alone); ask the running drain to stop and wait for it to exit; check that the INSTALLED binary is not behind
/// the checkout (a landing by the old drain while this waited can leave it so) and rebuild again, now that
/// nothing lands; start the new drain; wait until its pid file shows it. A drain that cannot be seen (no pid
/// file) is not stopped: this says so and goes on.
pub fn restart(
    life: &dyn Lifecycle,
    waiting: &StopWait,
    ui: &dyn Ui,
) -> anyhow::Result<RestartOutcome> {
    use anyhow::anyhow;
    let root = life.state_root();
    let procs = life.procs();
    let first = life.rebuild().map_err(|e| {
        anyhow!("the rebuild failed, so the running drain (if any) was left alone and nothing was started:\n{e}")
    })?;
    ui.line("rebuilt and installed");
    let old = match drain_state(root, procs) {
        DrainState::Running(old) => {
            ui.line(&format!(
                "stop asked for; waiting for drain pid {} to finish its job and exit",
                old.pid
            ));
            if let StopOutcome::TimedOut(_, waited) = stop_and_wait(root, procs, Some(waiting), ui)?
            {
                return Ok(RestartOutcome::StillStopping(old, waited));
            }
            Some(old)
        }
        DrainState::NotRunning(why) => {
            ui.line(&format!("no drain to stop: {}", why.reason()));
            if why == NotRunning::Missing {
                ui.line("a drain started by a build before the pid file existed cannot be seen from here; if one is running, run `athena drain-stop` and let it finish before the next restart");
            }
            None
        }
    };
    if first == Rebuild::Installed
        && let Some(line) = life.installed_stale()
    {
        ui.line(&format!(
            "the installed build is behind the checkout ({line}); building again now that nothing lands"
        ));
        life.rebuild().map_err(|e| {
            anyhow!("the second rebuild failed, so no drain is running and none was started; fix the build, then run ./setup.sh and `athena drain`:\n{e}")
        })?;
        if let Some(line) = life.installed_stale() {
            anyhow::bail!(
                "the installed build is still behind the checkout after a second rebuild ({line}), so no drain is running and none was started; run ./setup.sh, then `athena drain`"
            );
        }
    }
    let spawned = life
        .spawn()
        .map_err(|e| anyhow!("could not start the drain, so no drain is running: {e}"))?;
    match wait_for_start(root, procs, spawned.pid, waiting) {
        Ok(new) => Ok(RestartOutcome::Started(RestartReport {
            old,
            new,
            log: spawned.log,
        })),
        Err(NotStarted::Exited) => anyhow::bail!(
            "the new drain (pid {}) exited before it took the pid file, so no drain is running; its output in {}:\n{}",
            spawned.pid,
            spawned.log.display(),
            tail_lines(&spawned.log, 10)
        ),
        Err(NotStarted::TooSlow(waited)) => anyhow::bail!(
            "the new drain (pid {}) is running but has not taken the pid file within {}s; see {}:\n{}",
            spawned.pid,
            waited.as_secs(),
            spawned.log.display(),
            tail_lines(&spawned.log, 10)
        ),
    }
}

/// Why a drain worker did not show itself in the pid file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotStarted {
    /// The process ended before the pid file named it.
    Exited,
    /// The process is alive but the pid file did not name it within the wait.
    TooSlow(Duration),
}

/// Waits until the pid file names process `pid` as a live drain (and returns its record), the process ends
/// first, or `waiting.start` runs out. It looks every `waiting.poll`.
pub fn wait_for_start(
    state_root: &Path,
    procs: &dyn Procs,
    pid: u32,
    waiting: &StopWait,
) -> Result<PidRecord, NotStarted> {
    let began = std::time::Instant::now();
    loop {
        if let DrainState::Running(new) = drain_state(state_root, procs)
            && new.pid == pid
        {
            return Ok(new);
        }
        if procs.start_marker(pid).is_none() {
            return Err(NotStarted::Exited);
        }
        if began.elapsed() >= waiting.start {
            return Err(NotStarted::TooSlow(waiting.start));
        }
        std::thread::sleep(waiting.poll);
    }
}

/// The last `count` lines of `text`.
pub fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

/// The last `count` lines of a text file, or a note that it cannot be read.
fn tail_lines(file: &Path, count: usize) -> String {
    match std::fs::read_to_string(file) {
        Ok(text) => last_lines(&text, count),
        Err(e) => format!("(cannot read {}: {e})", file.display()),
    }
}

/// The commit in the text `athena --version` prints (`athena 0.1.0 (commit abc123, dirty)`), or `None` when
/// it names none (`unknown`) or the text has no such part.
pub fn commit_in_version(text: &str) -> Option<String> {
    let rest = &text[text.find("(commit ")? + "(commit ".len()..];
    let commit = rest.split([',', ')']).next()?.trim();
    (!commit.is_empty() && commit != "unknown").then(|| commit.to_string())
}

/// The restart against the real repository: `./setup.sh`, the installed binary, and a detached drain.
#[derive(Debug)]
pub struct RealLifecycle<'a> {
    pub athena: &'a Athena,
    /// What the new drain is given: the same limits and `--json` as `athena drain`.
    pub limits: Limits,
    pub json: bool,
}

impl Lifecycle for RealLifecycle<'_> {
    fn state_root(&self) -> &Path {
        self.athena.state.root()
    }

    fn procs(&self) -> &dyn Procs {
        &RealProcs
    }

    fn rebuild(&self) -> Result<Rebuild, String> {
        run_setup(self.athena.git.dir())
    }

    fn installed_stale(&self) -> Option<String> {
        installed_build_stale(self.athena, &crate::wiring::installed_binary())
    }

    fn spawn(&self) -> Result<Spawned, String> {
        let log = log_file(self.state_root());
        // A worker like the one `athena drain` starts: in its own session, marked as a drain worker, so the
        // restarted drain also outlives the command that restarted it.
        let pid = crate::wiring::spawn_worker(
            &crate::wiring::installed_binary(),
            "athena",
            &reexec_args(&self.limits, self.json),
            self.athena.git.dir(),
            &log,
            (WORKER_ENV, "1"),
        )
        .map_err(|e| {
            format!(
                "could not run {}: {e:#}",
                crate::wiring::installed_binary().display()
            )
        })?;
        Ok(Spawned { pid, log })
    }
}

/// The default priority of the work a role raises (it applies when the job's own words give none): the `Priority: <level>` line in the standing instruction of
/// the role's newest recorded definition, normal when the role is not recorded or states none.
fn role_priority(records: &Records, role: &str) -> athena_core::plan::Priority {
    records
        .roles
        .iter()
        .filter(|r| r.name == role)
        .max_by_key(|r| r.version)
        .map_or(athena_core::plan::Priority::Normal, |r| {
            athena_core::plan::Priority::from_text(&r.prompt)
        })
}

/// The steps against a real repository.
pub struct RealSteps<'a> {
    pub athena: &'a Athena,
    // `Sync` so that [`drain_concurrent`] can share the steps between workers.
    pub ui: &'a (dyn Ui + Sync),
    pub page: &'a dyn Page,
    pub lander: &'a (dyn Lander + Sync),
}

impl std::fmt::Debug for RealSteps<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RealSteps")
            .field("athena", &self.athena)
            .finish_non_exhaustive()
    }
}

impl<'a> RealSteps<'a> {
    /// The live explainer page, landed through the pull-request path.
    pub fn live(athena: &'a Athena, ui: &'a (dyn Ui + Sync)) -> RealSteps<'a> {
        RealSteps {
            athena,
            ui,
            page: &LivePage,
            lander: &PrLander,
        }
    }

    fn records(&self) -> anyhow::Result<Records> {
        Records::load(&self.athena.git, &self.athena.head()?)
    }

    /// The reason the close of `id` recorded, without the "closed: " the close adds.
    fn deemed_reason(&self, id: &str) -> String {
        self.records()
            .ok()
            .and_then(|r| r.jobs.get(id)?.outcome.as_ref().map(|o| o.reason.clone()))
            .map(|r| r.trim_start_matches("closed: ").to_string())
            .unwrap_or_default()
    }

    /// Lands `job` through the lander: with `once`, one look at the checks and no wait.
    fn land_with(&self, job: &str, once: bool) -> Landing {
        // `go` does not land a verified job; this is where the drain enters the landing stage.
        if let Ok(id) = JobId::parse(job) {
            TableSink {
                table: self.table(),
                athena: self.athena,
                ui: self.ui,
            }
            .enter(&id, Stage::Landing);
        }
        if let Some(why) = self.off_branch(job) {
            self.table_result(self.table().remove(job));
            return Landing::NotLanded(why);
        }
        let landed = if once {
            self.lander.land_once(self.athena, job, self.ui)
        } else {
            self.lander.land(self.athena, job, self.ui)
        };
        let landing = match landed {
            // What the landing changed is what the job's candidate changed; a landing whose candidate cannot be
            // read is taken to have changed nothing the page is built from.
            Landing::Landed { .. } => Landing::Landed {
                changed: self
                    .records()
                    .ok()
                    .and_then(|r| {
                        r.jobs.get(job).and_then(|j| {
                            j.candidate
                                .as_ref()
                                .map(|c| c.changes.iter().map(|e| e.path.clone()).collect())
                        })
                    })
                    .unwrap_or_default(),
            },
            other => other,
        };
        // The landing is over, landed or not: a landing that failed is tried again by the drain's next
        // attempt, which sets the row again.
        self.table_result(self.table().remove(job));
        landing
    }

    /// Why the working copy cannot land `job`, or `None` when it is on the branch the job was dispatched
    /// from. Root cause of a landing that failed as a missing verification: nothing asked, before landing,
    /// whether the working copy was on the dispatch branch, so a detached HEAD reached the landing step
    /// and failed there with an unrelated message. A job whose dispatch branch is not recorded is refused
    /// only on a detached HEAD.
    fn off_branch(&self, job: &str) -> Option<String> {
        let check = || -> anyhow::Result<Option<String>> {
            // A name that is no job id has no records to check; the lander reports it.
            let Ok(id) = JobId::parse(job) else {
                return Ok(None);
            };
            let expected =
                athena_core::land::dispatched_from(&self.athena.git, &self.athena.head()?, &id)?;
            athena_core::land::refuse_detached(&self.athena.git, &expected)?;
            if let (Dispatched::Branch(name), Some(current)) =
                (&expected, self.athena.git.current_branch()?)
                && current != *name
            {
                return Ok(Some(format!(
                    "the working copy is on branch `{current}`; landing needs branch `{name}` (the job's \
                     dispatch branch) checked out; nothing landed. Check it out, then run again"
                )));
            }
            Ok(None)
        };
        match check() {
            Ok(refusal) => refusal,
            Err(error) => Some(format!("{error:#}")),
        }
    }

    fn job_cost(&self, job: &str) -> f64 {
        self.records()
            .ok()
            .and_then(|r| r.jobs.get(job).map(|j| j.spent_usd()))
            .unwrap_or(0.0)
    }

    /// The plan entry of `job` at `head`: the rung of the proposal that made it when there is one, and lookups
    /// of the paths and referenced jobs it names.
    fn entry_of(&self, records: &Records, head: &str, job: &str) -> Option<PlanEntry> {
        let record = records.jobs.get(job)?;
        // The proposal this job carries out, if it was made by approving one.
        let proposal = records.work_items.iter().find(|work| {
            work_decisions::decision_of(records, work).is_some_and(|decision| {
                matches!(
                    &decision.decision,
                    athena_data::records::WorkDecisionState::Approved { job: made }
                        if made.as_str() == job
                )
            })
        });
        let hint = proposal.map(|work| work.rung);
        let job_exists = |id: &str| records.jobs.contains_key(id);
        // A lookup that fails counts the path as present, so a git error never invents an open question.
        let path_exists = |path: &str| self.athena.git.path_exists(head, path).unwrap_or(true);
        // The requirements and addenda a request can serve; no brief at the base commit means none.
        let brief = self
            .athena
            .git
            .show_file(head, "BRIEF.md")
            .ok()
            .flatten()
            .map(|b| athena_core::reading::brief_topics(&String::from_utf8_lossy(&b)))
            .unwrap_or_default();
        let mut entry = athena_core::reading::plan_entry(
            record,
            hint,
            &athena_core::reading::Lookup {
                job_exists: &job_exists,
                path_exists: &path_exists,
                brief: &brief,
            },
        );
        // A job made from a proposal ranks like any other item: normal unless a priority record, its words or
        // the role that raised it say otherwise.
        if let Some(work) = proposal {
            entry.priority = athena_core::plan::proposal_priority(
                (!record.priorities.is_empty()).then(|| record.priority()),
                entry.priority,
                role_priority(records, &work.role),
            );
        }
        // A request the user put on hold (`athena hold`) is never dispatched; the plan holds it back.
        entry.on_hold = record.on_hold();
        Some(entry)
    }

    fn audience_cost(&self) -> f64 {
        self.records()
            .map(|r| r.audience_runs.iter().map(|i| i.cost.best_lower()).sum())
            .unwrap_or(0.0)
    }

    fn table(&self) -> InFlight {
        InFlight::at(self.athena.state.root())
    }

    /// A table write that fails is a warning line: the table is bookkeeping and never fails a job.
    fn table_result(&self, result: anyhow::Result<()>) {
        if let Err(e) = result {
            self.ui.line(&format!(
                "warning: could not write the in-flight table: {e:#}"
            ));
        }
    }
}

impl Steps for RealSteps<'_> {
    /// Asks [`Athena::line_pause`], which recomputes the line's level from the records, so a stored pause that
    /// no longer holds is not reported. Records that cannot be loaded report nothing paused: the read then
    /// refuses a paused line with the pause text, as it did before.
    fn paused(&self, jobs: &[String]) -> Vec<(String, String)> {
        let Ok(records) = self.records() else {
            return Vec::new();
        };
        jobs.iter()
            .filter_map(|job| {
                let mark = self.athena.line_pause(&records, job)?;
                Some((job.clone(), self.athena.pause_refusal(&mark)))
            })
            .collect()
    }

    /// Asks [`Athena::line_flag`], which recomputes the line's level from the records, so a stored flag that
    /// no longer holds is not reported. Records that cannot be loaded report nothing flagged, so the item then
    /// ends as a plain double failure (`ItemEnd::Failed`), which is passed over too.
    fn flagged(&self, jobs: &[String]) -> Vec<(String, String)> {
        let Ok(records) = self.records() else {
            return Vec::new();
        };
        jobs.iter()
            .filter_map(|job| {
                let mark = self.athena.line_flag(&records, job)?;
                Some((job.clone(), self.athena.flag_note(&mark)))
            })
            .collect()
    }

    /// Asks [`Athena::line_holds`], which derives the stage from the records and the pull-request links each
    /// time, and reports the lines at the landing stage: two attempts that did not land (a job whose link state
    /// is not landed and that has no landing record counts), none accepted, and a verified job whose pull
    /// request is open. Nothing is stored, so the hold lifts when a link turns landed. Records that cannot be
    /// loaded report nothing held.
    fn held(&self, jobs: &[String]) -> Vec<(String, String)> {
        let Ok(records) = self.records() else {
            return Vec::new();
        };
        self.athena
            .line_holds(&records, jobs)
            .into_iter()
            .filter(|(_, hold)| hold.stage == HoldStage::Landing)
            .map(|(job, hold)| {
                let pull_requests: Vec<String> = hold
                    .unlanded
                    .iter()
                    .map(|(job, number, state)| {
                        // The host took a job only when the link's state is landed (never listed here).
                        let state = match state {
                            LinkState::Open => "open, not seen merged",
                            LinkState::MergedUnverified => {
                                "merged, but not with the verified content"
                            }
                            LinkState::Landed => "landed",
                        };
                        format!("job {job} pull request #{number} ({state})")
                    })
                    .collect();
                (job, self.athena.hold_note(&hold, &pull_requests))
            })
            .collect()
    }

    /// Asks [`Athena::line_holds`] for the lines at the impossible stage: `GIVE_UP_ATTEMPTS` attempts that
    /// did not land and none waiting for the landing sweep. Records that cannot be loaded report none.
    fn impossible(&self, jobs: &[String]) -> Vec<(String, String)> {
        let Ok(records) = self.records() else {
            return Vec::new();
        };
        self.athena
            .line_holds(&records, jobs)
            .into_iter()
            .filter(|(_, hold)| hold.stage == HoldStage::Impossible)
            .map(|(job, hold)| (job, self.athena.hold_note(&hold, &[])))
            .collect()
    }

    /// Writes the terminal record with [`Athena::deem_impossible`] and words what it wrote.
    fn deem_impossible(&self, job: &str) -> anyhow::Result<String> {
        Ok(match self.athena.deem_impossible(job, self.ui)? {
            Deemed::Closed(ids) => format!(
                "closed {} as deemed impossible: {}",
                ids.join(", "),
                self.deemed_reason(&ids[0])
            ),
            Deemed::Recorded(id) => format!(
                "the line had no open request, so request {id} was recorded and closed as deemed impossible: {}",
                self.deemed_reason(&id)
            ),
            Deemed::AlreadyRecorded => {
                "already recorded as deemed impossible; nothing written".to_string()
            }
        })
    }

    /// Queues the owed retry with [`Athena::queue_owed_retry`].
    fn owe_retry(&self, job: &str) -> anyhow::Result<Option<String>> {
        self.athena.queue_owed_retry(job)
    }

    /// Asks [`steward::set_aside_work`], which derives the state from the stored reader invocations each time.
    /// Records that cannot be loaded set nothing aside.
    fn set_aside(&self, jobs: &[String]) -> Vec<(String, String)> {
        let Ok(records) = self.records() else {
            return Vec::new();
        };
        steward::set_aside_work(&records)
            .into_iter()
            .filter(|(job, _)| jobs.iter().any(|j| j == job.as_str()))
            .map(|(job, reason)| (job.as_str().to_string(), reason))
            .collect()
    }

    /// Asks [`athena_core::code_health::retired_reason`] of each job's stored records. Records that cannot be
    /// loaded retire nothing.
    fn retired(&self, jobs: &[String]) -> Vec<(String, String)> {
        let Ok(records) = self.records() else {
            return Vec::new();
        };
        jobs.iter()
            .filter_map(|id| {
                let job = records.jobs.get(id.as_str())?;
                let reason = athena_core::code_health::retired_reason(job)?;
                Some((id.clone(), reason))
            })
            .collect()
    }

    fn review_passes(&self) -> Vec<String> {
        self.athena.review_passes(self.ui)
    }

    fn caps(&self) -> anyhow::Result<Caps> {
        let jc = athena_core::capability::JobConfig::at(&self.athena.git, &self.athena.head()?)?;
        Ok(Caps {
            read: jc.config.budget.reader_usd,
            run: jc.config.budget.job_usd,
            rate: jc.config.budget.verifier_usd,
        })
    }

    fn queue(&self) -> anyhow::Result<QueueView> {
        let records = self.records()?;
        let waiting = |items: Vec<&athena_data::records::WorkItem>| -> Vec<Waiting> {
            items
                .into_iter()
                .map(|w| Waiting {
                    id: w.id.to_string(),
                    title: w.title.clone(),
                    rung: w.rung.as_str().to_string(),
                })
                .collect()
        };
        let (within, above) = work_decisions::split_open(&records);
        let item = |w: steward::QueuedWork| Item {
            job: w.job.as_str().to_string(),
            title: w.title,
            read: w.read,
            interrupted: false,
        };
        let mut items: Vec<Item> = steward::approved_work(&records)
            .into_iter()
            .map(item)
            .collect();
        // A job a work decision approved can also sit on a drained channel: it is listed once.
        let queued: Vec<Item> = steward::queued_work(&records)
            .into_iter()
            .map(item)
            .filter(|i| !items.iter().any(|a| a.job == i.job))
            .collect();
        items.extend(queued);
        // A job a restart interrupted is worked by retrying it. The registry is cleaned first, so a job whose
        // process is gone counts as interrupted.
        // A process counts as working on a job when the registry has it or it holds the job lock: a job
        // between two agent calls has no registry process but its run holds the lock.
        self.athena.state.registry().reap();
        items.extend(
            steward::interrupted_work(&records, &|j| self.athena.worked_on(j))
                .into_iter()
                .map(|w| Item {
                    interrupted: true,
                    ..item(w)
                }),
        );
        // Planning: every open request is fleshed out. Nothing is defaulted: a job that came from a steward
        // proposal serves the proposal's rung; any other request's rung is inferred or flagged.
        let head = self.athena.head()?;
        let plan = items
            .iter()
            .filter_map(|i| self.entry_of(&records, &head, &i.job))
            .collect();
        Ok(QueueView {
            items,
            waiting: waiting(above),
            approvable: waiting(within),
            plan,
        })
    }

    fn stop_requested(&self) -> bool {
        stop_file(self.athena.state.root()).exists()
    }

    fn plan_entry(&self, job: &str) -> Option<PlanEntry> {
        let records = self.records().ok()?;
        let head = self.athena.head().ok()?;
        self.entry_of(&records, &head, job)
    }

    fn job_history(&self) -> Vec<JobEnd> {
        self.records()
            .map(|r| athena_core::reading::job_history(&r))
            .unwrap_or_default()
    }

    fn priority_caps(&self) -> athena_core::plan::TierCaps {
        let caps = self
            .athena
            .head()
            .and_then(|head| athena_core::capability::JobConfig::at(&self.athena.git, &head))
            .map(|jc| jc.config.priority_caps())
            .unwrap_or_default();
        athena_core::plan::TierCaps {
            urgent: caps.urgent as usize,
            high: caps.high as usize,
        }
    }

    fn improvement(&self) -> athena_core::plan::Improvement {
        self.records()
            .map(|records| athena_core::hestia::improvement_of(&records))
            .unwrap_or_default()
    }

    fn person_set(&self) -> Vec<String> {
        self.records()
            .map(|records| {
                records
                    .jobs
                    .iter()
                    .filter(|(_, job)| !job.priorities.is_empty())
                    .map(|(id, _)| id.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn approve(&self, proposal: &str) -> Approval {
        match self.athena.approve_in_limit(proposal, self.ui) {
            Ok(p) => Approval {
                job: Some(p.job.as_str().to_string()),
                cost: p.spent_usd,
                error: p.reader_error.clone(),
            },
            Err(error) => Approval {
                job: None,
                cost: 0.0,
                error: Some(format!("{error:#}")),
            },
        }
    }

    fn previous_rating(&self) -> Option<u8> {
        self.records()
            .ok()?
            .audience_ratings
            .last()
            .map(|r| r.rating)
    }

    fn read(&self, what: ReadOf<'_>) -> Read {
        let (result, before) = match what {
            ReadOf::Queued(job) => (
                match self.athena.go(job, AcceptedBy::Flag, self.ui) {
                    Ok(athena_core::run::GoResult::Reread(p)) => Ok(*p),
                    Ok(athena_core::run::GoResult::Finished(_)) => {
                        Err(anyhow::anyhow!("the request was already read and run"))
                    }
                    Err(error) => Err(error),
                },
                self.job_cost(job),
            ),
            ReadOf::Retry(job) => (self.athena.retry(job, self.ui).map(|(p, _)| p), 0.0),
        };
        if let ReadOf::Retry(old) = what {
            // The retry is a new job. A row waiting for it (the checks or verifier the old job reached) goes
            // to the new job, keeping its stage, until the new job's producer enters; a retry that cannot run
            // leaves no row.
            let moved = match &result {
                Ok(p)
                    if p.reader_error.is_none()
                        && p.reading.as_ref().is_some_and(|r| r.capability.is_some()) =>
                {
                    self.table()
                        .move_row(old, p.job.as_str(), self.athena.state.work_dir(&p.job))
                }
                _ => self.table().remove(old),
            };
            self.table_result(moved);
        }
        match result {
            Ok(p) => Read {
                runnable: p.reading.as_ref().is_some_and(|r| r.capability.is_some()),
                error: p.reader_error.clone(),
                cost: p.spent_usd,
                job: Some(p.job.as_str().to_string()),
                held: false,
            },
            Err(error) => Read {
                job: None,
                cost: match what {
                    ReadOf::Queued(job) => (self.job_cost(job) - before).max(0.0),
                    ReadOf::Retry(_) => 0.0,
                },
                runnable: false,
                error: Some(format!("{error:#}")),
                held: error
                    .downcast_ref::<athena_core::reading::BudgetShort>()
                    .is_some(),
            },
        }
    }

    /// An error (records that cannot be read, a git failure) is no carry: the item ends as it did before.
    fn stale_changes(&self, job: &str) -> Option<StaleChanges> {
        self.athena.stale_changes(job).ok().flatten()
    }

    fn reclaim_interrupted(&self) {
        self.athena.state.registry().reap();
        self.athena.reclaim_interrupted(self.ui);
    }

    fn run(&self, job: &str) -> Run {
        let before = self.job_cost(job);
        // The run reports each stage it enters; the table holds the latest.
        let sink = TableSink {
            table: self.table(),
            athena: self.athena,
            ui: self.ui,
        };
        let result = self
            .athena
            .go_with_stages(job, AcceptedBy::Flag, self.ui, &sink);
        let mut cost = (self.job_cost(job) - before).max(0.0);
        // A job the plan critic stopped as a misread is read again as a retry job inside `go`: that job's
        // result is what `go` returns, or, when it returns an error, the job it made is found from the records.
        let made = |successor: &str| -> Option<String> {
            (successor != job).then(|| successor.to_string())
        };
        let successor = match &result {
            Ok(athena_core::run::GoResult::Finished(f)) => made(f.job.as_str()),
            Ok(athena_core::run::GoResult::Reread(p)) => made(p.job.as_str()),
            Err(_) => self.records().ok().and_then(|records| {
                athena_core::reading::misread_successor(&records, job)
                    .and_then(|j| made(j.as_str()))
            }),
        };
        if let Some(next) = &successor {
            cost += self.job_cost(next);
        }
        let made_from = successor.as_ref().map_or(String::new(), |next| {
            format!(
                " (job {next} was made from job {job} by reading the request again after a misread verdict)"
            )
        });
        match result {
            Ok(athena_core::run::GoResult::Finished(f)) => Run {
                outcome: Some(f.state),
                reason: f.reason,
                cost,
                needs_accepting: false,
                held: false,
                job: successor,
            },
            Ok(athena_core::run::GoResult::Reread(p)) => Run {
                outcome: None,
                reason: if successor.is_some() {
                    format!(
                        "the plan critic judged that the reading misread the request, and the request was read again once as job {}{}; the new reading is not run until it is accepted (`athena go {}`)",
                        p.job,
                        p.reader_error
                            .as_ref()
                            .map_or(String::new(), |e| format!(" ({e})")),
                        p.job
                    )
                } else {
                    format!(
                        "the request was read again after a configuration change and the new reading's scope differs from the earlier one{}; the reading needs accepting (`athena go {job}`)",
                        p.reader_error
                            .as_ref()
                            .map_or(String::new(), |e| format!(" ({e})"))
                    )
                },
                cost,
                needs_accepting: true,
                held: false,
                job: successor,
            },
            Err(error) => {
                let short = error
                    .downcast_ref::<athena_core::reading::BudgetShort>()
                    .is_some();
                Run {
                    outcome: None,
                    // The note goes at the end: the drain tests the start of a reason for a hold.
                    reason: if short {
                        format!("{BUDGET_SHORT}: {error:#}{made_from}")
                    } else {
                        format!("{error:#}{made_from}")
                    },
                    cost,
                    needs_accepting: false,
                    held: short
                        || error.downcast_ref::<athena_core::disk::LowDisk>().is_some()
                        || error
                            .downcast_ref::<athena_core::disk::SlotWait>()
                            .is_some(),
                    job: successor,
                }
            }
        }
    }

    fn land(&self, job: &str) -> Landing {
        self.land_with(job, false)
    }

    fn land_once(&self, job: &str) -> Landing {
        self.land_with(job, true)
    }

    /// Asks [`Athena::landable_work`], which derives the list from the records and the pull-request link
    /// files each time. Records that cannot be loaded list nothing; the queue read that follows fails as it
    /// always did.
    fn unmerged(&self) -> Vec<Unmerged> {
        let Ok(records) = self.records() else {
            return Vec::new();
        };
        self.athena
            .landable_work(&records)
            .into_iter()
            .map(|w| Unmerged {
                job: w.job.as_str().to_string(),
                title: w.title,
                blocked: w.blocked,
                also: w.also.iter().map(|j| j.as_str().to_string()).collect(),
            })
            .collect()
    }

    fn config_after_landing(&self) -> Option<String> {
        // Any read error here is taken as "the landed config is newer than this build": the config was
        // readable before the landing (`caps` parsed it at the start), so the landing is what changed it.
        // The error text is kept so damage of another kind stays visible in the report.
        let head = match self.athena.head() {
            Ok(head) => head,
            Err(error) => return Some(format!("{error:#}")),
        };
        athena_core::capability::JobConfig::unreadable_at(&self.athena.git, &head)
    }

    fn in_flight(&self) -> Vec<String> {
        use steward::LeftoverRow;
        let found = self.table().read();
        // The records are read once for every row. When they cannot be read the rows are left alone: a
        // bookkeeping note never fails the drain.
        let records = self.records();
        let mut lines: Vec<String> = found
            .rows
            .iter()
            .map(|r| {
                let recovery = match &records {
                    Err(e) => format!(
                        "left alone: the records could not be read to decide ({})",
                        one_line(&format!("{e:#}"))
                    ),
                    Ok(records) => match steward::leftover_row_outcome(records, &r.job, &|j| {
                        self.athena.worked_on(j)
                    }) {
                        LeftoverRow::Live => {
                            "left alone: a process still works on it".to_string()
                        }
                        LeftoverRow::Retry => "its process is gone; this drain retries it as a new job, named when the retry is read (budget and job limit permitting)".to_string(),
                        LeftoverRow::NoRecord => "left alone: the job has no record".to_string(),
                        LeftoverRow::NotInterrupted(state) => {
                            format!("left alone: the job is {state}, not interrupted")
                        }
                        LeftoverRow::AlreadyRetried(new) => {
                            format!("left alone: it was already retried as job {new}")
                        }
                        LeftoverRow::OtherChannel(channel) => format!(
                            "left alone: its request is on channel {channel}, which the drain does not work"
                        ),
                    },
                };
                format!(
                    "the in-flight table holds a row left by an earlier run: job {} was at stage {} in {}; {recovery}",
                    r.job,
                    r.stage.as_str(),
                    r.worktree.display()
                )
            })
            .collect();
        lines.extend(found.corrupt.map(|why| {
            format!("the in-flight table was not read and the drain goes on without it: {why}")
        }));
        lines
    }

    fn recovered(&self, old: &str, new: &str) -> Option<String> {
        let row = self
            .table()
            .read()
            .rows
            .into_iter()
            .find(|r| r.job == new)?;
        Some(format!(
            "job {old} was at stage {}; retried as job {new}",
            row.stage.as_str()
        ))
    }

    fn item_over(&self, job: &str) {
        self.table_result(self.table().remove(job));
    }

    fn rebuild(&self) -> Result<Rebuild, String> {
        run_setup(self.athena.git.dir())
    }

    fn build_stale(&self) -> Option<String> {
        // With no `setup.sh` nothing can be built, so a stale line could not be acted on.
        if !has_setup_script(self.athena.git.dir()) {
            return None;
        }
        installed_build_stale(self.athena, &crate::wiring::installed_binary())
    }

    fn check_cap(&self) -> f64 {
        let studies = self
            .athena
            .head()
            .and_then(|head| study_files(&self.athena.git, &head))
            .map_or(1, |s| s.len().max(1));
        let one = self.caps().map_or(0.0, |c| c.rate);
        one * studies as f64
    }

    fn check_page(&self) -> Check {
        let studies = match self
            .athena
            .head()
            .and_then(|head| study_files(&self.athena.git, &head))
        {
            Ok(studies) => studies,
            Err(error) => return Check::fail(format!("the studies could not be read: {error:#}")),
        };
        if studies.is_empty() {
            return Check::fail(
                "no study was found under studies/, so there is no page text to check",
            );
        }
        // The floor: each model must be consistent with itself. It costs nothing, so it goes first.
        let mut problems = Vec::new();
        for (name, files) in &studies {
            if let Some((_, bytes)) = files.iter().find(|(f, _)| f == "model.json") {
                match serde_json::from_slice::<serde_json::Value>(bytes) {
                    Ok(model) => problems.extend(
                        model_contradictions(&model)
                            .into_iter()
                            .map(|p| format!("studies/{name}/model.json: {p}")),
                    ),
                    Err(error) => problems.push(format!(
                        "studies/{name}/model.json: not valid JSON: {error}"
                    )),
                }
            }
        }
        if !problems.is_empty() {
            return Check::fail(problems.join("; "));
        }
        // The source check: every page text file of every study, against that study's pinned source.
        let mut cost = 0.0;
        let mut files_checked = 0;
        for (name, files) in &studies {
            let study = match study_text(name, files) {
                Ok(study) => study,
                Err(why) => {
                    problems.push(format!("studies/{name}: {why}"));
                    continue;
                }
            };
            files_checked += study.files.len();
            let report = self.athena.check_study_text(&study);
            cost += report.cost_usd;
            problems.extend(report.problems);
        }
        if problems.is_empty() {
            Check::pass(format!(
                "{} study(ies), {files_checked} page text file(s), match the pinned source and are consistent with themselves",
                studies.len()
            ))
            .costing(cost)
        } else {
            Check::fail(problems.join("; ")).costing(cost)
        }
    }

    fn rate(&self) -> Rate {
        let before = self.audience_cost();
        let result = self.athena.audience(self.page, &Target::explainer());
        let cost = (self.audience_cost() - before).max(0.0);
        match result {
            Ok(Some(rated)) => Rate {
                rating: Some(rated.rating.rating),
                cost,
                error: None,
            },
            Ok(None) => Rate {
                rating: None,
                cost,
                error: Some("a nested run makes no rating".into()),
            },
            Err(error) => Rate {
                rating: None,
                cost,
                error: Some(format!("{error:#}")),
            },
        }
    }
}

/// `batches_for` takes the drain's order from the plan: it filters and never reorders.
#[cfg(test)]
mod batches_tests {
    use super::*;
    use athena_data::roles::Ladder;

    fn entry(id: &str, rung: Ladder, priority: athena_core::plan::Priority) -> PlanEntry {
        PlanEntry {
            goal: format!("goal of {id}"),
            rung: Some(rung),
            acceptance: vec![format!("{id} works")],
            touches: vec![format!("src/{id}.rs")],
            priority,
            ..PlanEntry::bare(id, &format!("title of {id}"))
        }
    }

    fn ids(batches: &[Vec<Item>]) -> Vec<String> {
        batches.iter().flatten().map(|i| i.job.clone()).collect()
    }

    #[test]
    fn batches_for_flattened_equal_the_plan_order_and_tried_removes_only_that_item() {
        use athena_core::plan::Priority::{High, Low, Normal};
        let mut entries = vec![
            entry("old", Ladder::Implementation, Normal),
            entry("low", Ladder::DesignDecisions, Low),
            entry("new", Ladder::Implementation, High),
            entry("mid", Ladder::DesignDecisions, Normal),
        ];
        entries[3].depends_on = vec!["old".into()];
        let plan = Plan::build(&entries);
        let mut items: Vec<Item> = entries
            .iter()
            .map(|e| Item::queued(&e.id, &e.title))
            .collect();
        // An item with no plan entry comes first, alone.
        items.push(Item::queued("bare", "a request with no plan entry"));
        let all = batches_for(&items, &entries, &plan, &BTreeSet::new());
        assert_eq!(all[0].len(), 1);
        assert_eq!(all[0][0].job, "bare");
        let planned: Vec<Vec<String>> = all[1..]
            .iter()
            .map(|b| b.iter().map(|i| i.job.clone()).collect())
            .collect();
        assert_eq!(planned, plan.groups);
        assert_eq!(ids(&all[1..]), plan.order);
        // What is tried drops out and the rest keeps the plan's order.
        let tried: BTreeSet<String> = [plan.order[1].clone(), "bare".to_string()].into();
        let rest = batches_for(&items, &entries, &plan, &tried);
        let mut expected = plan.order.clone();
        expected.remove(1);
        assert_eq!(ids(&rest), expected);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use athena_core::Quiet;
    use std::cell::RefCell;

    /// The drain asks whether the installed build is behind through `athena_core::status::stale_build_line`,
    /// called once, in `installed_build_stale`. A second copy of the rule would drift from the start check, so
    /// the production half of this file may hold none: no literal of the build paths that no other rule here
    /// names (`xtask/` and `Cargo.lock` are also the explainer-outcome and rebase re-check rules' paths, so
    /// they are not scanned), no text of the stale-build line, and a single call of the function.
    #[test]
    fn the_production_half_of_drain_rs_holds_no_second_copy_of_the_stale_build_rule() {
        let source = include_str!("drain.rs");
        let split = source
            .find("\n#[cfg(test)]\n")
            .expect("the file has a test module");
        let production: String = source[..split]
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for literal in [
            "\"crates/\"",
            "\"rust-toolchain.toml\"",
            "\"defaults.toml\"",
            "\"docs/system-facts.md\"",
        ] {
            assert!(
                !production.contains(literal),
                "a second copy of a build path: {literal}"
            );
        }
        assert!(
            !production.contains("stale build"),
            "a second copy of the stale-build text"
        );
        assert_eq!(
            production.matches("stale_build_line(").count(),
            1,
            "the stale-build rule is called once, in installed_build_stale"
        );
    }

    #[test]
    fn room_tells_waiting_for_a_running_call_from_a_real_shortfall() {
        let mut budget = Budget::new(10.0);
        budget.hold(6.0);
        // 6 held + 4 is exactly the budget; 5 does not fit beside the held cap, but fits once it is gone.
        assert_eq!(budget.room(4.0), Room::Fits);
        assert_eq!(budget.room(5.0), Room::Wait);
        // The call that held 6 cost 7: spent 7 and nothing in flight, so any cap starts while below the budget,
        // and once spend reaches 10 none can.
        budget.release(6.0);
        budget.add(7.0);
        assert_eq!(budget.room(3.0), Room::Fits);
        assert_eq!(budget.room(5.0), Room::Fits);
        budget.add(3.0);
        assert_eq!(budget.room(5.0), Room::Short);
        // With nothing in flight, `room` is `fits`: it never says Wait.
        assert!((0..40).all(|n| {
            let cap = f64::from(n) / 2.0;
            (budget.room(cap) == Room::Fits) == budget.fits(cap) && budget.room(cap) != Room::Wait
        }));
    }

    /// A stub that logs every call and costs what the test says.
    struct Stub {
        calls: RefCell<Vec<String>>,
        read_cost: f64,
        run_cost: f64,
        outcome: OutcomeState,
    }

    impl Steps for Stub {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: vec![Item::queued("j1", "t")],
                ..QueueView::default()
            })
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, what: ReadOf<'_>) -> Read {
            self.calls.borrow_mut().push(format!("read {what:?}"));
            Read {
                job: Some("job-a".into()),
                cost: self.read_cost,
                runnable: true,
                error: None,
                held: false,
            }
        }
        fn run(&self, job: &str) -> Run {
            self.calls.borrow_mut().push(format!("run {job}"));
            Run {
                outcome: Some(self.outcome),
                reason: String::new(),
                cost: self.run_cost,
                ..Run::default()
            }
        }
        fn land(&self, job: &str) -> Landing {
            self.calls.borrow_mut().push(format!("land {job}"));
            Landing::Landed {
                changed: vec!["studies/s/claims.json".into()],
            }
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn rate(&self) -> Rate {
            self.calls.borrow_mut().push("rate".into());
            Rate {
                rating: Some(3),
                cost: 0.1,
                error: None,
            }
        }
    }

    /// Steps with one unread request whose reader is refused each time. `set_aside` answers with the
    /// reason once `after_reads` reads have been made and `silent_asks` questions have been asked.
    struct Refused {
        reads: std::cell::Cell<u32>,
        asked: std::cell::Cell<u32>,
        after_reads: u32,
        silent_asks: u32,
        /// Whether `deem_impossible` can write; the jobs it was asked to close.
        can_close: bool,
        closed: RefCell<Vec<String>>,
    }

    impl Steps for Refused {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            // A closed request is no longer queued.
            let items = if self.closed.borrow().is_empty() {
                vec![Item::queued("j1", "t")]
            } else {
                Vec::new()
            };
            Ok(QueueView {
                items,
                ..QueueView::default()
            })
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, _: ReadOf<'_>) -> Read {
            self.reads.set(self.reads.get() + 1);
            Read {
                job: Some("j1".into()),
                cost: 0.1,
                runnable: false,
                error: Some("refused by a rule".into()),
                held: false,
            }
        }
        fn run(&self, _: &str) -> Run {
            unreachable!("the request is never read")
        }
        fn land(&self, _: &str) -> Landing {
            unreachable!("the request is never read")
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn rate(&self) -> Rate {
            unreachable!("nothing landed")
        }
        fn set_aside(&self, jobs: &[String]) -> Vec<(String, String)> {
            self.asked.set(self.asked.get() + 1);
            if self.asked.get() <= self.silent_asks || self.reads.get() < self.after_reads {
                return Vec::new();
            }
            jobs.iter()
                .map(|j| (j.clone(), "needs rewording: refused twice".to_string()))
                .collect()
        }
        fn deem_impossible(&self, job: &str) -> anyhow::Result<String> {
            if !self.can_close {
                anyhow::bail!("the records are locked");
            }
            self.closed.borrow_mut().push(job.to_string());
            Ok(format!(
                "closed {job} as deemed impossible as worded: refused twice"
            ))
        }
    }

    fn refused(after_reads: u32, silent_asks: u32) -> Refused {
        Refused {
            reads: std::cell::Cell::new(0),
            asked: std::cell::Cell::new(0),
            after_reads,
            silent_asks,
            can_close: false,
            closed: RefCell::new(Vec::new()),
        }
    }

    /// Steps with one queued item whose every attempt is rejected, and a line that is owed a retry: `owe`
    /// answers what `owe_retry` says (an error when `None`), `impossible` says whether the line used up its
    /// attempts.
    struct Owing {
        runs: std::cell::Cell<u32>,
        owe: Option<String>,
        impossible: bool,
        owed: RefCell<Vec<String>>,
        closed: RefCell<Vec<String>>,
    }

    impl Steps for Owing {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            // A closed request is no longer queued.
            let items = if self.closed.borrow().is_empty() {
                vec![Item::queued("j1", "t")]
            } else {
                Vec::new()
            };
            Ok(QueueView {
                items,
                ..QueueView::default()
            })
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, _: ReadOf<'_>) -> Read {
            Read {
                job: Some("j1".into()),
                cost: 0.1,
                runnable: true,
                error: None,
                held: false,
            }
        }
        fn run(&self, _: &str) -> Run {
            self.runs.set(self.runs.get() + 1);
            Run {
                outcome: Some(OutcomeState::Rejected),
                reason: "the verdict is fail".into(),
                cost: 0.1,
                ..Run::default()
            }
        }
        fn land(&self, _: &str) -> Landing {
            unreachable!("nothing passes")
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn rate(&self) -> Rate {
            unreachable!("nothing landed")
        }
        fn impossible(&self, jobs: &[String]) -> Vec<(String, String)> {
            if self.impossible && self.runs.get() >= 2 {
                return jobs
                    .iter()
                    .map(|j| (j.clone(), "limit".to_string()))
                    .collect();
            }
            Vec::new()
        }
        fn deem_impossible(&self, job: &str) -> anyhow::Result<String> {
            self.closed.borrow_mut().push(job.to_string());
            Ok("closed as deemed impossible".into())
        }
        fn owe_retry(&self, job: &str) -> anyhow::Result<Option<String>> {
            self.owed.borrow_mut().push(job.to_string());
            match &self.owe {
                Some(text) => Ok(Some(text.clone())),
                None => anyhow::bail!("the records are locked"),
            }
        }
    }

    fn owing(owe: Option<&str>, impossible: bool) -> Owing {
        Owing {
            runs: std::cell::Cell::new(0),
            owe: owe.map(str::to_string),
            impossible,
            owed: RefCell::new(Vec::new()),
            closed: RefCell::new(Vec::new()),
        }
    }

    #[test]
    fn an_item_that_failed_twice_on_a_line_owed_a_retry_ends_with_the_retry_written_down() {
        let steps = owing(Some("retry queued as job j2, attempt 3 of 4"), false);
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert_eq!(steps.runs.get(), 2, "the item's own two attempts");
        assert_eq!(*steps.owed.borrow(), ["j1"]);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("item j1 failed: retry queued as job j2, attempt 3 of 4")),
            "{:?}",
            report.notes
        );
        assert!(
            report.notes.iter().all(|n| !n.contains("failed twice")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_retry_that_cannot_be_queued_is_reported_with_the_command_that_retries_it_by_hand() {
        let steps = owing(None, false);
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert_eq!(steps.runs.get(), 2);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("item j1 did not land")
                    && n.contains("could not be queued: the records are locked")
                    && n.contains("athena retry")),
            "{:?}",
            report.notes
        );
        // The item still ends as before: nothing is lost, and it is named.
        assert_eq!(report.jobs.iter().filter(|j| j.item == "j1").count(), 2);
    }

    #[test]
    fn an_item_whose_line_used_up_its_attempts_is_closed_instead_of_owed_a_retry() {
        let steps = owing(Some("never asked"), true);
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert_eq!(steps.runs.get(), 2);
        assert_eq!(*steps.closed.borrow(), ["j1"]);
        assert!(
            steps.owed.borrow().is_empty(),
            "no retry is owed at the limit"
        );
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("item j1 is deemed impossible: closed as deemed impossible")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_set_aside_item_is_closed_as_deemed_impossible_when_the_steps_can_write() {
        let steps = Refused {
            can_close: true,
            ..refused(2, 0)
        };
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert_eq!(*steps.closed.borrow(), ["j1"], "{:?}", report.notes);
        assert!(
            report.notes.iter().any(|n| n.contains(
                "item j1 is deemed impossible: closed j1 as deemed impossible as worded"
            )),
            "{:?}",
            report.notes
        );
        assert!(
            report.notes.iter().all(|n| !n.contains("is set aside")),
            "the close is the outcome, not a pass-over: {:?}",
            report.notes
        );
    }

    #[test]
    fn a_close_that_cannot_be_written_leaves_the_item_passed_over_with_the_error() {
        let steps = refused(2, 0);
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("item j1 is set aside")
                    && n.contains(
                        "could not be closed as deemed impossible: the records are locked"
                    )),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_second_refusal_in_one_drain_ends_the_item_set_aside_not_skipped() {
        // The answer is empty before the second read: the item gets that read, and the second read's
        // refusal ends it as set aside, with the reason, in this drain.
        let steps = refused(2, 0);
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert_eq!(steps.reads.get(), 2);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("item j1 is set aside: needs rewording: refused twice")),
            "{:?}",
            report.notes
        );
        assert!(
            report.notes.iter().all(|n| !n.contains("skipped")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn an_item_set_aside_before_its_turn_is_not_read() {
        // The plan was made while the item was not set aside; the answer at its turn says it is.
        let steps = refused(0, 1);
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert_eq!(steps.reads.get(), 0, "{:?}", report.notes);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("item j1 is set aside")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn two_refusals_that_are_not_set_aside_are_skipped_for_this_drain_only() {
        let steps = refused(u32::MAX, 0);
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert_eq!(steps.reads.get(), 2);
        assert!(
            report.notes.iter().any(|n| n.contains("skipped")),
            "{:?}",
            report.notes
        );
        assert!(report.notes.iter().all(|n| !n.contains("set aside")));
    }

    /// Steps with one queued structural pass whose `go` retires it: the read fails with the retirement text,
    /// and `retired` names the job once that read was made.
    struct Retiring {
        reads: std::cell::Cell<u32>,
    }

    impl Steps for Retiring {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: vec![Item::queued("j1", "Structural pass: crates/x/src/big.rs")],
                ..QueueView::default()
            })
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, _: ReadOf<'_>) -> Read {
            self.reads.set(self.reads.get() + 1);
            Read {
                job: None,
                cost: 0.0,
                runnable: false,
                error: Some("job j1 retired: the file is no longer over any limit".into()),
                held: false,
            }
        }
        fn run(&self, _: &str) -> Run {
            unreachable!("a retired pass is never run")
        }
        fn land(&self, _: &str) -> Landing {
            unreachable!("a retired pass is never run")
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn rate(&self) -> Rate {
            unreachable!("nothing landed")
        }
        fn retired(&self, jobs: &[String]) -> Vec<(String, String)> {
            if self.reads.get() == 0 {
                return Vec::new();
            }
            jobs.iter()
                .map(|j| {
                    (
                        j.clone(),
                        "the file is no longer over any limit".to_string(),
                    )
                })
                .collect()
        }
    }

    #[test]
    fn a_retired_structural_pass_is_passed_over_once_not_failed_twice() {
        let steps = Retiring {
            reads: std::cell::Cell::new(0),
        };
        let report = drain(&steps, limits(5.0), &Quiet).unwrap();
        assert_eq!(steps.reads.get(), 1, "{:?}", report.notes);
        assert!(
            report.notes.iter().any(|n| {
                n.contains("item j1 is retired: the file is no longer over any limit")
            }),
            "{:?}",
            report.notes
        );
        assert!(
            report.notes.iter().all(|n| !n.contains("failed twice")),
            "{:?}",
            report.notes
        );
    }

    /// Steps that only list a queue of `(id, priority)` entries, oldest first, with urgent capped at 3.
    struct Capped {
        queue: Vec<(&'static str, athena_core::plan::Priority)>,
        person_set: Vec<String>,
    }

    impl Steps for Capped {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: self
                    .queue
                    .iter()
                    .map(|(id, _)| Item::queued(id, id))
                    .collect(),
                plan: self
                    .queue
                    .iter()
                    .map(|(id, priority)| PlanEntry {
                        goal: format!("goal of {id}"),
                        rung: Some(athena_data::roles::Ladder::Implementation),
                        acceptance: vec![format!("{id} works")],
                        touches: vec![format!("src/{id}.rs")],
                        priority: *priority,
                        ..PlanEntry::bare(id, id)
                    })
                    .collect(),
                ..QueueView::default()
            })
        }
        fn priority_caps(&self) -> athena_core::plan::TierCaps {
            athena_core::plan::TierCaps {
                urgent: 3,
                high: 10,
            }
        }
        fn person_set(&self) -> Vec<String> {
            self.person_set.clone()
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, _: ReadOf<'_>) -> Read {
            panic!("every entry is complete, so nothing is read");
        }
        fn run(&self, _: &str) -> Run {
            panic!("planning runs nothing");
        }
        fn land(&self, _: &str) -> Landing {
            panic!("planning lands nothing");
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn rate(&self) -> Rate {
            panic!("planning rates nothing");
        }
    }

    #[test]
    fn a_plan_demotes_over_the_cap_with_one_note_each_and_no_false_contradiction() {
        use athena_core::plan::Priority::{High, Urgent};
        let steps = Capped {
            queue: vec![
                ("h0", High),
                ("u1", Urgent),
                ("u2", Urgent),
                ("u3", Urgent),
                ("u4", Urgent),
                ("u5", Urgent),
            ],
            person_set: vec!["u5".into()],
        };
        let report = plan(&steps, 1.0, &Quiet).unwrap();
        // The person-set item keeps its tier; the two newest others drop. They are planned after the older
        // high item, which would read as a contradiction if the order were judged by their original tier.
        assert_eq!(report.plan.order[..3], ["u1", "u2", "u5"]);
        let demoted: Vec<&str> = report.plan.demoted.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(demoted, ["u3", "u4"]);
        let lines: Vec<&String> = report
            .notes
            .iter()
            .filter(|n| n.starts_with("demoted "))
            .collect();
        assert_eq!(lines.len(), 2, "{:?}", report.notes);
        assert!(lines[0].starts_with("demoted u3 · u3 from urgent to high"));
        assert!(
            !report.notes.iter().any(|n| n.contains("contradicts")),
            "{:?}",
            report.notes
        );
    }

    fn limits(budget: f64) -> Limits {
        Limits {
            budget_usd: budget,
            target_rating: 4,
            max_jobs: 10,
        }
    }

    /// Steps with an empty queue that log when the review passes run and when the queue is read.
    struct Housekeeping {
        calls: RefCell<Vec<&'static str>>,
    }

    impl Steps for Housekeeping {
        fn review_passes(&self) -> Vec<String> {
            self.calls.borrow_mut().push("review");
            vec![
                "backfill: summary".into(),
                "evidence labels: summary".into(),
            ]
        }
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            self.calls.borrow_mut().push("queue");
            Ok(QueueView::default())
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, _: ReadOf<'_>) -> Read {
            unreachable!("nothing is queued")
        }
        fn run(&self, _: &str) -> Run {
            unreachable!("nothing is queued")
        }
        fn land(&self, _: &str) -> Landing {
            unreachable!("nothing is queued")
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn rate(&self) -> Rate {
            unreachable!("nothing is queued")
        }
    }

    /// A UI that keeps its lines.
    #[derive(Default)]
    struct Kept(Mutex<Vec<String>>);

    impl Ui for Kept {
        fn line(&self, text: &str) {
            self.0.lock().unwrap().push(text.to_string());
        }
    }

    #[test]
    fn a_drain_runs_the_review_passes_before_it_reads_the_queue_and_prints_a_line_for_each() {
        let steps = Housekeeping {
            calls: RefCell::new(Vec::new()),
        };
        let ui = Kept::default();
        drain(&steps, limits(3.0), &ui).unwrap();
        assert_eq!(*steps.calls.borrow(), ["review", "queue"]);
        let lines = ui.0.lock().unwrap();
        assert_eq!(
            *lines,
            ["backfill: summary", "evidence labels: summary"],
            "one line per pass"
        );
    }

    #[test]
    fn a_call_starts_while_spend_is_below_the_budget_and_not_after() {
        let budget = Budget::new(2.0);
        assert!(budget.fits(2.0), "exactly the budget fits");
        assert!(
            budget.fits(2.01),
            "nothing in flight and nothing spent: it starts"
        );
        let mut spent = Budget::new(2.0);
        spent.add(1.5);
        assert!(spent.fits(0.5));
        assert!(
            spent.fits(0.51),
            "nothing in flight and spend below the budget"
        );
        // Beside a call in flight the whole cap still has to fit.
        spent.hold(0.1);
        assert!(spent.fits(0.4));
        assert!(!spent.fits(0.51));
        // Once spend reaches the budget nothing starts, however small the cap.
        let mut over = Budget::new(2.0);
        over.add(2.5);
        assert!(!over.fits(0.0001));
        let mut exact = Budget::new(2.0);
        exact.add(2.0);
        assert!(!exact.fits(0.0001));
    }

    #[test]
    fn a_call_may_start_below_the_budget_and_room_turns_short_once_spend_reaches_it() {
        let mut budget = Budget::new(1.0);
        budget.add(0.6);
        // 0.6 + 0.8 is more than 1.0, but nothing is in flight and 0.6 is below the budget.
        assert!(budget.fits(0.8));
        assert_eq!(budget.room(0.8), Room::Fits);
        // The call cost its whole cap and spend has reached the budget: the run is over.
        budget.add(0.4);
        assert!(!budget.fits(0.8));
        assert_eq!(budget.room(0.8), Room::Short);
        // Just under the budget, to the tolerance, counts as reached.
        let mut near = Budget::new(1.0);
        near.add(1.0 - 1e-12);
        assert_eq!(near.room(0.5), Room::Short);
    }

    #[test]
    fn a_cap_that_would_pass_the_total_beside_held_caps_waits() {
        let mut budget = Budget::new(10.0);
        budget.add(3.0);
        budget.hold(6.0);
        // 3 + 6 + 1 is exactly the budget; 5 and 100 would pass it beside the held cap.
        assert_eq!(budget.room(1.0), Room::Fits);
        assert_eq!(budget.room(5.0), Room::Wait);
        assert_eq!(budget.room(100.0), Room::Wait);
        assert!(!budget.fits(5.0));
        // Once the held call has ended nothing is in flight and spend is below the budget: any cap starts.
        budget.release(6.0);
        assert_eq!(budget.room(100.0), Room::Fits);
        // Spend reaching the budget is Short, whatever is held or not.
        budget.add(7.0);
        assert_eq!(budget.room(0.1), Room::Short);
        budget.hold(1.0);
        assert_eq!(budget.room(0.1), Room::Short);
        // Float residue left by hold and release is not a call in flight.
        let mut residue = Budget::new(10.0);
        residue.hold(0.1);
        residue.hold(0.2);
        residue.release(0.1);
        residue.release(0.2);
        assert_eq!(residue.room(50.0), Room::Fits);
    }

    #[test]
    fn nothing_starts_after_a_job_cost_more_than_its_cap_not_even_the_retry_reading() {
        // Budget 3.0; the reading (cap 0.5) cost 0.5 and the run (cap 1.0) cost 2.5 and was rejected. Spent is
        // 3.0, the whole budget, so the retry's reading and run are not started.
        let stub = Stub {
            calls: RefCell::new(Vec::new()),
            read_cost: 0.5,
            run_cost: 2.5,
            outcome: OutcomeState::Rejected,
        };
        let report = drain(&stub, limits(3.0), &Quiet).unwrap();
        assert_eq!(report.stop, Stop::BudgetSpent);
        assert_eq!(
            *stub.calls.borrow(),
            ["read Queued(\"j1\")", "run job-a"],
            "no retry reading, no second run, no rating, no landing"
        );
        assert!((report.spent_usd - 3.0).abs() < 1e-9);
        assert_eq!(report.queued.len(), 1, "the item stays queued");
    }

    #[test]
    fn a_reading_that_used_up_the_budget_stops_before_the_run() {
        // Budget 1.4: the reading (cap 0.5) and the run (cap 1.0) do not both fit, but nothing is in flight
        // and nothing is spent, so the job starts. The reading costs 1.4, the whole budget: the run is not made.
        let stub = Stub {
            calls: RefCell::new(Vec::new()),
            read_cost: 1.4,
            run_cost: 0.1,
            outcome: OutcomeState::Landed,
        };
        let report = drain(&stub, limits(1.4), &Quiet).unwrap();
        assert_eq!(report.stop, Stop::BudgetSpent);
        assert_eq!(*stub.calls.borrow(), ["read Queued(\"j1\")"]);
        assert!((report.spent_usd - 1.4).abs() < 1e-9);
    }

    fn model(changed_by: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "counters": [{"id": "places-held", "changed_by": changed_by}],
            "transitions": [
                {"id": "t1", "retry": null},
                {"id": "t2", "retry": {"changes": ["places-held falls when another worker records its ready PR or is cleaned up"]}}
            ]
        })
    }

    #[test]
    fn a_counter_whose_changed_by_omits_a_transition_its_retry_changes_is_a_contradiction() {
        let found = model_contradictions(&model(&["t1", "t3"]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("places-held") && found[0].contains("t2"));
        assert!(model_contradictions(&model(&["t1", "t3", "t4"])).is_empty());
    }

    #[test]
    fn the_shipped_firstmate_model_is_consistent() {
        let text = include_str!("../../../studies/firstmate-work-handling/model.json");
        let model: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(model_contradictions(&model), Vec::<String>::new());
    }

    #[test]
    fn only_paths_the_explainer_is_built_from_change_the_outcome() {
        let paths = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for yes in [
            "studies/firstmate-work-handling/intro.json",
            "xtask/src/site.rs",
            ".github/workflows/pages.yml",
        ] {
            assert!(changes_outcome(&paths(&["README.md", yes])), "{yes}");
        }
        for no in [
            "README.md",
            "crates/athena-cli/src/drain.rs",
            "docs/decisions.md",
            "studies-notes.md",
            ".github/workflows/ci.yml",
        ] {
            assert!(!changes_outcome(&paths(&[no])), "{no}");
        }
        assert!(!changes_outcome(&[]));
    }

    #[test]
    fn a_study_file_added_later_is_page_text_and_a_study_without_a_pin_cannot_be_checked() {
        let file = |name: &str, body: &str| (name.to_string(), body.as_bytes().to_vec());
        let pin = format!(
            r#"{{"repository_url": "https://example.com/r.git", "sha": "{}"}}"#,
            "b".repeat(40)
        );
        let files = vec![
            file("pin.json", &pin),
            file("validation.json", "{}"),
            file("claims.json", "[]"),
            file("notes.md", "a new text file"),
        ];
        let study = study_text("s", &files).unwrap();
        let names: Vec<&str> = study.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["claims.json", "notes.md"]);
        assert!(study_text("s", &files[1..]).is_err(), "no pin");
        let bad = vec![file("pin.json", &pin), file("blob.bin", "")];
        let mut bad = bad;
        bad[1].1 = vec![0xff, 0xfe];
        assert!(study_text("s", &bad).unwrap_err().contains("not text"));
    }

    #[test]
    fn every_stop_reason_has_a_label_and_a_meaning() {
        for stop in Stop::ALL {
            assert!(!stop.label().is_empty() && !stop.meaning().is_empty());
        }
        assert!(Stop::QueueEmpty.meaning().contains("not success"));
        assert!(Stop::NeedsReinstall.meaning().contains("reinstall"));
    }

    // ---- The drain's life cycle: pid file, status, stop, restart, stale-build refusal ----

    /// A child process that is killed and reaped when the test ends, however it ends.
    struct Reaped(std::process::Child);

    impl Reaped {
        fn id(&self) -> u32 {
            self.0.id()
        }
    }

    impl Drop for Reaped {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// A process that sleeps, with `arg0` as the first word of its command line.
    fn sleeper(arg0: &str) -> Reaped {
        use std::os::unix::process::CommandExt;
        Reaped(
            std::process::Command::new("sleep")
                .arg0(arg0)
                .arg("60")
                .spawn()
                .unwrap(),
        )
    }

    /// The pid record of a live process, with its real start marker.
    fn record_of(pid: u32, build: &str) -> PidRecord {
        PidRecord {
            pid,
            started: RealProcs.start_marker(pid).expect("the process is alive"),
            build: build.into(),
            at: "2026-11-05T20:00:00Z".into(),
        }
    }

    const BUILD: &str = "athena 0.0.0 (commit abcdef123456)";

    /// A wait with short polls.
    fn quick(limit: Option<Duration>) -> StopWait {
        StopWait {
            limit,
            poll: Duration::from_millis(20),
            notice: Duration::from_secs(30),
            start: Duration::from_secs(10),
        }
    }

    /// The state once the drain stops showing as running (a killed child that is not yet reaped takes a
    /// moment to become a zombie), or after ten seconds.
    fn settled(root: &Path) -> DrainState {
        for _ in 0..500 {
            let state = drain_state(root, &RealProcs);
            if !matches!(state, DrainState::Running(_)) {
                return state;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        drain_state(root, &RealProcs)
    }

    #[test]
    fn the_start_marker_is_read_by_pid_from_the_stat_text_or_the_ps_text() {
        // A command name with spaces and parentheses must not shift the fields.
        let stat =
            "1234 (a b) c) S 1 1234 1234 0 -1 4194560 100 0 0 0 0 0 0 0 20 0 1 0 987654 1000 100";
        assert_eq!(linux_marker(stat).as_deref(), Some("987654"));
        assert_eq!(linux_marker(&stat.replace(") S 1", ") Z 1")), None);
        assert_eq!(linux_marker("garbage"), None);
        assert_eq!(
            ps_marker("Thu Nov  5 20:59:32 2026 Ss\n").as_deref(),
            Some("Thu Nov 5 20:59:32 2026")
        );
        assert_eq!(ps_marker("Thu Nov  5 20:59:32 2026 Z+\n"), None);
        assert_eq!(ps_marker(""), None);
        let own = RealProcs.start_marker(std::process::id());
        assert!(own.is_some());
        assert_eq!(own, RealProcs.start_marker(std::process::id()));
    }

    #[test]
    fn commit_in_version_reads_the_commit_athena_version_prints() {
        assert_eq!(
            commit_in_version("athena 0.1.0 (commit abc123def456)\n").as_deref(),
            Some("abc123def456")
        );
        assert_eq!(
            commit_in_version("athena 0.1.0 (commit abc123def456, dirty)").as_deref(),
            Some("abc123def456")
        );
        assert_eq!(
            commit_in_version("athena 0.1.0 (commit unknown, dirty)"),
            None
        );
        assert_eq!(commit_in_version("athena 0.1.0"), None);
    }

    /// A stand-in drain whose command line reads `athena drain ...`. It exits only when both the stop file and
    /// the release file exist, so a test decides when it ends.
    fn stand_in_drain(root: &Path, release: &Path) -> Reaped {
        use std::os::unix::process::CommandExt;
        let script = r#"while [ ! -e "$1" ] || [ ! -e "$2" ]; do sleep 0.05; done"#;
        Reaped(
            std::process::Command::new("sh")
                .arg0("athena drain --budget 5")
                .args(["-c", script, "sh"])
                .arg(stop_file(root))
                .arg(release)
                .spawn()
                .unwrap(),
        )
    }

    /// Real processes, except that the first lookup, once it has read the process, creates the release file.
    /// The lookup that `stop_and_wait` makes before it waits therefore sees the stand-in alive, and the
    /// stand-in can only exit after the wait has begun.
    struct ReleaseAfterFirstLookup {
        release: PathBuf,
        released: std::sync::atomic::AtomicBool,
    }

    impl Procs for ReleaseAfterFirstLookup {
        fn start_marker(&self, pid: u32) -> Option<String> {
            let marker = RealProcs.start_marker(pid);
            if !self
                .released
                .swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                std::fs::write(&self.release, "go\n").unwrap();
            }
            marker
        }
    }

    #[test]
    fn a_stand_in_drain_that_exited_before_the_waiting_stop_reads_as_dead_not_exited() {
        // The shape the stop test had before the release file: the stand-in is gone by the time the waiting
        // call looks, so the call finds no running drain. A dead pid with no earlier sighting is
        // indistinguishable from a crashed or stale drain, so it stays NotRunning(Dead).
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let release = root.join("release");
        let mut drain_child = stand_in_drain(root, &release);
        let record = record_of(drain_child.id(), BUILD);
        write_record(root, &record).unwrap();
        let asked = stop_and_wait(root, &RealProcs, None, &Quiet).unwrap();
        assert_eq!(asked, StopOutcome::Asked(record.clone()));
        std::fs::write(&release, "go\n").unwrap();
        drain_child.0.wait().unwrap();
        let waited = stop_and_wait(
            root,
            &RealProcs,
            Some(&quick(Some(Duration::from_secs(20)))),
            &Quiet,
        )
        .unwrap();
        assert_eq!(
            waited,
            StopOutcome::NotRunning(NotRunning::Dead(record.pid))
        );
    }

    #[test]
    fn status_and_stop_find_the_drain_by_pid_file_when_command_lines_contain_drain() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let release = root.join("release");
        // Two processes whose command lines read `athena drain ...`. Only one is named in the pid file.
        let drain_child = stand_in_drain(root, &release);
        let decoy = sleeper("athena drain --budget 9");
        let record = record_of(drain_child.id(), BUILD);
        write_record(root, &record).unwrap();

        match drain_state(root, &RealProcs) {
            DrainState::Running(found) => assert_eq!(found, record),
            other => panic!("expected the drain to be running: {other:?}"),
        }
        let status = crate::display::drain_status(&drain_state(root, &RealProcs), false);
        assert!(
            status.contains(&format!("pid {}", drain_child.id())),
            "{status}"
        );
        assert!(
            status.contains(BUILD) && status.contains("running"),
            "{status}"
        );
        assert!(!status.contains(&decoy.id().to_string()), "{status}");

        // A stop with no wait only asks.
        let asked = stop_and_wait(root, &RealProcs, None, &Quiet).unwrap();
        assert_eq!(asked, StopOutcome::Asked(record.clone()));
        assert!(stop_file(root).exists());
        // Asking again with a wait returns once the drain has exited. The stand-in exits at the stop file only
        // once the release file exists, and the release is made after this call has seen it running.
        let waited = stop_and_wait(
            root,
            &ReleaseAfterFirstLookup {
                release: release.clone(),
                released: std::sync::atomic::AtomicBool::new(false),
            },
            Some(&quick(Some(Duration::from_secs(20)))),
            &Quiet,
        )
        .unwrap();
        assert_eq!(waited, StopOutcome::Exited(record));
        assert!(matches!(
            settled(root),
            DrainState::NotRunning(NotRunning::Dead(_))
        ));
        let mut decoy = decoy;
        assert!(
            decoy.0.try_wait().unwrap().is_none(),
            "the decoy was not touched"
        );
    }

    #[test]
    fn a_missing_dead_or_recycled_pid_file_is_not_running_and_signals_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let status = |state: &DrainState| crate::display::drain_status(state, false);

        // No file.
        let state = drain_state(root, &RealProcs);
        assert_eq!(state, DrainState::NotRunning(NotRunning::Missing));
        assert_eq!(state.exit_code(), 2);
        assert!(status(&state).contains("no drain is running"));
        let stopped = stop_and_wait(root, &RealProcs, None, &Quiet).unwrap();
        assert_eq!(stopped, StopOutcome::NotRunning(NotRunning::Missing));
        assert!(stop_file(root).exists(), "the stop is still asked for");

        // A file that is not a pid record.
        std::fs::write(pid_file(root), "not json").unwrap();
        let state = drain_state(root, &RealProcs);
        assert!(
            matches!(state, DrainState::NotRunning(NotRunning::Unreadable(_))),
            "{state:?}"
        );
        assert_eq!(state.exit_code(), 2);

        // A process that exited and was reaped.
        let mut gone = sleeper("athena drain");
        let record = record_of(gone.id(), BUILD);
        gone.0.kill().unwrap();
        gone.0.wait().unwrap();
        write_record(root, &record).unwrap();
        let state = drain_state(root, &RealProcs);
        assert_eq!(state, DrainState::NotRunning(NotRunning::Dead(record.pid)));
        assert!(status(&state).contains("has exited"));

        // A process that exited and is not yet reaped (a zombie) is not the drain either.
        let zombie = sleeper("athena drain");
        let record = record_of(zombie.id(), BUILD);
        let mut zombie = zombie;
        zombie.0.kill().unwrap();
        write_record(root, &record).unwrap();
        assert_eq!(
            settled(root),
            DrainState::NotRunning(NotRunning::Dead(record.pid))
        );
        drop(zombie);

        // A pid that another process holds now: the file's marker is from an earlier process.
        let mut other = sleeper("athena drain --budget 5");
        let recycled = PidRecord {
            started: "1".into(),
            ..record_of(other.id(), BUILD)
        };
        write_record(root, &recycled).unwrap();
        let state = drain_state(root, &RealProcs);
        assert_eq!(
            state,
            DrainState::NotRunning(NotRunning::Recycled(other.id()))
        );
        assert_eq!(state.exit_code(), 2);
        assert!(status(&state).contains("different process"));
        let stopped = stop_and_wait(
            root,
            &RealProcs,
            Some(&quick(Some(Duration::from_secs(5)))),
            &Quiet,
        )
        .unwrap();
        assert_eq!(
            stopped,
            StopOutcome::NotRunning(NotRunning::Recycled(other.id()))
        );
        assert!(
            other.0.try_wait().unwrap().is_none(),
            "the other process was not signalled"
        );
    }

    #[test]
    fn a_stale_binary_start_is_refused_and_dispatches_no_job() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(stop_file(root), "stop\n").unwrap();
        let stub = Stub {
            calls: RefCell::new(Vec::new()),
            read_cost: 0.1,
            run_cost: 0.1,
            outcome: OutcomeState::Landed,
        };
        let stale = || {
            Some(
                "stale build: this athena was built from aaaaaaaaaaaa, and 3 file(s) under crates/, xtask/, Cargo.toml, Cargo.lock or setup.sh changed by bbbbbbbbbbbb; run ./setup.sh"
                    .to_string(),
            )
        };
        let error = guarded(root, &RealProcs, BUILD, &stale, || {
            drain(&stub, limits(5.0), &Quiet)
        })
        .unwrap_err()
        .to_string();
        assert!(error.contains("refusing to start the drain"), "{error}");
        assert!(error.contains("nothing was dispatched"), "{error}");
        assert!(
            error.contains("aaaaaaaaaaaa") && error.contains("bbbbbbbbbbbb"),
            "{error}"
        );
        assert!(error.contains("./setup.sh"), "{error}");
        assert!(stub.calls.borrow().is_empty(), "{:?}", stub.calls.borrow());
        assert!(!pid_file(root).exists());
        assert!(stop_file(root).exists(), "a refused start changes nothing");

        // The same start with a build that is not stale goes ahead.
        guarded(root, &RealProcs, BUILD, &|| None, || {
            drain(&stub, limits(5.0), &Quiet)
        })
        .unwrap();
        assert!(!stub.calls.borrow().is_empty());
        assert!(
            !pid_file(root).exists(),
            "the pid file is removed when the run ends"
        );
    }

    #[test]
    fn the_pid_file_is_written_at_start_removed_on_exit_and_a_second_live_start_is_refused() {
        use std::panic::{AssertUnwindSafe, catch_unwind};
        let own = std::process::id();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let run = |root: &Path, f: &mut dyn FnMut()| {
            guarded(root, &RealProcs, BUILD, &|| None, || {
                f();
                Ok(())
            })
        };

        // (1) Written at start, removed at exit.
        let mut inside = None;
        run(root, &mut || {
            inside = std::fs::read_to_string(pid_file(root)).ok();
        })
        .unwrap();
        let written: PidRecord =
            serde_json::from_str(&inside.expect("written while running")).unwrap();
        assert_eq!((written.pid, written.build.as_str()), (own, BUILD));
        assert_eq!(Some(written.started), RealProcs.start_marker(own));
        assert!(!pid_file(root).exists());

        // (2) A live drain is named in the file: the second start is refused and changes nothing.
        let live = sleeper("athena drain");
        let first = record_of(live.id(), BUILD);
        write_record(root, &first).unwrap();
        std::fs::write(stop_file(root), "stop\n").unwrap();
        let mut ran = false;
        let error = run(root, &mut || ran = true).unwrap_err().to_string();
        assert!(
            error.contains(&format!("a drain is already running (pid {}", live.id())),
            "{error}"
        );
        assert!(!ran);
        assert!(
            stop_file(root).exists(),
            "the first drain's pending stop is kept"
        );
        let kept: PidRecord =
            serde_json::from_str(&std::fs::read_to_string(pid_file(root)).unwrap()).unwrap();
        assert_eq!(kept, first, "the first drain's file is not touched");
        drop(live);

        // (3) The file names this very process: the drain carrying on after its own rebuild. It is taken
        // over and the stop file, which belongs to this run, stays.
        write_record(root, &record_of(own, "athena 0.0.0 (commit 000000000000)")).unwrap();
        let mut stop_seen = false;
        run(root, &mut || stop_seen = stop_file(root).exists()).unwrap();
        assert!(stop_seen, "a stop asked for before the exec is kept");
        assert!(!pid_file(root).exists());

        // (4) A panic still removes the file.
        let caught = catch_unwind(AssertUnwindSafe(|| {
            let _ = run(root, &mut || panic!("the drain panicked"));
        }));
        assert!(caught.is_err());
        assert!(!pid_file(root).exists());

        // (5) A leftover naming a dead process is replaced, and an old stop file is removed.
        let mut dead = sleeper("athena drain");
        write_record(root, &record_of(dead.id(), BUILD)).unwrap();
        dead.0.kill().unwrap();
        dead.0.wait().unwrap();
        let mut seen = (None, true);
        run(root, &mut || {
            seen = (
                std::fs::read_to_string(pid_file(root)).ok(),
                stop_file(root).exists(),
            )
        })
        .unwrap();
        assert!(seen.0.unwrap().contains(&format!("\"pid\": {own}")));
        assert!(!seen.1, "a stop left by an earlier run is removed");

        // (6) No file at all, and an old stop file.
        std::fs::write(stop_file(root), "stop\n").unwrap();
        let mut stop_seen = true;
        run(root, &mut || stop_seen = stop_file(root).exists()).unwrap();
        assert!(!stop_seen);
    }

    #[test]
    fn refuse_start_refuses_a_stale_build_and_any_live_drain_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let own = std::process::id();
        let never = || None;

        // A missing, unreadable, dead and recycled file are no drain.
        refuse_start(root, &RealProcs, &never).unwrap();
        std::fs::write(pid_file(root), "not a record").unwrap();
        refuse_start(root, &RealProcs, &never).unwrap();
        let mut dead = sleeper("athena drain");
        let gone = record_of(dead.id(), BUILD);
        dead.0.kill().unwrap();
        dead.0.wait().unwrap();
        write_record(root, &gone).unwrap();
        refuse_start(root, &RealProcs, &never).unwrap();
        let live = sleeper("athena drain");
        let mut recycled = record_of(live.id(), BUILD);
        recycled.started = "a different start".into();
        write_record(root, &recycled).unwrap();
        refuse_start(root, &RealProcs, &never).unwrap();

        // A live drain, another process, is refused with the text the drain itself gives.
        let first = record_of(live.id(), BUILD);
        write_record(root, &first).unwrap();
        let error = refuse_start(root, &RealProcs, &never).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("a drain is already running (pid {}", live.id())),
            "{error}"
        );
        let own_text = already_running(&first, root);
        assert_eq!(error.to_string(), own_text, "one text for both refusals");

        // A file that names this very process is also refused: the starting command is never the drain.
        write_record(root, &record_of(own, BUILD)).unwrap();
        let error = refuse_start(root, &RealProcs, &never).unwrap_err();
        assert!(
            error.to_string().contains("a drain is already running"),
            "{error}"
        );
        // The drain itself still takes that file over (its own rebuild).
        guarded(root, &RealProcs, BUILD, &|| None, || Ok(())).unwrap();

        // A stale build is refused first, with the drain's own text, and nothing is written.
        std::fs::remove_file(pid_file(root)).ok();
        let stale = || Some("older than the landed code".to_string());
        let error = refuse_start(root, &RealProcs, &stale).unwrap_err();
        assert_eq!(
            error.to_string(),
            "refusing to start the drain, so nothing was dispatched: older than the landed code"
        );
        assert!(!pid_file(root).exists() && !stop_file(root).exists());
        let guarded_error = guarded(root, &RealProcs, BUILD, &stale, || Ok(())).unwrap_err();
        assert_eq!(guarded_error.to_string(), error.to_string());
    }

    #[test]
    fn worker_end_code_reads_the_last_end_line_of_the_workers_own_run() {
        let start = |pid: u32| format!("{}{pid}, session {pid}", athena_core::state::WORKER_START);
        let end = |code: u8| format!("{}{code}", athena_core::state::WORKER_END);
        // No start line for the pid, or no end line after it.
        assert_eq!(worker_end_code("", 7), None);
        assert_eq!(worker_end_code(&format!("{}\n", end(0)), 7), None);
        assert_eq!(worker_end_code(&format!("{}\nreport\n", start(7)), 7), None);
        // The pid's own end line.
        assert_eq!(
            worker_end_code(&format!("{}\nreport\n{}\n", start(7), end(2)), 7),
            Some(2)
        );
        // Another pid's lines are not read.
        let text = format!("{}\n{}\n{}\n", start(7), end(1), start(8));
        assert_eq!(worker_end_code(&text, 8), None);
        assert_eq!(worker_end_code(&text, 7), Some(1));
        // A reused pid: the last run of the pid counts; an older run's end line does not.
        let text = format!("{}\n{}\n{}\nreport\n", start(7), end(1), start(7));
        assert_eq!(worker_end_code(&text, 7), None);
        let text = format!("{}\n{}\n{}\n{}\n", start(7), end(1), start(7), end(0));
        assert_eq!(worker_end_code(&text, 7), Some(0));
        // Pids that share a prefix are told apart.
        assert_eq!(
            worker_end_code(&format!("{}\n{}\n", start(70), end(0)), 7),
            None
        );
    }

    #[test]
    fn log_since_cuts_off_what_an_earlier_run_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("drain.log");
        assert_eq!((log_len(&log), log_since(&log, 0)), (0, String::new()));
        let old = "old run\nathena worker: ended, exit code 1\n";
        std::fs::write(&log, old).unwrap();
        let offset = log_len(&log);
        assert_eq!(offset, old.len() as u64);
        assert_eq!(log_since(&log, offset), "");
        let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
        std::io::Write::write_all(&mut file, b"new run\n").unwrap();
        assert_eq!(log_since(&log, offset), "new run\n");
        assert!(log_since(&log, 0).starts_with("old run"));
        assert_eq!(
            log_since(&log, 10_000),
            "",
            "an offset past the end is empty"
        );
        assert_eq!(last_lines("a\nb\nc\n", 2), "b\nc");
    }

    #[test]
    fn wait_for_start_sees_the_pid_file_the_exit_and_the_slow_start() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        // Running: the file names the live process.
        let live = sleeper("athena drain");
        let record = record_of(live.id(), BUILD);
        write_record(root, &record).unwrap();
        assert_eq!(
            wait_for_start(root, &RealProcs, live.id(), &quick(None)),
            Ok(record)
        );

        // Too slow: alive, but the file names no one.
        std::fs::remove_file(pid_file(root)).unwrap();
        let short = StopWait {
            start: Duration::from_millis(100),
            ..quick(None)
        };
        assert_eq!(
            wait_for_start(root, &RealProcs, live.id(), &short),
            Err(NotStarted::TooSlow(Duration::from_millis(100)))
        );

        // Exited: the process is gone and the file names no one.
        let mut gone = sleeper("athena drain");
        let pid = gone.id();
        gone.0.kill().unwrap();
        gone.0.wait().unwrap();
        assert_eq!(
            wait_for_start(root, &RealProcs, pid, &quick(None)),
            Err(NotStarted::Exited)
        );
    }

    /// The `Lifecycle` of the restart tests: it logs each step to a file that the old drain's script also
    /// writes to, so the order of events across processes is the order in the file.
    struct Rec {
        root: PathBuf,
        rebuilds: RefCell<VecDeque<Result<Rebuild, String>>>,
        /// The count of the checkout that the installed binary was built from.
        built: std::cell::Cell<usize>,
        /// The spawned drain exits at once instead of taking the pid file.
        exits_at_once: bool,
        children: RefCell<Vec<Reaped>>,
    }

    impl Rec {
        fn new(root: &Path, rebuilds: Vec<Result<Rebuild, String>>) -> Rec {
            Rec {
                root: root.to_path_buf(),
                rebuilds: RefCell::new(rebuilds.into()),
                built: std::cell::Cell::new(0),
                exits_at_once: false,
                children: RefCell::new(Vec::new()),
            }
        }
        fn event(&self, what: &str) {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.root.join("events"))
                .unwrap();
            writeln!(file, "{what}").unwrap();
        }
        fn events(&self) -> Vec<String> {
            std::fs::read_to_string(self.root.join("events"))
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect()
        }
        /// The checkout moved on when the old drain landed something as it ended.
        fn head(&self) -> usize {
            usize::from(self.root.join("landed").exists())
        }
    }

    impl Lifecycle for Rec {
        fn state_root(&self) -> &Path {
            &self.root
        }
        fn procs(&self) -> &dyn Procs {
            &RealProcs
        }
        fn rebuild(&self) -> Result<Rebuild, String> {
            self.event("rebuild");
            let result = self
                .rebuilds
                .borrow_mut()
                .pop_front()
                .expect("a scripted rebuild");
            if result.is_ok() {
                self.built.set(self.head());
            }
            result
        }
        fn installed_stale(&self) -> Option<String> {
            (self.built.get() < self.head())
                .then(|| "stale build: the installed binary is behind the checkout".to_string())
        }
        fn spawn(&self) -> Result<Spawned, String> {
            self.event("spawn");
            let log = log_file(&self.root);
            if self.exits_at_once {
                std::fs::write(&log, "refusing to start the drain: boom\n").unwrap();
                let child = Reaped(std::process::Command::new("true").spawn().unwrap());
                let pid = child.id();
                self.children.borrow_mut().push(child);
                return Ok(Spawned { pid, log });
            }
            let child = sleeper("athena drain --budget 5");
            let pid = child.id();
            write_record(&self.root, &record_of(pid, BUILD)).unwrap();
            self.children.borrow_mut().push(child);
            Ok(Spawned { pid, log })
        }
    }

    /// An old drain that leaves when the stop file appears, writing `old exited` first and, when `lands`,
    /// moving the checkout on as its last act.
    fn old_drain(root: &Path, lands: bool) -> Reaped {
        use std::os::unix::process::CommandExt;
        let script = r#"while [ ! -e "$1" ]; do sleep 0.05; done; echo 'old exited' >> "$2"; if [ "$3" = land ]; then : > "$4"; fi"#;
        let child = Reaped(
            std::process::Command::new("sh")
                .arg0("athena drain --budget 5")
                .args(["-c", script, "sh"])
                .arg(stop_file(root))
                .arg(root.join("events"))
                .arg(if lands { "land" } else { "no" })
                .arg(root.join("landed"))
                .spawn()
                .unwrap(),
        );
        write_record(
            root,
            &record_of(child.id(), "athena 0.0.0 (commit 111111111111)"),
        )
        .unwrap();
        child
    }

    fn installed() -> Result<Rebuild, String> {
        Ok(Rebuild::Installed)
    }

    #[test]
    fn restart_rebuilds_then_waits_for_the_old_drain_then_starts_and_names_the_build() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let old = old_drain(root, false);
        let life = Rec::new(root, vec![installed()]);
        let ui = Kept::default();
        let outcome = restart(&life, &quick(Some(Duration::from_secs(20))), &ui).unwrap();
        assert_eq!(life.events(), ["rebuild", "old exited", "spawn"]);
        let RestartOutcome::Started(report) = outcome else {
            panic!("expected a started drain: {outcome:?}");
        };
        assert_eq!(report.old.as_ref().map(|o| o.pid), Some(old.id()));
        assert_eq!(report.new.build, BUILD);
        assert_eq!(
            Some(report.new.pid),
            life.children.borrow().first().map(Reaped::id)
        );
        let text = crate::display::drain_restart(&RestartOutcome::Started(report));
        assert!(text.contains(BUILD), "{text}");
        assert!(!ui.0.lock().unwrap().is_empty(), "progress is told");
    }

    #[test]
    fn restart_with_a_failed_rebuild_starts_nothing_and_leaves_the_old_drain_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut old = old_drain(root, false);
        let life = Rec::new(root, vec![Err("setup.sh failed: boom".into())]);
        let error = format!("{:#}", restart(&life, &quick(None), &Quiet).unwrap_err());
        assert!(
            error.contains("boom") && error.contains("left alone"),
            "{error}"
        );
        assert_eq!(life.events(), ["rebuild"]);
        assert!(!stop_file(root).exists(), "no stop was asked for");
        assert!(
            old.0.try_wait().unwrap().is_none(),
            "the old drain still runs"
        );
        assert!(life.children.borrow().is_empty(), "nothing was spawned");
    }

    #[test]
    fn restart_builds_again_when_the_old_drain_landed_before_it_exited() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let _old = old_drain(root, true);
        let life = Rec::new(root, vec![installed(), installed()]);
        let outcome = restart(&life, &quick(Some(Duration::from_secs(20))), &Quiet).unwrap();
        assert!(matches!(outcome, RestartOutcome::Started(_)));
        assert_eq!(life.events(), ["rebuild", "old exited", "rebuild", "spawn"]);
    }

    #[test]
    fn restart_starts_nothing_when_the_second_rebuild_fails() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let _old = old_drain(root, true);
        let life = Rec::new(root, vec![installed(), Err("second build broke".into())]);
        let error = format!(
            "{:#}",
            restart(&life, &quick(Some(Duration::from_secs(20))), &Quiet).unwrap_err()
        );
        assert!(error.contains("second build broke"), "{error}");
        assert!(
            error.contains("no drain is running") && error.contains("./setup.sh"),
            "{error}"
        );
        assert_eq!(life.events(), ["rebuild", "old exited", "rebuild"]);
        assert!(life.children.borrow().is_empty());
    }

    #[test]
    fn restart_that_times_out_says_the_stop_is_asked_for_and_starts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let busy = sleeper("athena drain --budget 5");
        write_record(root, &record_of(busy.id(), BUILD)).unwrap();
        let life = Rec::new(root, vec![installed()]);
        let outcome = restart(&life, &quick(Some(Duration::from_millis(200))), &Quiet).unwrap();
        let RestartOutcome::StillStopping(old, _) = &outcome else {
            panic!("expected a timeout: {outcome:?}");
        };
        assert_eq!(old.pid, busy.id());
        let text = crate::display::drain_restart(&outcome);
        assert!(
            text.contains("still asked for") && text.contains("no new drain was started"),
            "{text}"
        );
        assert!(text.contains("athena drain-restart"), "{text}");
        assert!(stop_file(root).exists(), "the stop stays asked for");
        assert_eq!(life.events(), ["rebuild"], "no second rebuild and no spawn");
    }

    #[test]
    fn restart_with_no_pid_file_says_an_older_drain_cannot_be_seen_and_writes_no_stop_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let life = Rec::new(root, vec![installed()]);
        let ui = Kept::default();
        let outcome = restart(&life, &quick(None), &ui).unwrap();
        let RestartOutcome::Started(report) = outcome else {
            panic!("expected a started drain: {outcome:?}");
        };
        assert!(report.old.is_none());
        assert_eq!(life.events(), ["rebuild", "spawn"]);
        assert!(!stop_file(root).exists());
        let lines = ui.0.lock().unwrap().join("\n");
        assert!(lines.contains("before the pid file existed"), "{lines}");
    }

    #[test]
    fn restart_names_the_log_when_the_new_drain_exits_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut life = Rec::new(root, vec![installed()]);
        life.exits_at_once = true;
        let error = format!("{:#}", restart(&life, &quick(None), &Quiet).unwrap_err());
        assert!(error.contains("drain.log"), "{error}");
        assert!(
            error.contains("refusing to start the drain: boom"),
            "{error}"
        );
        assert!(error.contains("no drain is running"), "{error}");
    }
}

/// The in-flight table file: what a missing, a good and a bad file give, and how rows change.
/// The drain's choice for a verified job that went stale: the scripted steps answer what a run, a read and
/// `stale_changes` would, and the overlap rule ([`stale_paths`]), the attempts and the hold are the real code.
/// The core half (that a retry merges the kept candidate and lands it after its own checks and verifier) is
/// tested apart, in `athena_core::run`'s `stale_carry_tests`; no test here joins the two.
#[cfg(test)]
mod stale_carry_tests {
    use super::*;
    use athena_core::Quiet;
    use std::cell::{Cell, RefCell};

    /// Steps with one queued item `j1`. Its reads give `job-a` and, for a retry, `job-b`; its runs give the
    /// canned outcomes in order; it logs the calls that matter.
    struct Scripted {
        calls: RefCell<Vec<String>>,
        outcomes: RefCell<VecDeque<OutcomeState>>,
        stale: Option<StaleChanges>,
        /// Answers `held` for the item once a run has been made: the line has an attempt that did not land.
        held_after_a_run: bool,
        ran: Cell<bool>,
    }

    impl Scripted {
        fn new(outcomes: &[OutcomeState], stale: Option<(&[&str], &[&str])>) -> Scripted {
            let own = |paths: &[&str]| paths.iter().map(|p| p.to_string()).collect();
            Scripted {
                calls: RefCell::new(Vec::new()),
                outcomes: RefCell::new(outcomes.iter().copied().collect()),
                stale: stale.map(|(candidate, main)| StaleChanges {
                    candidate: own(candidate),
                    main: own(main),
                }),
                held_after_a_run: false,
                ran: Cell::new(false),
            }
        }

        fn log(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }

        fn count(&self, prefix: &str) -> usize {
            self.calls
                .borrow()
                .iter()
                .filter(|c| c.starts_with(prefix))
                .count()
        }
    }

    impl Steps for Scripted {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: vec![Item::queued("j1", "t")],
                ..QueueView::default()
            })
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, what: ReadOf<'_>) -> Read {
            self.calls.borrow_mut().push(format!("read {what:?}"));
            let job = match what {
                ReadOf::Queued(_) => "job-a",
                ReadOf::Retry(_) => "job-b",
            };
            Read {
                job: Some(job.into()),
                cost: 0.1,
                runnable: true,
                error: None,
                held: false,
            }
        }
        fn run(&self, job: &str) -> Run {
            self.calls.borrow_mut().push(format!("run {job}"));
            self.ran.set(true);
            Run {
                outcome: self.outcomes.borrow_mut().pop_front(),
                cost: 0.1,
                ..Run::default()
            }
        }
        fn land(&self, job: &str) -> Landing {
            self.calls.borrow_mut().push(format!("land {job}"));
            Landing::Landed {
                changed: vec!["src/a.rs".into()],
            }
        }
        fn stale_changes(&self, job: &str) -> Option<StaleChanges> {
            self.calls.borrow_mut().push(format!("stale_changes {job}"));
            self.stale.clone()
        }
        fn held(&self, jobs: &[String]) -> Vec<(String, String)> {
            if self.held_after_a_run && self.ran.get() {
                jobs.iter()
                    .map(|j| (j.clone(), "two attempts did not land".to_string()))
                    .collect()
            } else {
                Vec::new()
            }
        }
        fn check_page(&self) -> Check {
            Check::pass("scripted")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn rate(&self) -> Rate {
            Rate {
                rating: Some(3),
                cost: 0.0,
                error: None,
            }
        }
    }

    fn limits() -> Limits {
        Limits {
            budget_usd: 20.0,
            target_rating: 4,
            max_jobs: 10,
        }
    }

    fn outcomes_of(report: &Report) -> Vec<&str> {
        report.jobs.iter().map(|j| j.outcome.as_str()).collect()
    }

    #[test]
    fn a_stale_job_on_disjoint_landings_is_carried_and_lands() {
        // The job changed src/a.rs; the branch changed src/b.rs: nothing overlaps.
        let steps = Scripted::new(
            &[OutcomeState::Stale, OutcomeState::Landed],
            Some((&["src/a.rs"], &["src/b.rs"])),
        );
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(
            steps.log(),
            [
                "read Queued(\"j1\")",
                "run job-a",
                "stale_changes job-a",
                "read Retry(\"job-a\")",
                "run job-b",
                "land job-b",
            ]
        );
        assert_eq!(outcomes_of(&report), ["stale", "passed"]);
        assert_eq!(report.landed, 1);
        let notes: Vec<&String> = report
            .notes
            .iter()
            .filter(|n| n.starts_with("job-a went stale"))
            .collect();
        assert_eq!(notes.len(), 1, "{:?}", report.notes);
        assert!(
            notes[0].contains("no governed file changed on the branch overlaps its files")
                && notes[0].contains("carrying its candidate onto the new tip"),
            "{}",
            notes[0]
        );
    }

    #[test]
    fn a_stale_job_whose_paths_overlap_the_branch_gets_exactly_one_retry_and_lands_nothing() {
        // The branch changed src/a.rs, which the job changed too (and docs/x.md, which it did not touch).
        // The retry is stale again, so the item ends: no third attempt, nothing landed. The hold answers
        // yes once a run was made, so the carry also shows that it skips that check once.
        let mut steps = Scripted::new(
            &[OutcomeState::Stale, OutcomeState::Stale],
            Some((&["src/a.rs"], &["src/a.rs", "docs/x.md"])),
        );
        steps.held_after_a_run = true;
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(
            steps.log(),
            [
                "read Queued(\"j1\")",
                "run job-a",
                "stale_changes job-a",
                "read Retry(\"job-a\")",
                "run job-b",
            ]
        );
        assert_eq!(steps.count("read Retry"), 1, "exactly one retry");
        assert_eq!(steps.count("stale_changes"), 1, "the second stale ends it");
        assert_eq!(steps.count("land"), 0, "nothing landed");
        assert_eq!(outcomes_of(&report), ["stale", "stale"]);
        assert_eq!(report.landed, 0);
        let note = report
            .notes
            .iter()
            .find(|n| n.starts_with("job-a went stale"))
            .unwrap_or_else(|| panic!("{:?}", report.notes));
        assert!(
            note.contains("src/a.rs changed on the branch and overlap its files")
                && !note.contains("docs/x.md")
                && note.contains("git's merge decides whether a producer runs"),
            "{note}"
        );
    }

    #[test]
    fn a_held_line_still_gets_the_one_carry_and_a_second_failure_ends_the_item() {
        let mut steps = Scripted::new(
            &[OutcomeState::Stale, OutcomeState::Failed],
            Some((&["src/a.rs"], &["src/b.rs"])),
        );
        steps.held_after_a_run = true;
        let report = drain(&steps, limits(), &Quiet).unwrap();
        // The hold would have ended the item before its retry read had the carry not skipped that check once.
        assert_eq!(steps.count("read Retry"), 1, "{:?}", steps.log());
        assert_eq!(steps.count("run"), 2);
        assert_eq!(steps.count("land"), 0);
        assert_eq!(outcomes_of(&report), ["stale", "failed"]);
        // The second failure is judged by the hold as before: the item is passed over as awaiting.
        assert_eq!(report.queued.len(), 1);
    }

    #[test]
    fn a_stale_job_with_nothing_to_carry_keeps_todays_second_attempt() {
        let steps = Scripted::new(&[OutcomeState::Stale, OutcomeState::Stale], None);
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(
            steps.log(),
            [
                "read Queued(\"j1\")",
                "run job-a",
                "stale_changes job-a",
                "run job-a",
            ],
            "one read, two runs of the same job, no retry read"
        );
        assert_eq!(outcomes_of(&report), ["stale", "stale"]);
        assert!(
            !report.notes.iter().any(|n| n.contains("went stale")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_drain_that_never_sees_a_stale_job_asks_for_no_stale_changes_and_logs_as_before() {
        let steps = Scripted::new(
            &[OutcomeState::Failed, OutcomeState::Landed],
            Some((&["src/a.rs"], &["src/b.rs"])),
        );
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(
            steps.log(),
            [
                "read Queued(\"j1\")",
                "run job-a",
                "read Retry(\"job-a\")",
                "run job-b",
                "land job-b",
            ]
        );
        assert_eq!(steps.count("stale_changes"), 0);
        assert_eq!(outcomes_of(&report), ["failed", "passed"]);
        assert!(!report.notes.iter().any(|n| n.contains("went stale")));
    }

    #[test]
    fn a_candidate_of_only_shared_files_is_noted_as_scope_unknown() {
        // Only shared append-only files: no path can be called overlapping or disjoint, so the note says so
        // and does not name src/b.rs as an overlap.
        let steps = Scripted::new(
            &[OutcomeState::Stale, OutcomeState::Landed],
            Some((&["CHANGELOG.md", "docs/decisions.md"], &["src/b.rs"])),
        );
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(steps.count("read Retry"), 1);
        let note = report
            .notes
            .iter()
            .find(|n| n.starts_with("job-a went stale"))
            .unwrap_or_else(|| panic!("{:?}", report.notes));
        assert!(
            note.contains("its scope is unknown") && !note.contains("src/b.rs"),
            "{note}"
        );
    }

    #[test]
    fn real_steps_report_no_stale_changes_for_a_job_that_is_not_stale() {
        let dir = tempfile::tempdir().unwrap();
        let git = athena_git::Git::at(dir.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        for (key, value) in [
            ("user.name", "Test User"),
            ("user.email", "noreply@example.com"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            git.run(["config", key, value]).unwrap();
        }
        std::fs::write(dir.path().join("README.md"), "# Demo\n").unwrap();
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "Start"]).unwrap();
        let state = tempfile::tempdir().unwrap();
        let athena = athena_core::test_support::make_athena(
            &git,
            state.path(),
            Vec::new(),
            Box::new(|_| unreachable!("nothing is read or run")),
        );
        let steps = RealSteps::live(&athena, &Quiet);
        // A job id no record names, and a job id that is no id at all: neither is stale.
        assert!(steps.stale_changes("20261216-100000-abcd").is_none());
        assert!(steps.stale_changes("not-a-job").is_none());
    }
}

#[cfg(test)]
mod in_flight_tests {
    use super::*;

    fn row(job: &str, stage: Stage) -> InFlightRow {
        InFlightRow {
            job: job.into(),
            stage,
            worktree: PathBuf::from(format!("/state/jobs/{job}/work")),
        }
    }

    #[test]
    fn a_missing_file_is_an_empty_table_and_stays_missing() {
        let dir = tempfile::tempdir().unwrap();
        let table = InFlight::at(dir.path());
        assert_eq!(table.read(), InFlightRead::default());
        assert!(!table.path().exists());
    }

    #[test]
    fn a_set_row_is_replaced_by_the_next_set_for_the_same_job() {
        let dir = tempfile::tempdir().unwrap();
        let table = InFlight::at(dir.path());
        table.set(row("a", Stage::Producer)).unwrap();
        table.set(row("b", Stage::Checks)).unwrap();
        table.set(row("a", Stage::Verifier)).unwrap();
        let rows = table.read().rows;
        assert_eq!(rows.len(), 2);
        assert!(rows.contains(&row("a", Stage::Verifier)));
        assert!(rows.contains(&row("b", Stage::Checks)));
        // The file holds the job, the stage as a word and the worktree.
        let text = std::fs::read_to_string(table.path()).unwrap();
        assert!(text.contains("\"stage\": \"verifier\"") && text.contains("\"worktree\""));
    }

    #[test]
    fn a_moved_row_keeps_its_stage_and_takes_the_new_job_and_worktree() {
        let dir = tempfile::tempdir().unwrap();
        let table = InFlight::at(dir.path());
        table.set(row("old", Stage::Verifier)).unwrap();
        table.set(row("other", Stage::Producer)).unwrap();
        table
            .move_row("old", "new", PathBuf::from("/state/jobs/new/work"))
            .unwrap();
        let rows = table.read().rows;
        assert!(rows.contains(&InFlightRow {
            job: "new".into(),
            stage: Stage::Verifier,
            worktree: PathBuf::from("/state/jobs/new/work"),
        }));
        assert!(rows.contains(&row("other", Stage::Producer)));
        assert_eq!(rows.len(), 2);
        // Moving a job that has no row changes nothing.
        table.move_row("absent", "x", PathBuf::from("/x")).unwrap();
        assert_eq!(table.read().rows.len(), 2);
    }

    #[test]
    fn removing_the_last_row_removes_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let table = InFlight::at(dir.path());
        table.set(row("a", Stage::Landing)).unwrap();
        table.remove("b").unwrap();
        assert_eq!(table.read().rows.len(), 1);
        table.remove("a").unwrap();
        assert!(table.read().rows.is_empty());
        assert!(!table.path().exists());
        // Removing from a missing file is not an error.
        table.remove("a").unwrap();
    }

    #[test]
    fn a_file_that_is_not_a_table_is_moved_aside_and_reported_once() {
        let dir = tempfile::tempdir().unwrap();
        let table = InFlight::at(dir.path());
        std::fs::write(table.path(), "[{\"job\": 1}").unwrap();
        let found = table.read();
        assert!(found.rows.is_empty());
        let why = found.corrupt.expect("a corrupt note");
        assert!(why.contains("in-flight.json.corrupt"), "{why}");
        assert!(!table.path().exists());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("in-flight.json.corrupt")).unwrap(),
            "[{\"job\": 1}"
        );
        // The next read finds an empty table, and a write starts a fresh one.
        assert_eq!(table.read(), InFlightRead::default());
        table.set(row("a", Stage::Producer)).unwrap();
        assert_eq!(table.read().rows, [row("a", Stage::Producer)]);
    }

    #[test]
    fn a_write_into_a_bad_file_keeps_the_bad_file_aside_and_writes_the_row() {
        let dir = tempfile::tempdir().unwrap();
        let table = InFlight::at(dir.path());
        std::fs::write(table.path(), "garbage").unwrap();
        table.set(row("a", Stage::Checks)).unwrap();
        assert_eq!(table.read().rows, [row("a", Stage::Checks)]);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("in-flight.json.corrupt")).unwrap(),
            "garbage"
        );
    }
}

/// Read-ahead and the stale-reading re-check, driven through the real entry points ([`drain_concurrent`] and
/// [`drain`]) with a fake [`Steps`] that only logs calls and supplies data. The pump, the window, the claim and
/// the order of the drain's calls are the production code. The tests assert on the order of the log, which the
/// dependency chain and the window force, and not on elapsed time; the fake's waits are capped, so a missing
/// behavior fails an assertion instead of hanging.
#[cfg(test)]
mod read_ahead_tests {
    use super::*;
    use athena_core::Quiet;
    use athena_data::roles::Ladder;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    fn own(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn entry(id: &str, touches: &[&str], deps: &[&str]) -> PlanEntry {
        PlanEntry {
            goal: format!("goal of {id}"),
            rung: Some(Ladder::Implementation),
            acceptance: vec![format!("{id} works")],
            depends_on: own(deps),
            touches: own(touches),
            ..PlanEntry::bare(id, &format!("title of {id}"))
        }
    }

    fn limits(budget: f64) -> Limits {
        Limits {
            budget_usd: budget,
            target_rating: 4,
            max_jobs: 20,
        }
    }

    /// Steps that log every call. Reading costs 0.1, a run 0.3, a plan made ahead 0.2.
    struct World {
        log: Mutex<Vec<String>>,
        /// Each item with the paths its plan says it touches and what it depends on, oldest first.
        items: Vec<(String, Vec<String>, Vec<String>)>,
        window: u32,
        /// Items whose `plan_ahead` says they are hard and were planned.
        hard: Vec<String>,
        /// What a landing of a job changed; by default its own source file and the changelog.
        landed: BTreeMap<String, Vec<String>>,
        /// The job a reading names, when it is not the item.
        named: BTreeMap<String, String>,
        /// `run(job)` waits (at most 5 s) until these log entries exist, then keeps running for 200 ms.
        gate: BTreeMap<String, Vec<String>>,
        recheck_holds: bool,
        /// Items whose reading comes back not runnable, with an error, however often it is made.
        refuses: BTreeSet<String>,
        /// How long a refused reading takes, in milliseconds, so its cap is held while others start.
        refusal_ms: u64,
        stop_after: Option<String>,
        /// The priority an item's plan entry carries; normal for items not listed.
        priorities: BTreeMap<String, athena_core::plan::Priority>,
        /// Jobs whose landing is a merge the host holds until checks finish.
        waiting: BTreeSet<String>,
        /// Jobs whose land step ends with this pull request state and checks, as `land_pr` reports them once
        /// its poll is over. The landing is what the production [`landing_from_report`] makes of that report.
        reports: BTreeMap<String, (LinkState, Option<Checks>)>,
        reads: AtomicUsize,
        ended: AtomicUsize,
        /// The most readings made but not yet through a run, seen when a read started.
        widest: AtomicUsize,
        /// Items added to the queue while the drain runs.
        arrivals: Vec<Arrival>,
    }

    /// An item that appears in the queue once the log holds the entry `after`.
    struct Arrival {
        after: String,
        id: String,
        touches: Vec<String>,
        priority: athena_core::plan::Priority,
    }

    impl World {
        fn new(window: u32, items: &[(&str, &[&str], &[&str])]) -> World {
            World {
                log: Mutex::new(Vec::new()),
                items: items
                    .iter()
                    .map(|(id, touches, deps)| (id.to_string(), own(touches), own(deps)))
                    .collect(),
                window,
                hard: Vec::new(),
                landed: BTreeMap::new(),
                named: BTreeMap::new(),
                gate: BTreeMap::new(),
                recheck_holds: true,
                refuses: BTreeSet::new(),
                refusal_ms: 0,
                stop_after: None,
                priorities: BTreeMap::new(),
                waiting: BTreeSet::new(),
                reports: BTreeMap::new(),
                reads: AtomicUsize::new(0),
                ended: AtomicUsize::new(0),
                widest: AtomicUsize::new(0),
                arrivals: Vec::new(),
            }
        }

        /// Item `id` is added to the queue once the log holds `after`; its plan entry touches `touches`.
        fn arriving(
            mut self,
            after: &str,
            id: &str,
            touches: &[&str],
            priority: athena_core::plan::Priority,
        ) -> World {
            self.arrivals.push(Arrival {
                after: after.into(),
                id: id.into(),
                touches: own(touches),
                priority,
            });
            self
        }

        /// The plan entry of `id` carries this priority.
        fn with_priority(mut self, id: &str, priority: athena_core::plan::Priority) -> World {
            self.priorities.insert(id.into(), priority);
            self
        }

        /// The items the drain started, in the order it started them.
        fn started(&self) -> Vec<String> {
            self.entries()
                .iter()
                .filter_map(|e| e.strip_prefix("start "))
                .map(String::from)
                .collect()
        }

        fn waits(mut self, job: &str) -> World {
            self.waiting.insert(job.into());
            self
        }

        /// Every reading of `item` is refused: not runnable, with an error.
        fn refusing(mut self, item: &str) -> World {
            self.refuses.insert(item.into());
            self
        }

        /// Every refused reading takes this many milliseconds.
        fn refusal_takes(mut self, ms: u64) -> World {
            self.refusal_ms = ms;
            self
        }

        /// The job's single land call ends with a pull request in `state` whose checks read `checks`.
        fn ends_with(mut self, job: &str, state: LinkState, checks: Checks) -> World {
            self.reports.insert(job.into(), (state, Some(checks)));
            self
        }

        /// a, then b, then c, each touching only its own file and the changelog.
        fn chain(window: u32) -> World {
            World::new(
                window,
                &[
                    ("a", &["src/a.rs", "CHANGELOG.md"], &[]),
                    ("b", &["src/b.rs", "CHANGELOG.md"], &["a"]),
                    ("c", &["src/c.rs", "CHANGELOG.md"], &["b"]),
                ],
            )
        }

        fn gate(mut self, job: &str, until: &[&str]) -> World {
            self.gate.insert(job.into(), own(until));
            self
        }

        fn hard(mut self, item: &str) -> World {
            self.hard.push(item.into());
            self
        }

        fn lands(mut self, job: &str, changed: &[&str]) -> World {
            self.landed.insert(job.into(), own(changed));
            self
        }

        fn names(mut self, item: &str, job: &str) -> World {
            self.named.insert(item.into(), job.into());
            self
        }

        fn log(&self, entry: String) {
            self.log.lock().unwrap().push(entry);
        }

        fn entries(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }

        fn logged(&self, entry: &str) -> bool {
            self.log.lock().unwrap().iter().any(|e| e == entry)
        }

        fn count(&self, entry: &str) -> usize {
            self.entries().iter().filter(|e| *e == entry).count()
        }

        /// The place of `entry` in the log; fails the test when it was never logged.
        fn at(&self, entry: &str) -> usize {
            self.entries()
                .iter()
                .position(|e| e == entry)
                .unwrap_or_else(|| panic!("{entry:?} was never logged: {:?}", self.entries()))
        }
    }

    impl Steps for World {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            // An item added while the drain runs is in the queue from the log entry it waits for.
            let arrived: Vec<&Arrival> = self
                .arrivals
                .iter()
                .filter(|a| self.logged(&a.after))
                .collect();
            let mut items: Vec<Item> = self
                .items
                .iter()
                .map(|(id, _, _)| Item::queued(id, "t"))
                .collect();
            items.extend(arrived.iter().map(|a| Item::queued(&a.id, "t")));
            let mut plan: Vec<PlanEntry> = self
                .items
                .iter()
                .map(|(id, touches, deps)| PlanEntry {
                    touches: touches.clone(),
                    depends_on: deps.clone(),
                    priority: self.priorities.get(id).copied().unwrap_or_default(),
                    ..entry(id, &[], &[])
                })
                .collect();
            plan.extend(arrived.iter().map(|a| PlanEntry {
                touches: a.touches.clone(),
                priority: a.priority,
                ..entry(&a.id, &[], &[])
            }));
            Ok(QueueView {
                items,
                plan,
                ..QueueView::default()
            })
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn read(&self, what: ReadOf<'_>) -> Read {
            let ReadOf::Queued(item) = what else {
                panic!("only a first reading is expected, got {what:?}");
            };
            self.log(format!("read {item}"));
            let made = self.reads.fetch_add(1, Ordering::SeqCst) + 1;
            let open = made.saturating_sub(self.ended.load(Ordering::SeqCst));
            self.widest.fetch_max(open, Ordering::SeqCst);
            if self.refuses.contains(item) {
                std::thread::sleep(Duration::from_millis(self.refusal_ms));
                return Read {
                    job: None,
                    cost: 0.1,
                    runnable: false,
                    error: Some(format!("{item} cannot be read")),
                    held: false,
                };
            }
            Read {
                job: Some(
                    self.named
                        .get(item)
                        .map_or(item, String::as_str)
                        .to_string(),
                ),
                cost: 0.1,
                runnable: true,
                error: None,
                held: false,
            }
        }
        fn run(&self, job: &str) -> Run {
            self.log(format!("start {job}"));
            if let Some(until) = self.gate.get(job) {
                let give_up = Instant::now() + Duration::from_secs(5);
                while !until.iter().all(|e| self.logged(e)) && Instant::now() < give_up {
                    std::thread::sleep(Duration::from_millis(5));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            self.log(format!("end {job}"));
            self.ended.fetch_add(1, Ordering::SeqCst);
            Run {
                outcome: Some(OutcomeState::Landed),
                cost: 0.3,
                ..Run::default()
            }
        }
        fn land(&self, job: &str) -> Landing {
            self.log(format!("land {job}"));
            if self.waiting.contains(job) {
                return Landing::Waiting("the host holds the merge until checks finish".into());
            }
            let landing = match self.reports.get(job) {
                Some((state, checks)) => landing_from_report(Ok(PrReport {
                    link: athena_core::pr::PrLink {
                        pr_number: 7,
                        host: "github.com".into(),
                        repository: "example/project".into(),
                        head: "abc".into(),
                        job: job.into(),
                        state: *state,
                        merged_commit: (*state == LinkState::Landed).then(|| "def".into()),
                        base_jobs: Vec::new(),
                    },
                    checks: *checks,
                    merge_requested: *state == LinkState::Landed,
                    reruns: 0,
                    failing_test: None,
                    warnings: Vec::new(),
                })),
                None => Landing::Landed {
                    changed: Vec::new(),
                },
            };
            match landing {
                // As `RealSteps::land` does, take the paths from the job's record, here the scripted ones.
                Landing::Landed { .. } => {
                    Landing::Landed {
                        changed: self.landed.get(job).cloned().unwrap_or_else(|| {
                            vec![format!("src/{job}.rs"), "CHANGELOG.md".into()]
                        }),
                    }
                }
                other => other,
            }
        }
        fn rate(&self) -> Rate {
            Rate {
                rating: Some(1),
                ..Rate::default()
            }
        }
        fn check_page(&self) -> Check {
            Check::pass("fake")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn stop_requested(&self) -> bool {
            self.stop_after
                .as_ref()
                .is_some_and(|job| self.logged(&format!("end {job}")))
        }
        fn read_ahead(&self) -> u32 {
            self.window
        }
        fn plan_cap(&self) -> f64 {
            0.2
        }
        fn plan_ahead(&self, item: &str) -> Option<Planned> {
            self.log(format!("plan_ahead {item}"));
            self.hard.iter().any(|h| h == item).then(|| {
                self.log(format!("plan {item}"));
                Planned {
                    cost: 0.2,
                    error: None,
                }
            })
        }
        fn recheck(&self, item: &str, changed: &[String]) -> bool {
            self.log(format!("recheck {item} [{}]", changed.join(",")));
            self.recheck_holds
        }
        fn reread(&self, item: &str) -> Read {
            self.log(format!("reread {item}"));
            Read {
                job: Some(format!("{item}-fresh")),
                cost: 0.1,
                runnable: true,
                error: None,
                held: false,
            }
        }
    }

    fn concurrent(world: &World, bound: u32) -> Report {
        drain_concurrent(world, limits(20.0), &Quiet, bound).unwrap()
    }

    #[test]
    fn with_one_job_at_a_time_an_urgent_item_starts_before_an_older_disjoint_normal_one() {
        use athena_core::plan::Priority;
        // n is older and normal; u is newer and urgent; they touch different files and depend on nothing.
        let world = World::new(0, &[("n", &["src/n.rs"], &[]), ("u", &["src/u.rs"], &[])])
            .with_priority("u", Priority::Urgent);
        let report = concurrent(&world, 1);
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", report.jobs);
        assert_eq!(world.started(), ["u", "n"], "{:?}", world.entries());
        assert_eq!(report.plan_groups.concat(), ["u", "n"]);
    }

    #[test]
    fn with_one_job_at_a_time_drain_dispatches_exactly_in_plan_order_when_groups_form() {
        use athena_core::plan::Priority;
        // The shape of the 2026-10-27 drain: u1 and u2 clash on one file, normal n is what urgent u4 needs,
        // u3 is urgent. Grouping by waves started n and u3 before u2; the plan order is u1, u2, n, u3, u4.
        let world = World::new(
            0,
            &[
                ("u1", &["src/p.rs"], &[]),
                ("u2", &["src/p.rs"], &[]),
                ("n", &["src/n.rs"], &[]),
                ("u3", &["src/u3.rs"], &[]),
                ("u4", &["src/u4.rs"], &["n"]),
            ],
        )
        .with_priority("u1", Priority::Urgent)
        .with_priority("u2", Priority::Urgent)
        .with_priority("u3", Priority::Urgent)
        .with_priority("u4", Priority::Urgent);
        let report = concurrent(&world, 1);
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", report.jobs);
        let order = ["u1", "u2", "n", "u3", "u4"];
        assert_eq!(world.started(), order, "{:?}", world.entries());
        assert_eq!(report.plan_groups.concat(), order);
    }

    #[test]
    fn a_job_waiting_to_merge_is_not_a_failure_and_the_run_goes_on_to_the_next_job() {
        // Independent items: a's pull request waits on its checks, b lands.
        let world =
            World::new(0, &[("a", &["src/a.rs"], &[]), ("b", &["src/b.rs"], &[])]).waits("a");
        let report = concurrent(&world, 2);
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", report.jobs);
        // a is landed once, not tried again; b was worked and landed.
        assert_eq!(world.count("land a"), 1);
        assert!(world.logged("land b"));
        assert_eq!(report.landed, 1);
        let a = report.jobs.iter().find(|j| j.item == "a").unwrap();
        assert!(a.landing.starts_with("waiting to merge"), "{}", a.landing);
        assert!(!a.landing.starts_with("not landed"), "{}", a.landing);
        let b = report.jobs.iter().find(|j| j.item == "b").unwrap();
        assert_eq!(b.landing, "landed");
    }

    // The next three tests drive the drain's own land step. The scripted pull request state is what `land_pr`
    // reports when its poll is over: the poll itself (and the merge on a green read inside it) is tested in
    // `athena_core::gh`, where `land_pr` runs. Here the drain must take that one call as the whole landing.

    #[test]
    fn a_job_whose_checks_turn_green_during_the_poll_lands_in_the_same_step() {
        // The checks were pending when the poll began and green partway through: the one land call merged.
        let world = World::new(0, &[("a", &["src/a.rs"], &[])]).ends_with(
            "a",
            LinkState::Landed,
            Checks::Green,
        );
        let report = concurrent(&world, 2);
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", report.jobs);
        assert_eq!(world.count("land a"), 1, "no second land call");
        assert_eq!(report.landed, 1);
        let a = report.jobs.iter().find(|j| j.item == "a").unwrap();
        assert_eq!(a.landing, "landed");
        assert!(
            report
                .jobs
                .iter()
                .all(|j| !j.landing.contains("waiting to merge")),
            "{:?}",
            report.jobs
        );
    }

    #[test]
    fn a_job_whose_checks_are_still_pending_at_the_end_of_the_poll_is_waiting_and_not_retried() {
        let world = World::new(0, &[("a", &["src/a.rs"], &[]), ("b", &["src/b.rs"], &[])])
            .ends_with("a", LinkState::Open, Checks::Pending);
        let report = concurrent(&world, 2);
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", report.jobs);
        assert_eq!(world.count("land a"), 1, "not tried again");
        assert_eq!(report.landed, 1, "only b landed");
        let a = report.jobs.iter().find(|j| j.item == "a").unwrap();
        assert!(a.landing.starts_with("waiting to merge"), "{}", a.landing);
        assert!(!a.landing.starts_with("not landed"), "{}", a.landing);
    }

    #[test]
    fn a_job_whose_checks_are_red_at_the_end_of_the_poll_is_not_landed() {
        let world = World::new(0, &[("a", &["src/a.rs"], &[])]).ends_with(
            "a",
            LinkState::Open,
            Checks::Red,
        );
        let report = concurrent(&world, 2);
        // A failed landing is tried twice, like any failed job; a waiting one is tried once.
        assert_eq!(world.count("land a"), 2);
        assert_eq!(report.landed, 0);
        let a = report.jobs.iter().find(|j| j.item == "a").unwrap();
        assert!(a.landing.starts_with("not landed"), "{}", a.landing);
        assert!(!a.landing.contains("waiting to merge"), "{}", a.landing);
    }

    #[test]
    fn a_merge_refused_for_rule_violations_while_checks_are_pending_is_reported_as_waiting() {
        let report = |state, checks, merge_requested| {
            Ok(PrReport {
                link: athena_core::pr::PrLink {
                    pr_number: 7,
                    host: "github.com".into(),
                    repository: "example/project".into(),
                    head: "abc".into(),
                    job: "j".into(),
                    state,
                    merged_commit: None,
                    base_jobs: Vec::new(),
                },
                checks,
                merge_requested,
                reruns: 0,
                failing_test: None,
                warnings: vec!["Repository rule violations found".into()],
            })
        };
        // The refused merge: open, checks pending, merge asked for.
        let waiting = landing_from_report(report(LinkState::Open, Some(Checks::Pending), true));
        assert!(matches!(waiting, Landing::Waiting(_)), "{waiting:?}");
        // Red checks, or an unread state, are still a failed landing.
        for checks in [Some(Checks::Red), Some(Checks::Green), None] {
            let landing = landing_from_report(report(LinkState::Open, checks, false));
            assert!(matches!(landing, Landing::NotLanded(_)), "{landing:?}");
        }
        let landing = landing_from_report(Err(anyhow::anyhow!("boom")));
        assert!(matches!(landing, Landing::NotLanded(_)), "{landing:?}");
        let landed = landing_from_report(report(LinkState::Landed, Some(Checks::Green), true));
        assert!(matches!(landed, Landing::Landed { .. }), "{landed:?}");
    }

    #[test]
    fn read_ahead_reads_and_plans_the_next_hard_job_while_the_current_one_runs() {
        // a runs until b has been read and planned; b runs until c has been read, and c is not hard.
        let world = World::chain(1)
            .hard("b")
            .gate("a", &["read b", "plan b"])
            .gate("b", &["read c", "plan_ahead c"]);
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 3, "{:?} {:?}", report.jobs, report.notes);
        assert_eq!(report.stop, Stop::QueueEmpty);
        // b is read and planned while a runs.
        assert!(world.at("start a") < world.at("end a"));
        assert!(world.at("read b") < world.at("plan_ahead b"));
        assert!(world.at("plan_ahead b") < world.at("plan b"));
        assert!(world.at("plan b") < world.at("end a"));
        // c is read only after b took b's place in the window (a ended), and while b runs.
        assert!(world.at("end a") < world.at("read c"));
        assert!(world.at("read c") < world.at("end b"));
        // c is not hard: the drain asked, and nothing was planned for it.
        assert!(world.logged("plan_ahead c"));
        assert!(!world.logged("plan c"));
        // Each item is read once; the ahead readings were run as they were.
        for item in ["a", "b", "c"] {
            assert_eq!(world.count(&format!("read {item}")), 1, "{item}");
        }
        // The running job plus one reading ahead is the most there ever is.
        assert!(world.widest.load(Ordering::SeqCst) <= 2);
        // The money: three readings, three runs, and the plan of b only.
        let expected = 3.0 * 0.1 + 3.0 * 0.3 + 0.2;
        assert!(
            (report.spent_usd - expected).abs() < 1e-9,
            "{} vs {expected}",
            report.spent_usd
        );
        // The ahead cost is on the job's line.
        assert!((report.jobs[1].cost_usd - (0.1 + 0.2 + 0.3)).abs() < 1e-9);
    }

    #[test]
    fn read_ahead_never_runs_further_ahead_than_the_window() {
        let world = World::new(
            2,
            &[
                ("a", &["src/a.rs"], &[]),
                ("b", &["src/b.rs"], &["a"]),
                ("c", &["src/c.rs"], &["b"]),
                ("d", &["src/d.rs"], &["c"]),
            ],
        )
        .gate("a", &["read b", "read c"]);
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 4);
        // b and c are read while a runs; d waits for a place in the window, which b gives up once it starts.
        assert!(world.at("read b") < world.at("end a"));
        assert!(world.at("read c") < world.at("end a"));
        assert!(world.at("end a") < world.at("read d"));
        // Running job plus two readings ahead.
        assert!(world.widest.load(Ordering::SeqCst) <= 3);
    }

    #[test]
    fn read_ahead_is_not_skipped_for_jobs_that_share_only_changelog() {
        // Every job edits the changelog; that must not stop the next one from being read.
        let world = World::chain(1).gate("a", &["read b"]);
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 3);
        assert!(world.at("read b") < world.at("end a"));
    }

    #[test]
    fn read_ahead_skips_an_item_that_shares_paths_with_a_job_in_flight() {
        // b is inside the directory a edits and e's paths are unknown: neither is read beside a. c is clear.
        let world = World::new(
            1,
            &[
                ("a", &["src/shared"], &[]),
                ("b", &["src/shared/x.rs"], &["a"]),
                ("c", &["src/c.rs"], &["a"]),
                ("e", &[], &["a"]),
            ],
        )
        .gate("a", &["read c"]);
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 4, "{:?} {:?}", report.jobs, report.notes);
        assert!(world.at("read c") < world.at("end a"));
        assert!(world.at("end a") < world.at("read b"));
        assert!(world.at("end a") < world.at("read e"));
        for item in ["a", "b", "c", "e"] {
            assert_eq!(world.count(&format!("read {item}")), 1, "{item}");
        }
    }

    #[test]
    fn read_ahead_paths_rule_matches_the_plan_grouping() {
        let cases: [(&[&str], &[&str]); 11] = [
            (&["src/x"], &["src/x/y.rs"]),
            (&["src/x/y.rs"], &["src/x"]),
            (&["src/x/"], &["src/x/y.rs"]),
            (&["src/x"], &["src/xy.rs"]),
            (&["src/a.rs"], &["src/a.rs"]),
            (&["src/a.rs"], &["src/b.rs"]),
            (&["CHANGELOG.md"], &["src/b.rs"]),
            (&["CHANGELOG.md", "src/a.rs"], &["CHANGELOG.md", "src/b.rs"]),
            (&["docs/decisions.md"], &["README.md"]),
            (&[], &["src/b.rs"]),
            (
                &["README.md", "src/a/"],
                &["src/a/b.rs", "docs/decisions.md"],
            ),
        ];
        for (a, b) in cases {
            // Plan::build puts two items with no dependency in one group exactly when it finds them disjoint.
            let plan = Plan::build(&[entry("x", a, &[]), entry("y", b, &[])]);
            assert_eq!(
                paths_disjoint(&own(a), &own(b)),
                plan.groups.len() == 1,
                "{a:?} against {b:?}: {:?}",
                plan.groups
            );
        }
    }

    #[test]
    fn read_ahead_ends_with_the_drain_when_a_stop_is_requested() {
        let mut world = World::new(
            2,
            &[
                ("a", &["src/a.rs"], &[]),
                ("b", &["src/b.rs"], &["a"]),
                ("c", &["src/c.rs"], &["b"]),
                ("d", &["src/d.rs"], &["c"]),
            ],
        )
        .gate("a", &["read b", "read c"]);
        world.stop_after = Some("a".into());
        let started = Instant::now();
        let report = concurrent(&world, 2);
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the drain did not end promptly"
        );
        assert_eq!(report.stop, Stop::Requested);
        assert_eq!(report.landed, 1);
        // Nothing is read once the stop was asked for (a ended, then the stop was seen), and b never ran.
        let end = world.at("end a");
        assert!(
            world
                .entries()
                .iter()
                .enumerate()
                .all(|(at, e)| !e.starts_with("read ") || at < end),
            "{:?}",
            world.entries()
        );
        assert!(!world.logged("start b"));
        // The readings made ahead and never used are reported.
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("made ahead but not used")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn an_urgent_item_added_while_a_wave_runs_starts_before_the_rest_of_its_group() {
        use athena_core::plan::Priority;
        // n1..n4 are normal and disjoint, so the first plan is one group of four. Two jobs run at once, so the
        // first wave is n1 and n2. n3's reading is made ahead while n1 runs (n1 waits for it). Then u, an
        // urgent item that touches what n3 and n4 touch, is added. The drain reads the queue between waves,
        // so u must start next, alone in its group, and n3 and n4 after it, on n3's reading made before u came.
        let world = World::new(
            1,
            &[
                ("n1", &["src/n1.rs"], &[]),
                ("n2", &["src/n2.rs"], &[]),
                ("n3", &["src/shared/n3.rs"], &[]),
                ("n4", &["src/shared/n4.rs"], &[]),
            ],
        )
        .gate("n1", &["read n3"])
        .arriving("start n1", "u", &["src/shared/"], Priority::Urgent);
        let report = concurrent(&world, 2);
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", world.entries());
        assert_eq!(report.landed, 5, "{:?} {:?}", report.jobs, report.notes);
        let started = world.started();
        let mut first = started[..2].to_vec();
        first.sort();
        assert_eq!(first, ["n1", "n2"], "{:?}", world.entries());
        assert_eq!(started[2], "u", "{:?}", world.entries());
        let mut last = started[3..].to_vec();
        last.sort();
        assert_eq!(last, ["n3", "n4"], "{:?}", world.entries());
        // n3 was read ahead under the plan without u, before n1 ended, and that reading is used at n3's turn.
        assert!(world.at("read n3") < world.at("end n1"));
        for item in ["n1", "n2", "n3", "n4", "u"] {
            assert_eq!(world.count(&format!("read {item}")), 1, "{item}");
        }
    }

    #[test]
    fn a_stop_asked_for_while_readings_are_made_ahead_starts_no_further_job_and_keeps_the_items_queued()
     {
        // Six independent items, two jobs at once, window 3. n1 is held until n3, n4 and n5 are read ahead,
        // then the stop is asked for when n1 ends. The rest of the first group must not start, and the items
        // stay queued.
        let mut world = World::new(
            3,
            &[
                ("n1", &["src/n1.rs"], &[]),
                ("n2", &["src/n2.rs"], &[]),
                ("n3", &["src/n3.rs"], &[]),
                ("n4", &["src/n4.rs"], &[]),
                ("n5", &["src/n5.rs"], &[]),
                ("n6", &["src/n6.rs"], &[]),
            ],
        )
        .gate("n1", &["read n3", "read n4", "read n5"]);
        world.stop_after = Some("n1".into());
        let started = Instant::now();
        let report = concurrent(&world, 2);
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the drain did not end promptly"
        );
        assert_eq!(report.stop, Stop::Requested, "{:?}", world.entries());
        assert_eq!(report.landed, 2, "{:?}", world.entries());
        for item in ["n3", "n4", "n5", "n6"] {
            assert!(
                !world.logged(&format!("start {item}")),
                "{item}: {:?}",
                world.entries()
            );
            assert!(
                report.queued.iter().any(|q| q.job == item),
                "{item}: {:?}",
                report.queued
            );
        }
        // The reading made ahead that no job claimed is reported.
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("the reading of n5") && n.contains("made ahead but not used")),
            "{:?}",
            report.notes
        );
    }

    /// a, b, c and d, each depending on the one before and touching only its own file.
    fn long_chain(window: u32) -> World {
        World::new(
            window,
            &[
                ("a", &["src/a.rs"], &[]),
                ("b", &["src/b.rs"], &["a"]),
                ("c", &["src/c.rs"], &["b"]),
                ("d", &["src/d.rs"], &["c"]),
            ],
        )
    }

    #[test]
    fn read_ahead_reads_the_next_items_while_a_single_job_runs() {
        // One job at a time (a bound of 1), window 3. a is held until b, c and d have all been read, so
        // the log order read b, read c, read d, end a shows the next items are read while a runs.
        let world = long_chain(3).gate("a", &["read b", "read c", "read d"]);
        let report = concurrent(&world, 1);
        assert_eq!(report.landed, 4, "{:?} {:?}", report.jobs, report.notes);
        assert_eq!(report.stop, Stop::QueueEmpty);
        for item in ["b", "c", "d"] {
            assert!(
                world.at(&format!("read {item}")) < world.at("end a"),
                "{item}"
            );
            assert!(
                world.at(&format!("read {item}")) < world.at("land a"),
                "{item}"
            );
        }
        // Later jobs run on the readings made ahead: no item is read twice, and a is read first.
        for item in ["a", "b", "c", "d"] {
            assert_eq!(world.count(&format!("read {item}")), 1, "{item}");
        }
        // One job at a time, plus at most three readings held.
        assert!(world.widest.load(Ordering::SeqCst) <= 4);
        assert!(world.at("land a") < world.at("start b"));
    }

    #[test]
    fn read_ahead_reads_independent_items_while_a_single_job_runs() {
        // No dependencies and disjoint files, so the plan puts a, b, c and d in one group. With one job at a
        // time only a runs now; the rest of its group must still be offered to the read-ahead.
        let world = World::new(
            3,
            &[
                ("a", &["src/a.rs"], &[]),
                ("b", &["src/b.rs"], &[]),
                ("c", &["src/c.rs"], &[]),
                ("d", &["src/d.rs"], &[]),
            ],
        )
        .gate("a", &["read b", "read c", "read d"]);
        let report = concurrent(&world, 1);
        assert_eq!(report.landed, 4, "{:?} {:?}", report.jobs, report.notes);
        let first_start = world
            .entries()
            .into_iter()
            .find(|e| e.starts_with("start "));
        assert_eq!(first_start.as_deref(), Some("start a"));
        for item in ["b", "c", "d"] {
            assert!(
                world.at(&format!("read {item}")) < world.at("end a"),
                "{item}"
            );
        }
        for item in ["a", "b", "c", "d"] {
            assert_eq!(world.count(&format!("read {item}")), 1, "{item}");
        }
        assert!(world.widest.load(Ordering::SeqCst) <= 4);
    }

    #[test]
    fn read_ahead_with_a_limit_of_one_reads_one_item_ahead() {
        // Window 1. a is held until b is read, and then 200 ms more, long enough for a reader that ignored
        // the limit to read c as well. c is read only once b's reading is claimed (b starts), while b runs.
        let world = long_chain(1).gate("a", &["read b"]).gate("b", &["read c"]);
        let report = concurrent(&world, 1);
        assert_eq!(report.landed, 4, "{:?} {:?}", report.jobs, report.notes);
        let before_end_of_a: Vec<String> = world.entries()[..world.at("end a")]
            .iter()
            .filter(|e| e.starts_with("read "))
            .cloned()
            .collect();
        assert_eq!(before_end_of_a, ["read a", "read b"]);
        assert_eq!(world.count("read c"), 1);
        assert!(world.at("end a") < world.at("read c"));
        assert!(world.at("read c") < world.at("end b"));
        for item in ["a", "b", "c", "d"] {
            assert_eq!(world.count(&format!("read {item}")), 1, "{item}");
        }
        // The running job plus one reading ahead.
        assert!(world.widest.load(Ordering::SeqCst) <= 2);
    }

    #[test]
    fn read_ahead_of_a_refused_reading_is_reported_as_when_it_starts() {
        // a, then b and c, which depend only on a. b's reading is refused every time. The same queue is run
        // with a window of 1 (b is read while a runs, and the reading is dropped) and with a window of 0
        // (b is read only at its turn).
        let build = |window: u32| {
            World::new(
                window,
                &[
                    ("a", &["src/a.rs"], &[]),
                    ("b", &["src/b.rs"], &["a"]),
                    ("c", &["src/c.rs"], &["a"]),
                ],
            )
            .refusing("b")
        };
        let ahead = build(1).gate("a", &["read b"]);
        let report = concurrent(&ahead, 1);
        // b was read while a ran, and a still ran and landed.
        assert!(ahead.at("read b") < ahead.at("end a"));
        assert!(ahead.at("end a") < ahead.at("land a"));
        assert!(report.landed >= 1, "{:?} {:?}", report.jobs, report.notes);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("the reading made ahead of b was dropped")),
            "{:?}",
            report.notes
        );
        // The refused reading is read again at b's turn, exactly as many times as with no read-ahead (observed:
        // twice, the drain tries a refused item once more), so the look-ahead reading is the only extra one.
        let turn = build(0);
        let plain = concurrent(&turn, 1);
        assert_eq!(turn.count("read b"), 2, "{:?}", turn.entries());
        assert_eq!(ahead.count("read b"), 3, "{:?}", ahead.entries());
        assert!(
            plain.notes.iter().all(|n| !n.contains("made ahead")),
            "{:?}",
            plain.notes
        );
        let line = |report: &Report, item: &str| {
            report
                .jobs
                .iter()
                .find(|j| j.item == item)
                .map(|j| (j.outcome.clone(), j.reason.clone(), j.landing.clone()))
        };
        let b = line(&report, "b");
        assert!(b.is_some(), "{:?}", report.jobs);
        assert_eq!(b, line(&plain, "b"), "{:?} {:?}", report.jobs, plain.jobs);
        assert_eq!(report.stop, plain.stop);
        assert_eq!(report.landed, plain.landed);
        let kept = |report: &Report| -> Vec<String> {
            report
                .notes
                .iter()
                .filter(|n| !n.contains("made ahead"))
                .cloned()
                .collect()
        };
        assert_eq!(kept(&report), kept(&plain));
    }

    #[test]
    fn read_ahead_is_off_with_a_window_of_zero() {
        // A window of 0 reads nothing ahead: with one job at a time through both entry points, and with two.
        // `drain` takes steps that are not `Sync`, so it never reads ahead, whatever the window says.
        let runs: [(&str, u32, u32); 4] = [
            ("drain_concurrent 1, window 0", 0, 1),
            ("drain, window 0", 0, 1),
            ("drain_concurrent 2, window 0", 0, 2),
            ("drain, window 1", 1, 1),
        ];
        for (how, window, bound) in runs {
            let world = World::chain(window);
            let report = if how.starts_with("drain,") {
                drain(&world, limits(20.0), &Quiet).unwrap()
            } else {
                concurrent(&world, bound)
            };
            assert_eq!(report.landed, 3, "{how}");
            // Each item is read when its turn comes, after the job before it ended and was landed.
            assert!(world.at("land a") < world.at("read b"), "{how}");
            assert!(world.at("land b") < world.at("read c"), "{how}");
            assert_eq!(world.count("plan_ahead b"), 0, "{how}");
            assert!(
                report.notes.iter().all(|n| !n.contains("stale")),
                "{how}: {:?}",
                report.notes
            );
        }
    }

    #[test]
    fn read_ahead_must_fit_the_budget() {
        // 1.5 is exactly what a's reading and run cap (0.5 + 1.0) need. While a runs, another reading and run
        // do not fit beside the run's held cap, so b is not read ahead. After a nothing is in flight and spend
        // is below the budget, so b is read at its turn.
        let world = World::chain(1).gate("a", &[]);
        let report = drain_concurrent(&world, limits(1.5), &Quiet, 2).unwrap();
        assert_eq!(world.count("read b"), 1, "{:?}", world.entries());
        assert!(
            world.at("end a") < world.at("read b"),
            "{:?}",
            world.entries()
        );
        // Spend at or over the budget ends the run before the read: none is made.
        let spent = World::chain(1).gate("a", &[]);
        let report_spent = drain_concurrent(&spent, limits(0.05), &Quiet, 2).unwrap();
        assert_eq!(report_spent.stop, Stop::BudgetSpent);
        assert_eq!(spent.count("read b"), 0, "{:?}", spent.entries());
        assert_eq!(report.stop, Stop::QueueEmpty, "{:?}", report.notes);
    }

    #[test]
    fn a_refused_reading_made_ahead_gives_back_its_cap_and_the_later_item_waits_and_starts() {
        // a, then b and c, which depend only on a. b is read ahead while a runs and refused (the reading is
        // dropped), then read at its turn and refused twice more. Every cap a refused reading held must be
        // back at zero, and c must still start. At 20 nothing waits. At 2.8 the second job of the last wave
        // does not fit beside the first (b needs 1.5 and c 1.0 on top of 0.6 spent) but fits alone, so it
        // waits for the first and the run goes on instead of ending as budget spent.
        for budget in [20.0, 2.8] {
            let world = World::new(
                1,
                &[
                    ("a", &["src/a.rs"], &[]),
                    ("b", &["src/b.rs"], &["a"]),
                    ("c", &["src/c.rs"], &["a"]),
                ],
            )
            .refusing("b")
            .refusal_takes(100)
            .gate("a", &["read b"]);
            let d = Drain::new(&world, &Quiet, world.caps().unwrap(), limits(budget));
            let report = drain_with(&d, &world, 2, |d, wave, later| {
                d.run_parallel(wave, later, 2)
            })
            .unwrap();
            let why = format!("budget {budget}: {:?} {:?}", report.notes, world.entries());
            assert_eq!(report.stop, Stop::QueueEmpty, "{why}");
            let (held, spent) = {
                let st = d.st();
                (st.budget.held, st.budget.spent)
            };
            assert!(held.abs() < 1e-9, "a cap is still held: {held}; {why}");
            assert!(spent <= budget, "{spent}; {why}");
            assert!(
                report
                    .notes
                    .iter()
                    .any(|n| n.contains("the reading made ahead of b was dropped")),
                "{why}"
            );
            assert_eq!(world.count("read b"), 3, "{why}");
            assert!(world.logged("start c"), "{why}");
            assert_eq!(report.landed, 2, "a and c landed: {why}");
            let b = report.jobs.iter().filter(|j| j.item == "b").count();
            assert_eq!(b, 2, "b was passed over after two refused readings: {why}");
        }
    }

    /// a, then b which depends on it. The plan says a touches only src/a.rs, and b only src/b.rs.
    fn pair() -> World {
        World::new(
            1,
            &[
                ("a", &["src/a.rs", "CHANGELOG.md"], &[]),
                ("b", &["src/b.rs", "CHANGELOG.md"], &["a"]),
            ],
        )
        .gate("a", &["read b"])
    }

    fn stale_notes(report: &Report) -> Vec<&String> {
        report
            .notes
            .iter()
            .filter(|n| n.contains("stale"))
            .collect()
    }

    #[test]
    fn stale_reading_is_rechecked_when_its_job_starts() {
        // The plan underestimated a: it changed src/b.rs, which b's reading touches.
        let mut world = pair().lands("a", &["src/b.rs", "CHANGELOG.md"]);
        world.recheck_holds = false;
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 2, "{:?} {:?}", report.jobs, report.notes);
        assert!(
            world.at("read b") < world.at("land a"),
            "read ahead of a's landing"
        );
        assert!(world.at("land a") < world.at("recheck b [src/b.rs]"));
        assert!(world.at("recheck b [src/b.rs]") < world.at("reread b"));
        assert!(world.at("reread b") < world.at("start b-fresh"));
        assert_eq!(world.count("recheck b [src/b.rs]"), 1);
        assert_eq!(world.count("read b"), 1, "the drain never reads b again");
        assert!(!world.logged("start b"), "the stale reading is not run");
        let notes = stale_notes(&report);
        assert_eq!(notes.len(), 1, "{:?}", report.notes);
        assert!(notes[0].contains("reading of b") && notes[0].contains("src/b.rs"));
        // The job line is the fresh job's, and carries both readings and the run.
        assert_eq!(report.jobs[1].item, "b");
        assert_eq!(report.jobs[1].job, "b-fresh");
        assert!((report.jobs[1].cost_usd - (0.1 + 0.1 + 0.3)).abs() < 1e-9);
    }

    #[test]
    fn stale_reading_kept_when_recheck_says_it_holds() {
        let world = pair().lands("a", &["src/b.rs", "CHANGELOG.md"]);
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 2);
        assert_eq!(world.count("recheck b [src/b.rs]"), 1);
        assert_eq!(world.count("reread b"), 0);
        assert!(world.logged("start b"));
        assert_eq!(world.count("read b"), 1);
        assert_eq!(stale_notes(&report).len(), 1, "{:?}", report.notes);
    }

    #[test]
    fn stale_reading_not_marked_when_paths_are_untouched() {
        // a changed only what the plan said it would.
        let world = pair().lands("a", &["src/a.rs", "CHANGELOG.md"]);
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 2);
        assert!(world.at("read b") < world.at("land a"));
        assert!(!world.entries().iter().any(|e| e.starts_with("recheck")));
        assert_eq!(world.count("reread b"), 0);
        assert!(stale_notes(&report).is_empty(), "{:?}", report.notes);
        assert_eq!(world.count("read b"), 1);
        assert!(world.logged("start b"));
    }

    #[test]
    fn stale_reading_not_marked_when_only_shared_files_landed() {
        // Both the landing and the reading touch the changelog; every job does, so it is not a clash.
        let world = pair().lands("a", &["CHANGELOG.md"]);
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 2);
        assert!(!world.entries().iter().any(|e| e.starts_with("recheck")));
        assert_eq!(world.count("reread b"), 0);
        assert!(stale_notes(&report).is_empty(), "{:?}", report.notes);
        assert!(world.logged("start b"));
    }

    #[test]
    fn stale_reading_runs_the_job_the_reading_named() {
        let world = pair().names("b", "b-2");
        let report = concurrent(&world, 2);
        assert_eq!(report.landed, 2);
        assert!(world.logged("start b-2"));
        assert!(!world.logged("start b"));
        assert_eq!(report.jobs[1].item, "b");
        assert_eq!(report.jobs[1].job, "b-2");
    }

    #[test]
    fn a_reading_with_unknown_paths_is_stale_for_any_landing_but_the_shared_files() {
        let p = |paths: &[&str]| own(paths);
        assert_eq!(
            stale_paths(&p(&[]), &p(&["src/a.rs", "CHANGELOG.md", "src/a.rs"])),
            ["src/a.rs"]
        );
        assert!(stale_paths(&p(&["CHANGELOG.md"]), &p(&["README.md"])).is_empty());
        assert_eq!(
            stale_paths(&p(&["src/dir/"]), &p(&["src/dir/x.rs", "src/other.rs"])),
            ["src/dir/x.rs"]
        );
    }

    fn needs(candidate: &[&str], touched: &[&str]) -> bool {
        rebase_needs_recheck(&own(candidate), &own(touched))
    }

    #[test]
    fn rebase_needs_recheck_when_a_touched_path_is_a_candidate_path() {
        assert!(needs(&["src/a.rs"], &["src/a.rs"]));
        assert!(needs(&["src/a.rs", "src/b.rs"], &["docs/x.md", "src/b.rs"]));
    }

    #[test]
    fn rebase_needs_recheck_when_a_directory_holds_the_other_path() {
        assert!(needs(&["src/dir/"], &["src/dir/x.rs"]));
        assert!(needs(&["src/dir/x.rs"], &["src/dir"]));
    }

    #[test]
    fn rebase_needs_recheck_when_a_workspace_manifest_changed() {
        assert!(needs(&["src/a.rs"], &["Cargo.toml"]));
        assert!(needs(&["src/a.rs"], &["Cargo.lock"]));
        assert!(needs(&["src/a.rs"], &["crates/x/Cargo.toml"]));
    }

    #[test]
    fn rebase_needs_no_recheck_when_no_candidate_path_is_touched() {
        assert!(!needs(&["src/a.rs"], &["docs/other.md"]));
        assert!(!needs(&["src/a.rs"], &["src/ab.rs", "src/a.rs.bak"]));
        assert!(!needs(&["src/a.rs"], &[]));
        // A file merely named like a manifest is not one.
        assert!(!needs(&["src/a.rs"], &["docs/Cargo.toml.md"]));
    }

    #[test]
    fn rebase_needs_no_recheck_when_only_shared_append_only_files_are_touched() {
        assert!(!needs(&["src/a.rs"], &["CHANGELOG.md", "README.md"]));
        assert!(!needs(&["CHANGELOG.md"], &["CHANGELOG.md"]));
    }

    #[test]
    fn rebase_needs_recheck_when_the_candidate_paths_are_unknown_and_a_real_path_is_touched() {
        assert!(needs(&[], &["src/a.rs"]));
        assert!(!needs(&[], &["CHANGELOG.md"]));
    }
}

/// The landing queue: the pure [`LandingQueue`], the [`LandingSlot`] guard, and two workers driven through
/// [`drain_concurrent`]. The drain tests share one ordered log between the fake [`Steps`] and the recording
/// [`Ui`], and assert the whole log. A worker that is held back says so on the [`Ui`] ("waits in the landing
/// queue"), and the fake's land calls wait for that line, so the order does not depend on how the `landing`
/// lock is won. A wait is capped at 5 s and then logs "gate timed out", so a missing behavior fails the
/// assertion on the log instead of hanging the test.
#[cfg(test)]
mod landing_queue_tests {
    use super::*;
    use athena_data::roles::Ladder;
    use std::time::Instant;

    const WAITS: &str = "waits in the landing queue";

    #[test]
    fn joins_are_served_in_order() {
        let mut queue = LandingQueue::default();
        let (a, b, c) = (queue.join(), queue.join(), queue.join());
        assert!(queue.is_head(a) && !queue.is_head(b) && !queue.is_head(c));
        queue.leave(a);
        assert!(!queue.is_head(a) && queue.is_head(b) && !queue.is_head(c));
        queue.leave(b);
        assert!(queue.is_head(c));
        queue.leave(c);
        assert!(!queue.is_head(c), "an empty line has no head");
    }

    #[test]
    fn a_member_that_leaves_while_not_at_the_head_is_removed() {
        let mut queue = LandingQueue::default();
        let (a, b, c) = (queue.join(), queue.join(), queue.join());
        queue.leave(b);
        assert!(queue.is_head(a), "the head is not disturbed");
        queue.leave(a);
        assert!(queue.is_head(c), "the member that left is not served");
        assert!(!queue.is_head(b));
    }

    #[test]
    fn leaving_twice_is_harmless() {
        let mut queue = LandingQueue::default();
        let (a, b) = (queue.join(), queue.join());
        queue.leave(b);
        queue.leave(b);
        assert!(queue.is_head(a));
        queue.leave(a);
        queue.leave(a);
        let c = queue.join();
        assert!(queue.is_head(c), "tickets are never reused");
    }

    /// Entries in the order they happened, shared by the fake steps and the recording ui.
    #[derive(Default)]
    struct Log(Mutex<Vec<String>>);

    impl Log {
        fn push(&self, entry: impl Into<String>) {
            self.0.lock().unwrap().push(entry.into());
        }

        fn entries(&self) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }

        /// Waits until `entry` is in the log; after 5 s logs "gate timed out" and goes on.
        fn wait_for(&self, entry: &str) {
            let give_up = Instant::now() + Duration::from_secs(5);
            while !self.entries().iter().any(|e| e == entry) {
                if Instant::now() >= give_up {
                    self.push("gate timed out");
                    return;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    /// A ui that logs the drain's "waits in the landing queue" lines, as "<job> waits in the landing queue".
    struct Watch<'a>(&'a Log);

    impl Ui for Watch<'_> {
        fn line(&self, text: &str) {
            if text.contains(WAITS) {
                self.0.push(text.trim_start_matches("drain").trim());
            }
        }
    }

    /// One scripted land call: the log entry to wait for before it returns (if any), and whether it lands.
    type LandCall = (Option<&'static str>, bool);

    /// Steps for two items, a and b, with disjoint touched paths, so one group and two workers. Each `run`
    /// passes, after waiting for its gate. Each `land` logs "land <job>" and follows its script.
    struct Lane {
        log: Log,
        run_gate: BTreeMap<&'static str, &'static str>,
        lands: BTreeMap<&'static str, Vec<LandCall>>,
        calls: Mutex<BTreeMap<String, usize>>,
    }

    impl Lane {
        fn new() -> Lane {
            Lane {
                log: Log::default(),
                run_gate: BTreeMap::new(),
                lands: BTreeMap::new(),
                calls: Mutex::new(BTreeMap::new()),
            }
        }

        fn run_waits_for(mut self, job: &'static str, entry: &'static str) -> Lane {
            self.run_gate.insert(job, entry);
            self
        }

        fn land_calls(mut self, job: &'static str, calls: &[LandCall]) -> Lane {
            self.lands.insert(job, calls.to_vec());
            self
        }
    }

    impl Steps for Lane {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            let entry = |id: &str| PlanEntry {
                goal: format!("goal of {id}"),
                rung: Some(Ladder::Implementation),
                acceptance: vec![format!("{id} works")],
                touches: vec![format!("src/{id}.rs")],
                ..PlanEntry::bare(id, &format!("title of {id}"))
            };
            Ok(QueueView {
                items: vec![Item::queued("a", "t"), Item::queued("b", "t")],
                plan: vec![entry("a"), entry("b")],
                ..QueueView::default()
            })
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn read(&self, what: ReadOf<'_>) -> Read {
            let ReadOf::Queued(item) = what else {
                panic!("only a first reading is expected, got {what:?}");
            };
            Read {
                job: Some(item.to_string()),
                cost: 0.1,
                runnable: true,
                error: None,
                held: false,
            }
        }
        fn run(&self, job: &str) -> Run {
            if let Some(entry) = self.run_gate.get(job) {
                self.log.wait_for(entry);
            }
            Run {
                outcome: Some(OutcomeState::Landed),
                cost: 0.3,
                ..Run::default()
            }
        }
        fn land(&self, job: &str) -> Landing {
            self.log.push(format!("land {job}"));
            let call = {
                let mut calls = self.calls.lock().unwrap();
                let n = calls.entry(job.to_string()).or_default();
                *n += 1;
                *n - 1
            };
            let (gate, lands) = self.lands[job][call];
            if let Some(entry) = gate {
                self.log.wait_for(entry);
            }
            if lands {
                Landing::Landed {
                    changed: vec![format!("src/{job}.rs"), "CHANGELOG.md".into()],
                }
            } else {
                Landing::NotLanded("scripted".into())
            }
        }
        fn rate(&self) -> Rate {
            Rate {
                rating: Some(1),
                ..Rate::default()
            }
        }
        fn check_page(&self) -> Check {
            Check::pass("fake")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
    }

    fn limits() -> Limits {
        Limits {
            budget_usd: 20.0,
            target_rating: 4,
            max_jobs: 20,
        }
    }

    /// Drives the lane with two workers and returns how many items landed.
    fn two_workers(lane: &Lane) -> usize {
        let ui = Watch(&lane.log);
        let report = drain_concurrent(lane, limits(), &ui, 2).unwrap();
        report.landed as usize
    }

    #[test]
    fn the_head_keeps_its_place_while_its_slot_is_held() {
        let lane = Lane::new();
        let ui = Watch(&lane.log);
        let d = Drain::new(&lane, &ui, lane.caps().unwrap(), limits());
        let first = d.enter_queue();
        let second = d.enter_queue();
        // The same slot serves both land calls of a retry; the member behind it never becomes head.
        for _call in 0..2 {
            assert!(d.st().queue.is_head(first.ticket));
            assert!(!d.st().queue.is_head(second.ticket));
        }
        drop(first);
        assert!(d.st().queue.is_head(second.ticket));
    }

    #[test]
    fn dropping_a_middle_slot_keeps_the_others_in_order() {
        let lane = Lane::new();
        let ui = Watch(&lane.log);
        let d = Drain::new(&lane, &ui, lane.caps().unwrap(), limits());
        let first = d.enter_queue();
        let middle = d.enter_queue();
        let last = d.enter_queue();
        let middle_ticket = middle.ticket;
        drop(middle);
        assert!(d.st().queue.is_head(first.ticket));
        drop(first);
        assert!(d.st().queue.is_head(last.ticket));
        assert!(!d.st().queue.is_head(middle_ticket));
    }

    #[test]
    fn a_slot_dropped_by_a_panic_leaves() {
        let lane = Lane::new();
        let ui = Watch(&lane.log);
        let d = Drain::new(&lane, &ui, lane.caps().unwrap(), limits());
        let waiting = d.enter_queue();
        let gone = d.enter_queue();
        let gone_ticket = gone.ticket;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _held = gone;
            panic!("a worker panics while it holds a place");
        }));
        assert!(outcome.is_err());
        assert!(!d.st().queue.is_head(gone_ticket));
        drop(waiting);
        let next = d.enter_queue();
        assert!(d.st().queue.is_head(next.ticket), "nothing is left in line");
    }

    #[test]
    fn a_guard_dropped_by_a_panic_marks_the_drain_crashed() {
        let lane = Lane::new();
        let ui = Watch(&lane.log);
        let d = Drain::new(&lane, &ui, lane.caps().unwrap(), limits());
        drop(CrashOnDrop {
            state: &d.state,
            wake: &d.wake,
        });
        assert!(!d.st().crashed, "a normal drop leaves it");
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = CrashOnDrop {
                state: &d.state,
                wake: &d.wake,
            };
            panic!("a worker panics");
        }));
        assert!(outcome.is_err());
        assert!(d.st().crashed);
    }

    #[test]
    fn reserve_waits_for_a_held_cap_to_come_back_and_gives_up_on_a_real_shortfall() {
        let lane = Lane::new();
        let ui = Watch(&lane.log);
        let d = Drain::new(&lane, &ui, lane.caps().unwrap(), limits());
        // Budget 20: 15 is held by a call in flight, so 6 fits only once that call has ended.
        d.st().budget.hold(15.0);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(80));
                let mut st = d.st();
                st.budget.release(15.0);
                st.budget.add(1.0);
            });
            let (st, room) = d.reserve(d.st(), 6.0);
            assert!(room, "it waited for the held cap and then fit");
            assert!((st.budget.held - 6.0).abs() < 1e-9);
        });
        // The call that held 6 cost 19: spent is 20, the whole budget, which no call that ends can change.
        {
            let mut st = d.st();
            st.budget.release(6.0);
            st.budget.add(19.0);
        }
        let (st, room) = d.reserve(d.st(), 1.0);
        assert!(!room, "spend has reached the budget");
        assert!(st.budget.held.abs() < 1e-9, "nothing was held");
    }

    #[test]
    fn reserve_gives_up_a_wait_once_a_thread_has_panicked() {
        let lane = Lane::new();
        let ui = Watch(&lane.log);
        let d = Drain::new(&lane, &ui, lane.caps().unwrap(), limits());
        // A call that panicked between hold and release left its cap held for good.
        d.st().budget.hold(15.0);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = CrashOnDrop {
                state: &d.state,
                wake: &d.wake,
            };
            panic!("a worker panics while it holds a cap");
        }));
        assert!(outcome.is_err());
        // 6 does not fit beside 15 but fits alone: without the flag this would wait for ever.
        let (st, room) = d.reserve(d.st(), 6.0);
        assert!(!room);
        assert!((st.budget.held - 15.0).abs() < 1e-9);
    }

    #[test]
    fn a_waiting_worker_does_not_land_between_the_heads_two_land_calls() {
        // a passes first and its first land call is refused. b passes while a is in that call, so b is behind
        // a: it says so, and a's first land call returns only after that. b lands after a's second call.
        let lane = Lane::new()
            .run_waits_for("b", "land a")
            .land_calls(
                "a",
                &[(Some("b waits in the landing queue"), false), (None, true)],
            )
            .land_calls("b", &[(None, true)]);
        let landed = two_workers(&lane);
        assert_eq!(
            lane.log.entries(),
            ["land a", "b waits in the landing queue", "land a", "land b"]
        );
        assert_eq!(landed, 2);
    }

    #[test]
    fn two_workers_land_in_the_order_they_passed() {
        // a is the first item and starts first, but its run ends only once b is in its first land call, so b
        // passed first. a passes behind b, says it waits, and lands after b.
        let lane = Lane::new()
            .run_waits_for("a", "land b")
            .land_calls("a", &[(None, true)])
            .land_calls("b", &[(Some("a waits in the landing queue"), true)]);
        let landed = two_workers(&lane);
        assert_eq!(
            lane.log.entries(),
            ["land b", "a waits in the landing queue", "land a"]
        );
        assert_eq!(landed, 2);
    }

    #[test]
    fn a_failed_head_releases_its_place() {
        // Both of a's land calls fail. b waits behind a, then lands once a has left.
        let lane = Lane::new()
            .run_waits_for("b", "land a")
            .land_calls(
                "a",
                &[(Some("b waits in the landing queue"), false), (None, false)],
            )
            .land_calls("b", &[(None, true)]);
        let landed = two_workers(&lane);
        assert_eq!(
            lane.log.entries(),
            ["land a", "b waits in the landing queue", "land a", "land b"]
        );
        assert_eq!(landed, 1);
    }
}

/// The sweep of verified jobs whose pull request is unmerged, on a fake `Steps` that answers the lists the
/// real steps read from records. The listing from real records is tested in `tests/drain.rs`.
#[cfg(test)]
mod unmerged_sweep {
    use super::*;
    use athena_core::Quiet;
    use std::cell::{Cell, RefCell};

    /// `unmerged` answers one list per ask (the start sweep's, one per between sweep, then the end sweep's) and
    /// nothing after.
    struct Sweeper {
        lists: RefCell<VecDeque<Vec<Unmerged>>>,
        answers: RefCell<VecDeque<Landing>>,
        calls: RefCell<Vec<String>>,
        run_outcome: Option<OutcomeState>,
        queue: Vec<Item>,
        stop: Cell<bool>,
    }

    fn work(job: &str, blocked: bool, also: &[&str]) -> Unmerged {
        Unmerged {
            job: job.into(),
            title: "t".into(),
            blocked,
            also: also.iter().map(|j| j.to_string()).collect(),
        }
    }

    fn sweeper(lists: Vec<Vec<Unmerged>>, answers: Vec<Landing>) -> Sweeper {
        Sweeper {
            lists: RefCell::new(lists.into()),
            answers: RefCell::new(answers.into()),
            calls: RefCell::new(Vec::new()),
            run_outcome: Some(OutcomeState::Landed),
            queue: Vec::new(),
            stop: Cell::new(false),
        }
    }

    fn landed() -> Landing {
        Landing::Landed {
            changed: Vec::new(),
        }
    }

    fn waiting() -> Landing {
        Landing::Waiting("its checks have not finished".into())
    }

    impl Sweeper {
        fn answer(&self, how: &str, job: &str) -> Landing {
            self.calls.borrow_mut().push(format!("{how} {job}"));
            self.answers
                .borrow_mut()
                .pop_front()
                .expect("an answer was scripted")
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    impl Steps for Sweeper {
        fn caps(&self) -> anyhow::Result<Caps> {
            Ok(Caps {
                read: 0.5,
                run: 1.0,
                rate: 0.5,
            })
        }
        fn queue(&self) -> anyhow::Result<QueueView> {
            Ok(QueueView {
                items: self.queue.clone(),
                ..QueueView::default()
            })
        }
        fn approve(&self, _: &str) -> Approval {
            Approval::default()
        }
        fn previous_rating(&self) -> Option<u8> {
            None
        }
        fn read(&self, _: ReadOf<'_>) -> Read {
            self.calls.borrow_mut().push("read".into());
            Read {
                job: None,
                cost: 0.0,
                runnable: false,
                error: Some("not read here".into()),
                held: false,
            }
        }
        fn run(&self, job: &str) -> Run {
            self.calls.borrow_mut().push(format!("run {job}"));
            Run {
                outcome: self.run_outcome,
                reason: "the landing is still blocked".into(),
                cost: 0.0,
                ..Run::default()
            }
        }
        fn land(&self, job: &str) -> Landing {
            self.answer("land", job)
        }
        fn land_once(&self, job: &str) -> Landing {
            self.answer("land_once", job)
        }
        fn unmerged(&self) -> Vec<Unmerged> {
            self.lists.borrow_mut().pop_front().unwrap_or_default()
        }
        fn stop_requested(&self) -> bool {
            self.stop.get()
        }
        fn check_page(&self) -> Check {
            Check::pass("stub")
        }
        fn check_cap(&self) -> f64 {
            0.5
        }
        fn rate(&self) -> Rate {
            Rate {
                rating: Some(3),
                cost: 0.0,
                error: None,
            }
        }
    }

    fn limits() -> Limits {
        Limits {
            budget_usd: 10.0,
            target_rating: 5,
            max_jobs: 10,
        }
    }

    #[test]
    fn a_blocked_job_is_run_then_landed_before_new_work() {
        let mut steps = sweeper(vec![vec![work("j-blocked", true, &[])]], vec![landed()]);
        steps.queue = vec![Item::queued("j-new", "t")];
        let report = drain(&steps, limits(), &Quiet).unwrap();
        // The retry of the landing runs first, then the landing, then the new item is read (and not run).
        assert_eq!(
            steps.calls()[..3],
            ["run j-blocked", "land_once j-blocked", "read"]
        );
        assert_eq!(report.landed, 1);
        assert_eq!(report.jobs[0].job, "j-blocked");
        assert_eq!(report.jobs[0].landing, "landed");
    }

    #[test]
    fn a_blocked_job_whose_landing_cannot_be_retried_is_a_note_with_its_id_and_is_not_landed() {
        let mut steps = sweeper(vec![vec![work("j-blocked", true, &[])]], vec![]);
        steps.run_outcome = Some(OutcomeState::Blocked);
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(steps.calls(), ["run j-blocked"]);
        assert_eq!(report.landed, 0);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("j-blocked") && n.contains("still blocked")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn only_the_newest_job_of_a_line_is_landed_and_each_older_one_is_a_note() {
        let steps = sweeper(vec![vec![work("j-new", false, &["j-old"])]], vec![landed()]);
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(steps.calls(), ["land_once j-new"]);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("j-old") && n.contains("j-new")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_stop_request_ends_the_sweep_before_any_landing() {
        let steps = sweeper(vec![vec![work("j-a", false, &[])]], vec![]);
        steps.stop.set(true);
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert!(steps.calls().is_empty(), "{:?}", steps.calls());
        assert_eq!(report.stop, Stop::Requested);
    }

    #[test]
    fn the_end_sweep_waits_once_and_a_job_that_waited_this_run_gets_one_look() {
        // Start: x is looked at once and is pending. End: x already waited in this run, so one look; y was
        // not polled, so it gets the full wait and is still pending; z then gets one look.
        let steps = sweeper(
            vec![
                vec![work("j-x", false, &[])],
                vec![
                    work("j-x", false, &[]),
                    work("j-y", false, &[]),
                    work("j-z", false, &[]),
                ],
            ],
            vec![waiting(), waiting(), waiting(), waiting()],
        );
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(
            steps.calls(),
            [
                "land_once j-x",
                "land_once j-x",
                "land j-y",
                "land_once j-z"
            ]
        );
        // Waiting is not a failure: no job line failed, and each job is a note with its id.
        assert!(report.jobs.iter().all(|j| j.outcome == "passed"));
        assert_eq!(report.landed, 0);
        for job in ["j-x", "j-y", "j-z"] {
            assert!(
                report
                    .notes
                    .iter()
                    .any(|n| n.contains(job) && n.contains("still unmerged")),
                "{job}: {:?}",
                report.notes
            );
        }
        assert_eq!(report.stop, Stop::QueueEmpty);
    }

    #[test]
    fn a_pull_request_that_turned_green_during_the_run_is_merged_by_the_end_sweep() {
        let steps = sweeper(vec![vec![], vec![work("j-a", false, &[])]], vec![landed()]);
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(steps.calls(), ["land j-a"]);
        assert_eq!(report.landed, 1);
    }

    #[test]
    fn a_job_this_run_found_not_landed_is_not_tried_again_by_the_end_sweep_and_is_noted() {
        let steps = sweeper(
            vec![vec![work("j-a", false, &[])], vec![work("j-a", false, &[])]],
            vec![Landing::NotLanded(
                "another landing changed the same lines".into(),
            )],
        );
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(steps.calls(), ["land_once j-a"]);
        assert_eq!(report.landed, 0);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("j-a") && n.contains("changed the same lines")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn the_end_sweep_does_not_run_after_a_requested_stop() {
        let mut steps = sweeper(vec![vec![], vec![work("j-a", false, &[])]], vec![]);
        steps.queue = vec![Item::queued("j-new", "t")];
        steps.stop.set(true);
        let report = drain(&steps, limits(), &Quiet).unwrap();
        assert_eq!(report.stop, Stop::Requested);
        assert!(steps.calls().is_empty(), "{:?}", steps.calls());
        assert_eq!(
            steps.lists.borrow().len(),
            1,
            "the end list was never asked"
        );
    }

    #[test]
    fn a_waiting_pull_request_is_looked_at_once_between_waves_and_not_after_the_last_wave() {
        // Asks of `unmerged`: start (empty), one before the second wave, then the end sweep. The fake `read`
        // returns no job, so each item is read twice (one retry) and is not run.
        let mut steps = sweeper(
            vec![
                vec![],
                vec![work("j-x", false, &[])],
                vec![work("j-y", false, &[])],
            ],
            vec![waiting(), waiting()],
        );
        steps.queue = vec![Item::queued("j-1", "t"), Item::queued("j-2", "t")];
        let report = drain(&steps, limits(), &Quiet).unwrap();
        // j-x is looked at once between the waves (no wait); j-y, listed only after the last wave, gets the
        // end sweep's full wait. Without the between sweep the end sweep would take j-x with a full wait.
        assert_eq!(
            steps.calls(),
            ["read", "read", "land_once j-x", "read", "read", "land j-y"]
        );
        assert_eq!(report.landed, 0);
        assert_eq!(report.stop, Stop::QueueEmpty);
        // Waiting is a note, not a failure of the job that looked.
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("j-x") && n.contains("still unmerged")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn the_between_sweep_leaves_a_blocked_job_a_failed_job_and_the_waves_own_job() {
        // Asks of `unmerged`: start (j-n is not landed), before the second wave (a blocked job, the first
        // wave's own job j-1 and j-n), then the end sweep (empty). Each unreadable item is read twice.
        let mut steps = sweeper(
            vec![
                vec![work("j-n", false, &[])],
                vec![
                    work("j-b", true, &[]),
                    work("j-1", false, &[]),
                    work("j-n", false, &[]),
                ],
                vec![],
            ],
            vec![Landing::NotLanded(
                "another landing changed the same lines".into(),
            )],
        );
        steps.queue = vec![Item::queued("j-1", "t"), Item::queued("j-2", "t")];
        let report = drain(&steps, limits(), &Quiet).unwrap();
        // j-b is not retried (no `run`), j-1 belongs to the wave that just ran, and j-n was not landed.
        assert_eq!(
            steps.calls(),
            ["land_once j-n", "read", "read", "read", "read"]
        );
        assert_eq!(report.landed, 0);
    }
}
