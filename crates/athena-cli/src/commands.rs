//! One handler per `athena` subcommand with a body of any size. `run` in `main.rs` destructures the parsed
//! command and calls these; each returns the exit code.

use super::*;
use std::path::Path;

pub(crate) fn ask(
    request: Vec<String>,
    yes: bool,
    later: bool,
    force: bool,
    json: bool,
) -> Result<u8> {
    let athena = open(true)?;
    // The hand guard reads the line the request would join before anything is queued or read. `--force` goes
    // past it and the override is recorded once the job exists.
    let overridden = athena.guard_hand_ask(&request.join(" "), force)?;
    if later {
        let (job, commit) = athena.queue(&request.join(" "))?;
        if let Some(o) = &overridden {
            athena.record_override(o, &job, &Terminal);
        }
        if json {
            print_json(&serde_json::json!({
                "job": job.as_str(),
                "state": "queued",
                "commit": commit,
            }))?;
        } else {
            print!("{}", display::queued(job.as_str(), &commit));
        }
        return Ok(0);
    }
    let text = request.join(" ");
    // With `--yes` the detach decision is made before anything is read: the request is recorded as a queued
    // job and a detached worker reads and runs it, so the reading is not tied to this process either.
    if let Some(code) = detach_queued(&athena, yes, json, || {
        let (job, _) = athena.queue_to_run(&text)?;
        if let Some(o) = &overridden {
            athena.record_override(o, &job, &Terminal);
        }
        Ok(job)
    })? {
        return Ok(code);
    }
    let proposal = athena.ask(&text, &Terminal)?;
    if let Some(o) = &overridden {
        athena.record_override(o, &proposal.job, &Terminal);
    }
    show_proposal(&athena, proposal, yes, json)
}

pub(crate) fn retry(job: String, yes: bool, force: bool, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let note = |from_introspection: bool| {
        if !from_introspection {
            eprintln!(
                "job {job} has no introspection record with a proposed request; retrying as 'try again on' does, from its request and findings"
            );
        }
    };
    if let Some(code) = detach_queued(&athena, yes, json, || {
        let (queued, _, from_introspection, overridden) =
            athena.queue_retry_by_hand(&job, force, &Terminal)?;
        if let Some(o) = &overridden {
            athena.record_override(o, &queued, &Terminal);
        }
        note(from_introspection);
        Ok(queued)
    })? {
        return Ok(code);
    }
    let (proposal, from_introspection, overridden) =
        athena.retry_by_hand(&job, force, &Terminal)?;
    if let Some(o) = &overridden {
        athena.record_override(o, &proposal.job, &Terminal);
    }
    note(from_introspection);
    show_proposal(&athena, proposal, yes, json)
}

pub(crate) fn propose(json: bool) -> Result<u8> {
    let athena = open(true)?;
    let generated = athena.propose(&Terminal)?;
    if json {
        print_json(&serde_json::json!({
            "proposals": generated.proposals,
            "refused": generated.refusals.iter().map(|r| serde_json::json!({
                "failure_class": r.failure_class,
                "reasons": r.reasons,
            })).collect::<Vec<_>>(),
        }))?;
    }
    Ok(0)
}

pub(crate) fn score_jev(cut: Option<String>, derive: bool, json: bool) -> Result<u8> {
    let cut = cut
        .map(|text| {
            text.parse::<jiff::Timestamp>().map_err(|e| {
                anyhow::anyhow!(
                    "--cut {text:?} is not an RFC 3339 time such as 2026-10-01T00:00:00Z: {e}"
                )
            })
        })
        .transpose()?;
    let athena = open(derive)?;
    let derivation = derive.then(|| athena.derive_labels()).transpose()?;
    let mut report = athena.score_jev(cut)?;
    report.derivation = derivation;
    if json {
        print_json(&report)?;
    } else {
        print!("{}", display::jev_score(&report));
    }
    Ok(0)
}

pub(crate) fn review(
    id: String,
    right: bool,
    class: Option<String>,
    new_class: Option<String>,
    description: Option<String>,
    note: Option<String>,
    json: bool,
) -> Result<u8> {
    let verdict = athena_core::review::Verdict::from_flags(
        right,
        class.as_deref(),
        new_class.as_deref(),
        description.as_deref(),
    )?;
    let athena = open(true)?;
    let review = athena.review(&id, &verdict, note.as_deref())?;
    if json {
        print_json(&review)?;
    } else {
        print!("{}", display::review(&review));
    }
    Ok(0)
}

pub(crate) fn reject_proposal(id: String, why: String, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let rejected = athena.reject_proposal(&id, &why)?;
    if json {
        print_json(&rejected)?;
    } else {
        println!(
            "rejected {}; it is not proposed again until new cases arrive",
            rejected.id
        );
    }
    Ok(0)
}

pub(crate) fn reject_work(id: String, why: String, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let rejected = athena.reject_work(&id, &why)?;
    if json {
        print_json(&rejected)?;
    } else {
        println!("rejected work item {}", rejected.work_item);
    }
    Ok(0)
}

pub(crate) fn audience(url: Option<String>, reader: Option<String>, json: bool) -> Result<u8> {
    let athena = open(true)?;
    warn_if_stale(&athena);
    let mut target = athena_core::audience::Target::explainer();
    if let Some(url) = url {
        target.url = url;
    }
    if let Some(reader) = reader {
        target.audience = reader;
    }
    let Some(rated) = athena.audience(&athena_core::audience::LivePage, &target)? else {
        return Ok(0);
    };
    if json {
        print_json(&serde_json::json!({
            "rating": rated.rating,
            "work_item": rated.work_item,
        }))?;
    } else {
        println!(
            "{}/5 from a {} reading {}",
            rated.rating.rating, rated.rating.audience, rated.rating.target
        );
        for f in &rated.rating.findings {
            println!("  - {} (evidence: {})", f.text, f.source);
        }
        if let Some(item) = &rated.work_item {
            println!("queued work item {}: {}", item.id, item.title);
        }
    }
    Ok(0)
}

pub(crate) fn audit(job: String, json: bool) -> Result<u8> {
    let athena = open(true)?;
    warn_if_stale(&athena);
    // The mistake report does not depend on a job audit: it prints when none is produced, and when the
    // audit errors.
    let mistakes = athena.mistakes()?;
    let audited = match athena.audit(&job) {
        Ok(audited) => audited,
        Err(error) => {
            if json {
                print_json(&serde_json::json!({ "mistakes": mistakes }))?;
            } else {
                print!("{}", display::mistakes(&mistakes));
            }
            return Err(error);
        }
    };
    if json {
        print_json(&serde_json::json!({
            "mistakes": mistakes,
            "audit": audited.as_ref().map(|a| &a.audit),
            "invocation": audited.as_ref().map(|a| a.invocation_path()),
        }))?;
    } else {
        print!("{}", display::audit_report(&mistakes, audited.as_ref()));
    }
    Ok(0)
}

pub(crate) fn hestia_review(json: bool) -> Result<u8> {
    let report = open(true)?.error_review_backfill(&Terminal)?;
    if json {
        print_json(&report)?;
    } else {
        print!("{}", report.render());
    }
    Ok(0)
}

pub(crate) fn hestia(action: HestiaAction) -> Result<u8> {
    let (sweep, json) = match action {
        HestiaAction::Review { json, .. } => return hestia_review(json),
        HestiaAction::Sweep { json } => {
            let athena = open(true)?;
            let sweep =
                athena.hestia_sweep_with(&athena_core::hestia::default_checks(), &Terminal)?;
            (Some(sweep), json)
        }
        HestiaAction::Last { json } => (open(false)?.last_sweep()?, json),
    };
    if json {
        print_json(&sweep)?;
    } else {
        print!("{}", athena_cli::hestia_report(sweep.as_ref()));
    }
    Ok(0)
}

pub(crate) fn measure_build(json: bool) -> Result<u8> {
    let measurement = open(true)?.measure_build(&athena_core::disk::CargoBuild, &Terminal)?;
    if json {
        print_json(&measurement)?;
    }
    Ok(0)
}

pub(crate) fn check_proposal(id: String, candidate: PathBuf) -> Result<u8> {
    let athena = open(false)?;
    let text = std::fs::read_to_string(&candidate)?;
    let problems = athena.check_proposal(&id, &text)?;
    for problem in &problems {
        println!("  - {problem}");
    }
    if problems.is_empty() {
        println!("{} applies proposal {id}", candidate.display());
    }
    Ok(if problems.is_empty() { 0 } else { 2 })
}

pub(crate) fn correct(job: String, line: Vec<String>, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let proposal = athena.correct(&job, &line.join(" "), &Terminal)?;
    if json {
        print_json(&proposal_json(&proposal))?;
        return Ok(0);
    }
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        return prompt_loop(&athena, proposal);
    }
    if let Some(r) = &proposal.reading {
        print!("{}", display::reading(proposal.job.as_str(), r, false));
    }
    print!("{}", display::follow_up(&proposal));
    Ok(0)
}

pub(crate) fn priority(job: String, level: String, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let (id, priority) = athena.set_priority(&job, &level)?;
    if json {
        print_json(&serde_json::json!({ "job": id.as_str(), "priority": priority }))?;
    } else {
        println!("{id} is now {} priority", priority.as_str());
    }
    Ok(0)
}

pub(crate) fn hold(job: String, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let id = athena.set_hold(&job)?;
    if json {
        print_json(&serde_json::json!({ "job": id.as_str(), "on_hold": true }))?;
    } else {
        println!("{id} is now on hold; `athena release {id}` lifts it");
    }
    Ok(0)
}

pub(crate) fn release(job: String, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let id = athena.release_hold(&job)?;
    if json {
        print_json(&serde_json::json!({ "job": id.as_str(), "on_hold": false }))?;
    } else {
        println!("{id} is released");
    }
    Ok(0)
}

pub(crate) fn focus(text: Option<String>, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let current = match text {
        Some(text) => Some(athena.set_focus(&text)?),
        None => athena.focus()?,
    };
    match (current, json) {
        (Some(focus), true) => print_json(&focus)?,
        (Some(focus), false) => println!("{}", focus.text),
        (None, true) => print_json(&serde_json::Value::Null)?,
        (None, false) => println!("no focus is set; set one with: athena focus \"<text>\""),
    }
    Ok(0)
}

pub(crate) fn go(job: String, json: bool) -> Result<u8> {
    let athena = open(true)?;
    warn_if_stale(&athena);
    go_and_report(&athena, &job, AcceptedBy::User, json)
}

pub(crate) fn land(job: String, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let report = athena.land_pr(
        &job,
        &athena_core::gh::GhCli,
        wiring::checks_poll(&std::thread::sleep),
        &Terminal,
    )?;
    if json {
        print_json(&report)?;
    } else {
        print!("{}", display::land_pr(&report));
    }
    // After a landing record, the attribution check; a pass writes a checkpoint. The note goes to
    // stderr so `--json` output stays whole, and nothing here changes the exit code.
    if report.link.state == athena_core::pr::LinkState::Landed
        && let Some(merged) = &report.link.merged_commit
        && matches!(athena.git.commit_exists(merged), Ok(true))
    {
        // A landing never checked that the running build can read the config it lands, so a new
        // field in the merged athena.toml surfaced later as a failed job. The merged commit is read,
        // not head, which may predate the merge.
        if let Some(note) = reinstall_note_after_landing(&athena.git, merged) {
            eprintln!("{note}");
        }
        if !ci_is_set() {
            match checkpoint_after_landing(&athena.git, merged, jiff::Timestamp::now()) {
                Ok(run) => eprint!("{}", checkpoint_note(&run)),
                Err(error) => eprintln!("checkpoint not written: {error}"),
            }
        }
    }
    Ok(land_pr_code(&report))
}

/// `athena drain`. Root cause of a drain that a time limit or a reclaimed container ended: the drain, Athena's
/// longest run, ran its whole loop in the process that launched it, so it lived exactly as long as that
/// process. It now starts a detached worker in its own session (the way a command that runs a job does,
/// [`detach_wanted`]) and returns at once; `--foreground`, `--json` and a worker itself run it in this process.
pub(crate) fn drain(budget: f64, rating_threshold: u8, job_limit: u32, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let build = format!("athena {}", wiring::version_string(&athena.build));
    let in_worker = drain_worker();
    if detach_wanted(
        foreground(),
        json,
        in_worker,
        athena_agent::nested_marker().is_some(),
        scratch_dir_set(),
    ) {
        let limits = drain::Limits {
            budget_usd: budget,
            target_rating: rating_threshold,
            max_jobs: job_limit,
        };
        return start_drain_worker(&athena, &build, &limits);
    }
    if !in_worker {
        eprintln!("{}", display::drain_foreground_notice(std::process::id()));
    }
    // One drain per state directory: this refuses a build older than the landed code and a second
    // live drain, and clears a stop left by an earlier run (unless this is the same drain carrying on
    // after its own rebuild). The pid file is removed when the run ends.
    let report = drain::guarded(
        athena.state.root(),
        &drain::RealProcs,
        &build,
        &|| athena.stale_build(),
        || {
            // `[parallel] max_concurrency` from the head commit's athena.toml; 1 is one job at a time.
            let max_concurrency =
                athena_core::capability::JobConfig::at(&athena.git, &athena.head()?)?
                    .config
                    .parallel
                    .max_concurrency;
            // After a landing that changed Athena's own code and a successful rebuild, the newly
            // installed binary carries on with the remaining budget and job limit, and the run's tallies
            // so far ride in the state directory so its summary covers the whole run. This returns only
            // if the re-exec failed.
            drain::run_pass(
                athena.state.root(),
                &Terminal,
                || {
                    drain::drain_concurrent(
                        &drain::RealSteps::live(&athena, &Terminal),
                        drain::Limits {
                            budget_usd: budget,
                            target_rating: rating_threshold,
                            max_jobs: job_limit,
                        },
                        &Terminal,
                        max_concurrency,
                    )
                },
                &|left| reexec(&drain_reexec_args(&left, json)),
            )
        },
    )?;
    if json {
        print_json(&report)?;
    } else {
        print!("{}", display::drain(&report));
    }
    Ok(if report.target_met() { 0 } else { 2 })
}

/// The arguments a drain that rebuilt itself runs the new binary with: [`drain::reexec_args`] and
/// `--foreground`. The new image has the same pid and owns the pid file, so it must stay in this process; a
/// detaching start would be refused by its own live pid file.
pub(crate) fn drain_reexec_args(left: &drain::Limits, json: bool) -> Vec<String> {
    let mut args = drain::reexec_args(left, json);
    args.push("--foreground".to_string());
    args
}

/// Hands the drain to a detached worker (`athena drain` in its own session, its output in `drain.log` in the
/// state directory) and returns once the worker owns the pid file: the drain then no longer depends on the
/// process, the time limit or the container that started it. The two refusals the drain makes first are made
/// here too, so they still show at once with exit 1. A worker that ends before the pid file shows it, with a
/// normal end (code 0 or 2: an empty queue, say), is a drain that finished at once, and this exits 0.
fn start_drain_worker(athena: &Athena, build: &str, limits: &drain::Limits) -> Result<u8> {
    let root = athena.state.root();
    drain::refuse_start(root, &drain::RealProcs, &|| athena.stale_build())?;
    let log = drain::log_file(root);
    // This drain's lines start here: an older run's lines for a reused pid are not read as its own.
    let offset = drain::log_len(&log);
    let binary = worker_binary(
        &athena.athena_bin,
        cfg!(target_os = "linux"),
        athena.athena_bin.exists(),
        &wiring::installed_binary(),
    );
    let cwd = std::env::current_dir()?;
    let pid = wiring::spawn_worker(
        &binary,
        &worker_arg0(&athena.athena_bin),
        &drain::reexec_args(limits, false),
        &cwd,
        &log,
        (drain::WORKER_ENV, "1"),
    )?;
    let waiting = drain::StopWait {
        poll: std::time::Duration::from_millis(50),
        ..drain::StopWait::new(None)
    };
    let started = format!("worker pid {pid} · drain · log {}", log.display());
    match drain::wait_for_start(root, &drain::RealProcs, pid, &waiting) {
        Ok(_) => {
            eprintln!("{}", display::drain_notice(pid, &log, build));
            println!("{started}");
            Ok(0)
        }
        Err(drain::NotStarted::Exited) => {
            let text = drain::log_since(&log, offset);
            let tail = drain::last_lines(&text, 10);
            if matches!(drain::worker_end_code(&text, pid), Some(0 | 2)) {
                eprintln!("{tail}");
                println!("{started}");
                Ok(0)
            } else {
                anyhow::bail!(
                    "the drain worker (pid {pid}) ended before it took the pid file, so no drain is running; its output in {}:\n{tail}",
                    log.display()
                )
            }
        }
        Err(drain::NotStarted::TooSlow(waited)) => anyhow::bail!(
            "the drain worker (pid {pid}) is running but has not taken the pid file within {}s; see {} (`athena drain-status` shows it if it does)",
            waited.as_secs(),
            log.display()
        ),
    }
}

pub(crate) fn plan(budget: f64, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let report = drain::plan(
        &drain::RealSteps::live(&athena, &Terminal),
        budget,
        &Terminal,
    )?;
    if json {
        print_json(&report)?;
    } else {
        print!("{}", display::plan(&report));
    }
    Ok(0)
}

pub(crate) fn drain_stop(wait: bool, timeout: Option<u64>) -> Result<u8> {
    let athena = open(false)?;
    let waiting = wait.then(|| drain::StopWait::new(timeout.map(std::time::Duration::from_secs)));
    let outcome = drain::stop_and_wait(
        athena.state.root(),
        &drain::RealProcs,
        waiting.as_ref(),
        &Terminal,
    )?;
    print!("{}", display::drain_stop(&outcome));
    Ok(match outcome {
        drain::StopOutcome::TimedOut(..) => 2,
        _ => 0,
    })
}

pub(crate) fn drain_status(json: bool) -> Result<u8> {
    let athena = open(false)?;
    let root = athena.state.root();
    let state = drain::drain_state(root, &drain::RealProcs);
    let stop_asked = drain::stop_file(root).exists();
    if json {
        print_json(&drain_status_json(&state, stop_asked))?;
    } else {
        print!("{}", display::drain_status(&state, stop_asked));
        if let Some(notice) = drain::dead_drain_notice(&athena, &drain::RealProcs)? {
            print!("{notice}");
        }
    }
    Ok(state.exit_code())
}

pub(crate) fn drain_restart(
    budget: f64,
    rating_threshold: u8,
    job_limit: u32,
    timeout: Option<u64>,
    json: bool,
) -> Result<u8> {
    let athena = open(false)?;
    let life = drain::RealLifecycle {
        athena: &athena,
        limits: drain::Limits {
            budget_usd: budget,
            target_rating: rating_threshold,
            max_jobs: job_limit,
        },
        json,
    };
    let waiting = drain::StopWait::new(timeout.map(std::time::Duration::from_secs));
    let outcome = drain::restart(&life, &waiting, &Terminal)?;
    print!("{}", display::drain_restart(&outcome));
    Ok(match outcome {
        drain::RestartOutcome::Started(_) => 0,
        drain::RestartOutcome::StillStopping(..) => 2,
    })
}

pub(crate) fn close(job: String, why: String, allow_legacy_usage: bool, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let closed = athena.close_with(&job, &why, allow_legacy_usage, &Terminal)?;
    if json {
        print_json(
            &serde_json::json!({ "job": closed.job.as_str(), "state": closed.state.as_str(), "commit": closed.commit }),
        )?;
    }
    Ok(0)
}

/// Handled before `open`: a snapshot is read on its own, with no repository.
pub(crate) fn status_snapshot(dir: PathBuf, json: bool) -> Result<u8> {
    let view = athena_core::snapshot::status(&dir)?;
    if json {
        print_json(&view)?
    } else {
        print!("{}", display::snapshot_status(&view))
    }
    Ok(0)
}

pub(crate) fn status(job: Option<String>, json: bool) -> Result<u8> {
    let athena = open(false)?;
    match job {
        Some(job) => {
            let trace = athena.trace(&job)?;
            if json {
                print_json(&trace)?
            } else {
                print!("{}", display::trace(&trace))
            }
        }
        None => {
            let view = athena.status_with_reconcile(&athena_core::gh::GhCli, &Terminal)?;
            if json {
                print_json(&view)?
            } else {
                print!("{}", display::status(&view));
                if let Some(notice) = drain::dead_drain_notice(&athena, &drain::RealProcs)? {
                    print!("{notice}");
                }
            }
        }
    }
    Ok(0)
}

pub(crate) fn intervene(args: athena_core::manage::InterveneArgs, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let done = athena.intervene(&args, &Terminal)?;
    if json {
        print_json(&serde_json::json!({
            "intervention": done.intervention,
            "commit": done.commit,
            "rescore": done.rescore,
        }))?;
    } else if let Some(s) = &done.rescore {
        println!("re-scored  {} · {}", s.job.as_str(), display::score_line(s));
    }
    Ok(0)
}

pub(crate) fn restart(args: athena_core::manage::RestartArgs, json: bool) -> Result<u8> {
    let athena = open(true)?;
    let (restart, commit) = athena.restart(&args, &Terminal)?;
    if json {
        print_json(&serde_json::json!({ "restart": restart, "commit": commit }))?;
    }
    Ok(0)
}

/// The options of `athena check`, as parsed.
pub(crate) struct CheckOptions {
    pub(crate) history: bool,
    pub(crate) pr_head: Option<Vec<String>>,
    pub(crate) attribution: bool,
    pub(crate) host_rules: bool,
    pub(crate) full_replay: bool,
    pub(crate) no_checkpoint: bool,
    pub(crate) json: bool,
}

pub(crate) fn check(options: CheckOptions) -> Result<u8> {
    let CheckOptions {
        history,
        pr_head,
        attribution,
        host_rules,
        full_replay,
        no_checkpoint,
        json,
    } = options;
    let athena = open(false)?;
    if host_rules {
        let url = athena.git.run(["remote", "get-url", "origin"])?;
        let (text, code) = host_rules_command(&athena_core::gh::GhCli, &url, json)?;
        print!("{text}");
        return Ok(code);
    }
    if attribution {
        use athena_gate::attribution::{Mode, Options, run_check};
        let tip = athena
            .git
            .head()?
            .ok_or_else(|| anyhow::anyhow!("the repository has no commits"))?;
        let no_write = no_write_reason(
            no_checkpoint,
            ci_is_set(),
            athena.git.current_branch()?.as_deref(),
        );
        let mode = if full_replay {
            Mode::FullReplay
        } else {
            Mode::Incremental
        };
        let options = Options::new(mode, no_write.is_none());
        let run = run_check(&athena.git, &tip, jiff::Timestamp::now(), &options)?;
        if json {
            print_json(&run_json(&run, no_write))?;
        } else {
            print!("{}", run_text(&run, no_write));
        }
        return Ok(if run.report.passed() { 0 } else { 2 });
    }
    if let Some(range) = pr_head {
        let report = athena_core::pr_check::check_pr_head(&athena.git, &range[0], &range[1])?;
        if json {
            print_json(&serde_json::json!({
                "base": report.base,
                "head": report.head,
                "commits": report.commits.len(),
                "passed": report.passed(),
                "offences": report.offences.iter().map(|o| serde_json::json!({
                    "sha": o.sha,
                    "reason": o.reason,
                })).collect::<Vec<_>>(),
            }))?;
        } else {
            print!("{}", display::pr_head_report(&report));
        }
        return Ok(if report.passed() { 0 } else { 2 });
    }
    let report = if history {
        athena.check_history()?
    } else {
        athena.check_working()?
    };
    if json {
        print_json(&serde_json::json!({
            "commits": report.commits,
            "records": report.records,
            "violations": report.violations.iter().map(|v| v.to_string()).collect::<Vec<_>>(),
        }))?;
    } else {
        for v in &report.violations {
            println!("  - {v}");
        }
        for note in &report.notes {
            println!("note: {note}");
        }
        if history {
            println!(
                "checked {} commits and {} record files: {} violation(s)",
                report.commits,
                report.records,
                report.violations.len()
            );
        } else {
            println!(
                "checked {} record files at HEAD: {} violation(s)",
                report.records,
                report.violations.len()
            );
        }
    }
    Ok(if report.violations.is_empty() { 0 } else { 2 })
}

pub(crate) fn backtest(json: bool) -> Result<u8> {
    let report = athena_cli::backtest::run(&std::env::current_dir()?)?;
    if json {
        print_json(&report)?;
    } else {
        print!("{}", athena_cli::backtest::render(&report));
    }
    Ok(if report.passed() { 0 } else { 2 })
}

pub(crate) fn strategy(json: bool) -> Result<u8> {
    let report = athena_cli::strategy::run(&std::env::current_dir()?)?;
    if json {
        print_json(&report)?;
    } else {
        print!("{}", athena_cli::strategy::render(&report));
    }
    Ok(if report.errors.is_empty() { 0 } else { 2 })
}

pub(crate) fn check_reading(request: PathBuf, reading: PathBuf) -> Result<u8> {
    let (line, code) = check_reading_command(&request, &reading)?;
    println!("{line}");
    Ok(code)
}

pub(crate) fn stop() -> Result<u8> {
    let athena = open(false)?;
    let n = athena.stop()?;
    println!(
        "kill switch on: terminated {n} process group(s); new agents and checks are blocked until `athena start`"
    );
    Ok(0)
}

pub(crate) fn start() -> Result<u8> {
    let athena = open(false)?;
    let was = athena.start_with(&Terminal)?;
    println!(
        "{}",
        if was {
            "kill switch off: new work may start"
        } else {
            "the kill switch was already off"
        }
    );
    Ok(0)
}

/// The variable that marks a detached job worker: `user` or `flag`, the `AcceptedBy` the starting command
/// recorded. `main` reads it only for the `go` subcommand, so a stray copy in a child's environment changes
/// no other command.
pub(crate) const WORKER_ENV: &str = "ATHENA_JOB_WORKER";

static FOREGROUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WORKER: std::sync::OnceLock<AcceptedBy> = std::sync::OnceLock::new();

/// Records the global `--foreground` flag, once, after the command line is parsed.
pub(crate) fn set_foreground(on: bool) {
    FOREGROUND.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the caller asked for the job to run in this process (`--foreground`).
pub(crate) fn foreground() -> bool {
    FOREGROUND.load(std::sync::atomic::Ordering::Relaxed)
}

/// Marks this process as a detached job worker that carries `accepted_by`.
pub(crate) fn set_worker(accepted_by: AcceptedBy) {
    let _ = WORKER.set(accepted_by);
}

/// The `AcceptedBy` of the starting command when this process is a detached job worker, else `None`.
pub(crate) fn worker() -> Option<AcceptedBy> {
    WORKER.get().copied()
}

/// The `AcceptedBy` a worker marker value names; any other value is no marker.
pub(crate) fn parse_worker(value: &str) -> Option<AcceptedBy> {
    match value {
        "user" => Some(AcceptedBy::User),
        "flag" => Some(AcceptedBy::Flag),
        _ => None,
    }
}

/// The marker value that carries `accepted_by` to a worker.
pub(crate) fn worker_value(accepted_by: AcceptedBy) -> &'static str {
    match accepted_by {
        AcceptedBy::User => "user",
        AcceptedBy::Flag => "flag",
    }
}

static DRAIN_WORKER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a drain worker marker value marks a worker: only `1` does, so any other value is no marker.
pub(crate) fn drain_worker_marker(value: Option<&str>) -> bool {
    value == Some("1")
}

/// Marks this process as a detached drain worker.
pub(crate) fn set_drain_worker() {
    DRAIN_WORKER.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether this process is a detached drain worker (see [`drain::WORKER_ENV`]).
pub(crate) fn drain_worker() -> bool {
    DRAIN_WORKER.load(std::sync::atomic::Ordering::Relaxed)
}

/// The drain worker marker in this process's environment.
pub(crate) fn drain_worker_env() -> bool {
    drain_worker_marker(std::env::var(drain::WORKER_ENV).ok().as_deref())
}

/// Whether `ATHENA_SCRATCH_DIR` names a persistent scratch directory, which lets a nested run detach.
pub(crate) fn scratch_dir_set() -> bool {
    std::env::var_os("ATHENA_SCRATCH_DIR").is_some_and(|v| !v.is_empty())
}

/// The worker marker in this process's environment, if it parses.
pub(crate) fn worker_marker() -> Option<AcceptedBy> {
    std::env::var(WORKER_ENV)
        .ok()
        .and_then(|value| parse_worker(&value))
}

/// Whether a command that runs a proposed job hands it to a detached worker instead of running it here.
/// It does unless the caller asked for the foreground, wants one `--json` value (which holds the final
/// state, and a detached start has none), is itself a worker (which must not detach again), or runs under the
/// nested marker without a persistent scratch directory (every process gets its own throwaway copy of the
/// state, so a second process would not see the job).
pub(crate) fn detach_wanted(
    foreground: bool,
    json: bool,
    in_worker: bool,
    nested: bool,
    scratch_dir_set: bool,
) -> bool {
    !foreground && !json && !in_worker && (!nested || scratch_dir_set)
}

/// The binary a worker is started from. On Linux that is the running image (`/proc/self/exe`): the path
/// `current_exe` reports ends in ` (deleted)` when a rebuild replaced the file during a long read, and cannot
/// be run. Elsewhere it is `athena_bin` if it exists, else the installed binary.
pub(crate) fn worker_binary(
    athena_bin: &Path,
    is_linux: bool,
    athena_bin_exists: bool,
    installed: &Path,
) -> PathBuf {
    if is_linux {
        PathBuf::from("/proc/self/exe")
    } else if athena_bin_exists {
        athena_bin.to_path_buf()
    } else {
        installed.to_path_buf()
    }
}

/// The name the worker shows as its own (`argv[0]`): the file name of `athena_bin`, without the
/// ` (deleted)` that Linux adds to a replaced file.
pub(crate) fn worker_arg0(athena_bin: &Path) -> String {
    let name = athena_bin.file_name().map_or_else(
        || "athena".to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    name.strip_suffix(" (deleted)").unwrap_or(&name).to_string()
}

/// Makes this process the leader of a new session, so a hangup or a signal sent to the caller's session or
/// process group does not reach it.
pub(crate) fn become_session_leader() -> Result<u32> {
    let pid = rustix::process::setsid().map_err(|e| anyhow::anyhow!("setsid failed: {e}"))?;
    Ok(pid.as_raw_nonzero().get() as u32)
}

/// The session id of this process.
pub(crate) fn session_id() -> Option<u32> {
    rustix::process::getsid(None)
        .ok()
        .map(|pid| pid.as_raw_nonzero().get() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detach_wanted_table() {
        // (foreground, json, in_worker, nested, scratch_dir_set) -> detach
        let cases = [
            ((false, false, false, false, false), true),
            ((true, false, false, false, false), false),
            ((false, true, false, false, false), false),
            ((false, false, true, false, false), false),
            ((false, false, false, true, false), false),
            ((false, false, false, true, true), true),
            ((false, false, false, false, true), true),
            ((true, false, false, true, true), false),
            ((false, true, false, true, true), false),
            ((false, false, true, true, true), false),
        ];
        for ((foreground, json, in_worker, nested, scratch), want) in cases {
            assert_eq!(
                detach_wanted(foreground, json, in_worker, nested, scratch),
                want,
                "foreground {foreground}, json {json}, in_worker {in_worker}, nested {nested}, scratch {scratch}"
            );
        }
    }

    #[test]
    fn drain_detach_inputs() {
        // The inputs `drain` gives `detach_wanted`: (foreground, json, in_worker, nested, scratch) -> detach.
        let cases = [
            // A plain drain starts a detached worker, and so does a nested one with a scratch directory.
            ((false, false, false, false, false), true),
            ((false, false, false, true, true), true),
            // `--foreground`, `--json`, a worker itself and a nested run without a scratch directory
            // run the drain in this process.
            ((true, false, false, false, false), false),
            ((false, true, false, false, false), false),
            ((false, false, true, false, false), false),
            ((false, false, false, true, false), false),
            ((true, true, true, true, true), false),
        ];
        for ((foreground, json, in_worker, nested, scratch), want) in cases {
            assert_eq!(
                detach_wanted(foreground, json, in_worker, nested, scratch),
                want,
                "foreground {foreground}, json {json}, in_worker {in_worker}, nested {nested}, scratch {scratch}"
            );
        }
    }

    #[test]
    fn the_notices_for_the_in_process_cases_say_the_work_ends_with_its_launcher_and_how_to_resume()
    {
        // Every input of `detach_wanted` that keeps the work in this process: foreground, json, a worker, and
        // a nested run without a scratch directory. Their notices say the work ends with its launcher and how
        // to resume it.
        let cases = [
            (true, false, false, false, false),
            (false, true, false, false, false),
            (false, false, true, false, false),
            (false, false, false, true, false),
        ];
        let q = athena_data::records::Quantiles::new(1.0, 5.0, 60.0).unwrap();
        for (foreground, json, in_worker, nested, scratch) in cases {
            assert!(
                !detach_wanted(foreground, json, in_worker, nested, scratch),
                "foreground {foreground}, json {json}, in_worker {in_worker}, nested {nested}"
            );
            for notice in [
                display::foreground_notice("20261010-153012-k7q2", 4242, &q),
                display::reading_foreground_notice(),
            ] {
                for needle in [
                    "ends with its launcher",
                    "athena retry",
                    "athena drain",
                    "Run without `--foreground`",
                ] {
                    assert!(
                        notice.contains(needle),
                        "{needle:?} missing from:\n{notice}"
                    );
                }
            }
        }
    }

    #[test]
    fn drain_worker_marker_reads_only_the_value_one() {
        assert!(drain_worker_marker(Some("1")));
        for other in [
            None,
            Some(""),
            Some("0"),
            Some("true"),
            Some("user"),
            Some("flag"),
            Some("1 "),
        ] {
            assert!(!drain_worker_marker(other), "{other:?}");
        }
        // A job worker marker is not a drain worker marker, and the other way round.
        assert_ne!(drain::WORKER_ENV, WORKER_ENV);
        assert_eq!(parse_worker("1"), None);
    }

    #[test]
    fn drain_reexec_args_keep_the_run_in_process() {
        let limits = drain::Limits {
            budget_usd: 3.5,
            target_rating: 4,
            max_jobs: 9,
        };
        for json in [false, true] {
            let args = drain_reexec_args(&limits, json);
            assert_eq!(args[0], "drain");
            assert_eq!(args.last().map(String::as_str), Some("--foreground"));
            assert_eq!(&args[..args.len() - 1], drain::reexec_args(&limits, json));
            assert_eq!(args.iter().any(|a| a == "--json"), json);
        }
    }

    #[test]
    fn worker_marker_parses_user_and_flag_and_ignores_other_values() {
        assert_eq!(parse_worker("user"), Some(AcceptedBy::User));
        assert_eq!(parse_worker("flag"), Some(AcceptedBy::Flag));
        for other in ["", "1", "true", "User", "yes", "user "] {
            assert_eq!(parse_worker(other), None, "{other:?}");
        }
        for accepted_by in [AcceptedBy::User, AcceptedBy::Flag] {
            assert_eq!(parse_worker(worker_value(accepted_by)), Some(accepted_by));
        }
    }

    #[test]
    fn worker_binary_prefers_proc_self_exe_on_linux_and_falls_back_elsewhere() {
        let bin = Path::new("/opt/athena (deleted)");
        let installed = Path::new("/home/x/bin/athena");
        assert_eq!(
            worker_binary(bin, true, false, installed),
            PathBuf::from("/proc/self/exe")
        );
        assert_eq!(
            worker_binary(bin, false, true, installed),
            PathBuf::from(bin)
        );
        assert_eq!(
            worker_binary(bin, false, false, installed),
            PathBuf::from(installed)
        );
        assert_eq!(worker_arg0(bin), "athena");
        assert_eq!(worker_arg0(Path::new("/x/athena")), "athena");
    }
}
