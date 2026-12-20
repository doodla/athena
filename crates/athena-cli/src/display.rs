//! What people see: the reading, the result of a run, the state of the work, and a job's trace
//! (design §3.2, §3.4, §3.6). Agents use `--json` for the same views.

use athena_core::gate_counts::GateCount;
use athena_core::reading::Proposal;
use athena_core::run::Finished;
use athena_core::status::{
    ClassSpecialization, JobTrace, KeepRule, KeepVerdict, LaterHarm, PlanningCost, PlanningGroup,
    ProducerSettingStats, SPECIALIZATION_MIN_JOBS, SpecializationVerdict, StatusView,
};
use athena_data::records::{
    CriterionKind, DeliverableAction, Forecast, OutcomeState, Quantiles, Reading, Score,
};
use std::fmt::Write;
use std::path::Path;

/// The result of `athena check --pr-head`: one line per offending commit (its sha and why), then a summary.
pub fn pr_head_report(report: &athena_core::pr_check::PrReport) -> String {
    let mut out = String::new();
    for o in &report.offences {
        let _ = writeln!(out, "  - {}: {}", o.sha, o.reason);
    }
    let verdict = if report.passed() { "pass" } else { "FAIL" };
    let _ = writeln!(
        out,
        "pr-head {verdict}: {} commit(s) between {} and {}, {} offending",
        report.commits.len(),
        report.base,
        report.head,
        report.offences.len()
    );
    out
}

/// The result of `athena check --host-rules`: the per-rule report, then either one line saying every required
/// rule is in force or one line per required rule that is not.
pub fn host_rules_report(results: &[athena_core::host_rules::BranchRules]) -> String {
    let mut out = athena_core::host_rules::render(results);
    let missing = athena_core::host_rules::missing_required(results);
    if missing.is_empty() {
        out.push_str("host rules: all required rules are in force\n");
    } else {
        for line in &missing {
            let _ = writeln!(out, "  - required rule not in force: {line}");
        }
        let _ = writeln!(
            out,
            "host rules FAIL: {} required rule(s) not in force",
            missing.len()
        );
    }
    out
}

/// The result of `athena check --attribution`: one line per finding naming the commit, a notice per pending
/// commit, then a summary (docs/design/records-history.md §5.2, §6, §10; D111).
pub fn attribution_report(report: &athena_gate::attribution::AttributionReport) -> String {
    let mut out = String::new();
    for p in &report.pending {
        let _ = writeln!(
            out,
            "  - notice: {} is pending reconciliation (landing-intent written {})",
            p.commit, p.intent_at
        );
    }
    for f in &report.findings {
        match &f.commit {
            Some(commit) => {
                let _ = writeln!(out, "  - {} {commit}: {}", f.kind.label(), f.detail);
            }
            None => {
                let _ = writeln!(out, "  - {}: {}", f.kind.label(), f.detail);
            }
        }
    }
    let verdict = if report.passed() { "pass" } else { "FAIL" };
    let _ = writeln!(
        out,
        "attribution {verdict}: {} commit(s) judged, {} attributed, {} pending, {} finding(s)",
        report.checked,
        report.attributed.len(),
        report.pending.len(),
        report.findings.len()
    );
    out
}

/// The same report as JSON, for `athena check --attribution --json`.
pub fn attribution_json(report: &athena_gate::attribution::AttributionReport) -> serde_json::Value {
    serde_json::json!({
        "base": report.base,
        "checked": report.checked,
        "passed": report.passed(),
        "attributed": report.attributed,
        "pending": report.pending.iter().map(|p| serde_json::json!({
            "commit": p.commit,
            "intent_at": p.intent_at.to_string(),
        })).collect::<Vec<_>>(),
        "findings": report.findings.iter().map(|f| serde_json::json!({
            "kind": f.kind.label(),
            "commit": f.commit,
            "detail": f.detail,
        })).collect::<Vec<_>>(),
    })
}

fn pct(p: f64) -> String {
    format!("{:.0}%", p * 100.0)
}

fn usd(x: f64) -> String {
    if x < 0.01 {
        format!("${x:.4}")
    } else {
        format!("${x:.2}")
    }
}

/// Planning rounds and cost per landed job, before and after the first resumed planning. Each figure is a mean
/// over the retry chain behind a landed job, with the landed job's own beside it; all measured from records.
fn planning_cost_lines(p: &PlanningCost) -> String {
    let group = |g: &PlanningGroup| {
        if g.jobs == 0 {
            "no landed jobs".to_string()
        } else {
            format!(
                "{} landed · {:.1} rounds, {} per job (own {:.1}, {})",
                g.jobs,
                g.mean_rounds,
                usd(g.mean_cost_usd),
                g.own_mean_rounds,
                usd(g.own_mean_cost_usd)
            )
        }
    };
    let mut out = String::new();
    let _ = writeln!(
        out,
        "planning    per landed job, measured from records (the whole retry chain, planner and critic)"
    );
    let _ = writeln!(out, "            before: {}", group(&p.before));
    match &p.first_resumed {
        Some((job, at)) => {
            let _ = writeln!(
                out,
                "            after:  {} · since the first resumed planning ({job}, {at})",
                group(&p.after)
            );
        }
        None => {
            let _ = writeln!(out, "            after:  no planning has resumed yet");
        }
    }
    out
}

/// First-pass verification rate, landed share and cost per landed job for each producer model and effort. A
/// figure with nothing to divide by reads "n/a", never a rate or a cost.
fn producer_settings_lines(settings: &[ProducerSettingStats]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "producers   by model and effort, measured from records (first-pass verification, landed share, cost per landed job)"
    );
    for s in settings {
        let first_pass = s.first_pass_rate.map_or("n/a".to_string(), |r| {
            format!("{} ({} of {})", pct(r), s.first_pass, s.verified)
        });
        let cost = s.cost_per_landed_usd.map_or("n/a".to_string(), usd);
        let _ = writeln!(
            out,
            "            {} · {}: {} jobs · first-pass {first_pass} · landed {} ({} of {}) · cost per landed job {cost}",
            s.model,
            s.effort,
            s.jobs,
            pct(s.landed_share),
            s.landed,
            s.jobs
        );
    }
    out
}

/// Per class of work, each producer setting with its jobs, first-pass rate and landed share, and whether a
/// non-default setting beat the class's most-used one. Empty when there are no classes.
fn specialization_lines(classes: &[ClassSpecialization]) -> String {
    let mut out = String::new();
    if classes.is_empty() {
        return out;
    }
    let _ = writeln!(
        out,
        "specialization   per class of work, producer settings against the most-used one (flagged from {SPECIALIZATION_MIN_JOBS} jobs)"
    );
    for c in classes {
        let verdict = match &c.verdict {
            SpecializationVerdict::Helps { model, effort } => {
                format!("specialization helps: {model} · {effort} beat the default")
            }
            SpecializationVerdict::NotEnoughJobs => "not enough jobs".to_string(),
            SpecializationVerdict::NoBetterSetting => "no better setting".to_string(),
        };
        let _ = writeln!(
            out,
            "            {}: {verdict} (default {} · {})",
            c.class, c.baseline_model, c.baseline_effort
        );
        for s in &c.settings {
            let first_pass = s.first_pass_rate.map_or("n/a".to_string(), |r| {
                format!("{} ({} of {})", pct(r), s.first_pass, s.verified)
            });
            let _ = writeln!(
                out,
                "              {} · {}: {} jobs · first-pass {first_pass} · landed {} ({} of {})",
                s.model,
                s.effort,
                s.jobs,
                pct(s.landed_share),
                s.landed,
                s.jobs
            );
        }
    }
    out
}

/// Each gate (a failed check or an admission rule) with the jobs it ended and the times a later try landed the
/// same change it had ended, most overruled first (the order `gate_counts` returns).
fn gate_counts_lines(gates: &[GateCount]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "gates       ended / overruled (a later try landed the same change), most overruled first"
    );
    for g in gates {
        let _ = writeln!(
            out,
            "            {}: ended {} · overruled {}",
            g.gate, g.ends, g.disagreements
        );
    }
    out
}

/// The landings later cited as the cause of a failure, a revert or a fix job, one line each for planned and
/// unplanned jobs, beside the landed share of the same group (job-planning.md section 9, D143).
fn later_harm_lines(h: &LaterHarm) -> String {
    let mut out = String::from(
        "            landings later cited as the cause of a failure, revert or fix job:\n",
    );
    for (name, g) in [("planned", &h.planned), ("unplanned", &h.unplanned)] {
        let share = g.share.map_or("n/a".to_string(), pct);
        let _ = writeln!(
            out,
            "              {name:<9} {} of {} landings cited ({} failure · {} revert · {} fix) · {} of {} jobs landed ({share})",
            g.cited, g.landed, g.failures, g.reverts, g.fixes, g.landed, g.jobs
        );
    }
    out
}

/// Hestia's recurring duties (hestia.md section 13): one line each with the cadence, the last run, the next due
/// point and an OVERDUE mark when the next sweep would run the duty. Empty when there are none.
fn duties_lines(duties: &[athena_core::hestia::DutyStanding]) -> String {
    let mut out = String::new();
    for (i, d) in duties.iter().enumerate() {
        let label = if i == 0 { "duties" } else { "" };
        let last = d
            .last_run
            .map_or_else(|| "never".to_string(), |at| at.to_string());
        let failed = d
            .last_failed_at
            .map(|at| format!(" · last attempt failed {at}"))
            .unwrap_or_default();
        let mark = if d.overdue { " · OVERDUE" } else { "" };
        let _ = writeln!(
            out,
            "{label:<11} {} ({}) · last run {last}{failed} · next due {}{mark}",
            d.id, d.cadence, d.next_due
        );
    }
    out
}

/// The job-planning keep rule (job-planning.md section 9, D110): the measures, and a BREACH line with the
/// numbers when planning is below the baseline or is to be turned off.
fn keep_rule_lines(k: &KeepRule) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "keep rule   {} of {} planned jobs landed ({}) · baseline {}",
        k.landed,
        k.planned,
        pct(k.share),
        pct(k.baseline_share)
    );
    let cost = k.cost_per_landed_usd.map_or("n/a".to_string(), usd);
    let rate = k.first_round_accept_rate.map_or("n/a".to_string(), |r| {
        format!(
            "{} ({} of {})",
            pct(r),
            k.first_round_accepted,
            k.first_round_planned
        )
    });
    let _ = writeln!(
        out,
        "            cost per landed job {cost} · first-round accept rate {rate}"
    );
    out.push_str(&later_harm_lines(&k.later_harm));
    let numbers = format!(
        "{} of {} planned jobs landed ({}), baseline {}, cost per landed job {cost}",
        k.landed,
        k.planned,
        pct(k.share),
        pct(k.baseline_share)
    );
    match k.verdict {
        KeepVerdict::Breach => {
            let _ = writeln!(
                out,
                "            BREACH: planning is below the keep rule: {numbers}"
            );
        }
        KeepVerdict::TurnOff => {
            let _ = writeln!(
                out,
                "            BREACH: the keep rule says turn planning off: {numbers}"
            );
        }
        KeepVerdict::Keep | KeepVerdict::Inconclusive => {}
    }
    out
}

/// A duration in seconds, written for people.
pub fn duration(seconds: f64) -> String {
    let s = seconds.round() as u64;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => {
            if s.is_multiple_of(60) {
                format!("{}m", s / 60)
            } else {
                format!("{}m{:02}s", s / 60, s % 60)
            }
        }
        _ => format!("{}h{:02}m", s / 3600, (s % 3600) / 60),
    }
}

/// The notice printed when a command hands a whole job to a detached worker and returns: what runs, where, for
/// roughly how long, and how to check on it. `wall_time` is the reading's forecast, dispatch to the final
/// verdict; `worker_pid` is the worker, a session leader that outlives the command.
pub fn run_notice(job: &str, worker_pid: u32, log: &Path, wall_time: &Quantiles) -> String {
    format!(
        "athena runs the whole job {job} in a detached worker (pid {worker_pid}, its own session), so the job outlives this command and whatever launched it.\n\
         Estimate (from the reading's forecast, and it can run longer): {} typical, {} at the slow end, from dispatch to the final verdict.\n\
         The worker's output goes to {}. To check on it: `athena status` lists the job as `running` (`interrupted` if the worker died, or `proposed` with `worker ended` if it was refused before it started), or run `kill -0 {worker_pid}`.\n\
         A time-limited foreground or background launch ends the work with its launcher, so keep this default detached start. If the worker dies, `athena retry {job}` resumes the job. To wait for it here instead, use `athena go {job} --foreground`.",
        duration(wall_time.p50()),
        duration(wall_time.p90()),
        log.display(),
    )
}

/// The notice printed before a command runs a whole job in its own process (`--foreground`, or `--json`): what
/// it will do, for roughly how long, and how to check on it.
pub fn foreground_notice(job: &str, pid: u32, wall_time: &Quantiles) -> String {
    format!(
        "athena runs the whole job {job} here, in this process, in the foreground, until it ends.\n\
         Estimate (from the reading's forecast, and it can run longer): {} typical, {} at the slow end, from dispatch to the final verdict.\n\
         Process id (pid {pid}). To check on it: `athena status` lists the job as `running` (`interrupted` if the process died), or run `kill -0 {pid}`.\n\
         The job ends with its launcher: a caller that stops a foreground command at a time limit, or a container that is reclaimed, also stops the job. `athena retry {job}` or `athena drain` resumes it. Run without `--foreground` or `--json` to start a detached worker that outlives the caller.",
        duration(wall_time.p50()),
        duration(wall_time.p90()),
    )
}

/// The notice printed before a command reads a request and runs it in its own process (`--foreground`, or
/// `--json`, or a nested run without a scratch directory). The job has no id yet, so the notice says what to
/// run if the launcher ends: a reading cut short records nothing, and a job cut short is resumed afterwards.
pub fn reading_foreground_notice() -> String {
    "athena reads this request, and then runs the job it proposes, here, in this process, until it ends.\n\
     The work ends with its launcher: a time limit on this command, or a container that is reclaimed, stops it. A reading cut short records nothing, so run the command again; a job cut short after its reading is resumed with `athena retry <job>` or `athena drain`.\n\
     Run without `--foreground` or `--json` to start a detached worker that outlives the caller."
        .to_string()
}

/// The notice printed when `ask --yes` or `retry --yes` has recorded its request as a queued job and handed the
/// reading and the run to a detached worker: the request is recorded before anything is read, so a launcher
/// that ends now loses nothing. `worker_pid` is the worker, a session leader that outlives the command.
pub fn queued_run_notice(job: &str, worker_pid: u32, log: &Path) -> String {
    format!(
        "athena recorded the request as job {job} before reading anything, and reads and runs it in a detached worker (pid {worker_pid}, its own session), so the job outlives this command and whatever launched it.\n\
         The worker's output, with the reading, goes to {}. To check on it: `athena status` lists the job as `queued` while it reads, then `running` (`interrupted` if the worker died, or with `worker ended` if it was refused), or run `kill -0 {worker_pid}`.\n\
         If the worker dies in its reading, `athena go {job}` or `athena drain` reads the queued job; if it dies after the run started, `athena retry {job}` resumes it. To wait for it here instead, use `--foreground`.",
        log.display(),
    )
}

/// The notice printed when `athena drain` hands the drain to a detached worker and returns: what runs, in which
/// build, where its output goes, how to check on it and stop it, and how to run it in this process instead.
/// `worker_pid` is the worker, a session leader that outlives the command.
pub fn drain_notice(worker_pid: u32, log: &Path, build: &str) -> String {
    format!(
        "athena runs the drain in a detached worker (pid {worker_pid}, its own session, {build}), so the drain outlives this command and whatever launched it.\n\
         The worker's output, with the drain's report when it ends, goes to {}. To check on it: `athena drain-status` (exit 0 while it runs, 2 when it does not). To stop it at the next job boundary: `athena drain-stop --wait`.\n\
         A time-limited foreground or background launch ends the drain with its launcher, so keep this default detached start. If the worker dies (the container is reclaimed, say), `athena status` and `athena drain-status` list the jobs it left interrupted, and the next `athena drain` replaces its pid file and resumes the jobs it left interrupted. To wait for the drain here instead, use `athena drain --foreground`.",
        log.display(),
    )
}

/// The notice printed before `athena drain` runs the drain in its own process (`--foreground`, `--json`, or a
/// nested run without a scratch directory): the caller's time limit ends it.
pub fn drain_foreground_notice(pid: u32) -> String {
    format!(
        "athena runs the drain here, in this process (pid {pid}), in the foreground, until it ends.\n\
         A caller that stops a foreground command at a time limit, or a container that is reclaimed, also ends the drain; the next `athena drain` resumes the jobs it left interrupted. Run without `--foreground` or `--json` to start a detached worker that outlives the caller."
    )
}

fn cost_quantiles(q: &Quantiles) -> String {
    format!("{} (80%: {}–{})", usd(q.p50()), usd(q.p10()), usd(q.p90()))
}

fn time_quantiles(q: &Quantiles) -> String {
    format!(
        "{} (80%: {}–{})",
        duration(q.p50()),
        duration(q.p10()),
        duration(q.p90())
    )
}

fn action(a: DeliverableAction) -> &'static str {
    match a {
        DeliverableAction::Create => "create",
        DeliverableAction::Modify => "modify",
        DeliverableAction::Delete => "delete",
    }
}

fn short_model(model: &str) -> &str {
    model
        .strip_prefix("claude-")
        .and_then(|m| m.split('-').next())
        .unwrap_or(model)
}

fn forecast_lines(out: &mut String, label: &str, f: &Forecast, models: Option<&str>) {
    let _ = write!(
        out,
        "  {label:<9} cost {} · time {}",
        cost_quantiles(&f.cost_usd),
        time_quantiles(&f.wall_time_s)
    );
    if let Some(models) = models {
        let _ = write!(out, " · models {models}");
    }
    let _ = writeln!(
        out,
        "\n            reading accepted {} · passes verification {} · you intervene after dispatch {}",
        pct(f.p_reading_accepted),
        pct(f.p_verification_passes),
        pct(f.p_user_intervenes)
    );
}

/// The reading, as `ask` and `correct` show it.
pub fn reading(job: &str, r: &Reading, interactive: bool) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "athena · job {job} · reading {}\n", r.n);
    let _ = writeln!(out, "I read this as: {}\n", r.summary.trim());
    let _ = writeln!(
        out,
        "  class {} · capability {} · producer {} · verifier {}",
        r.class_of_work,
        r.capability.as_deref().unwrap_or("none"),
        r.producer_model,
        r.verifier_model
    );
    if r.capability.is_none() {
        let _ = writeln!(
            out,
            "  declined  {}",
            r.decline_reason.as_deref().unwrap_or("")
        );
    }
    if !r.defaults_applied.is_empty() {
        let defaults: Vec<String> = r
            .defaults_applied
            .iter()
            .map(|d| format!("{} ({})", d.id, d.how.trim()))
            .collect();
        let _ = writeln!(out, "  defaults  {}", defaults.join("; "));
    }
    if !r.assumptions.is_empty() {
        let _ = writeln!(out, "  assumes   {}", r.assumptions.join("; "));
    }
    if !r.deliverables.is_empty() {
        let items: Vec<String> = r
            .deliverables
            .iter()
            .map(|d| format!("{} ({}) {}", d.path, action(d.action), pct(d.p)))
            .collect();
        let _ = writeln!(out, "  produces  {}", items.join(" · "));
    }
    for (i, c) in r.acceptance_criteria.iter().enumerate() {
        let kind = match c.kind {
            CriterionKind::Content => "[content] ",
            CriterionKind::Behavior => "[behavior]",
        };
        let label = if i == 0 { "done when" } else { "" };
        let _ = writeln!(out, "  {label:<9} {}. {kind} {}", i + 1, c.text);
    }
    if !r.out_of_scope.is_empty() {
        let _ = writeln!(out, "  not       {}", r.out_of_scope.join("; "));
    }
    let models = format!(
        "{} (producer), {} (verifier)",
        short_model(&r.producer_model),
        short_model(&r.verifier_model)
    );
    forecast_lines(&mut out, "predicts", &r.forecasts.reader, Some(&models));
    forecast_lines(&mut out, "reference", &r.forecasts.reference, None);
    if let Some(d) = &r.departures {
        let _ = writeln!(out, "  departs   {}", d.trim());
    }
    if let Some(q) = &r.question {
        let _ = writeln!(
            out,
            "  question  {} — Enter runs with the assumption above",
            q.trim()
        );
    }
    out.push('\n');
    if interactive {
        if r.capability.is_some() {
            let _ = writeln!(
                out,
                "Enter runs it · type a one-line correction · q leaves it proposed"
            );
        } else {
            let _ = writeln!(
                out,
                "Enter or q leaves it declined · type a one-line correction to read it again"
            );
        }
    }
    out
}

/// What `ask --later` prints.
/// What `athena audit` prints: the summary, each finding with its evidence, and the recorded invocation, so
/// the owner sees that the auditor ran and what it cost.
pub fn audit(a: &athena_core::auditor::Audited) -> String {
    let mut out = format!("audit of job {}: {}\n", a.audit.target, a.audit.summary);
    if a.audit.findings.is_empty() {
        out.push_str("  no findings\n");
    }
    for f in &a.audit.findings {
        let _ = writeln!(out, "  - {} (evidence: {})", f.text, f.evidence);
    }
    let _ = writeln!(
        out,
        "auditor invocation recorded: {} ({}, {:?}, cost ${:.4})",
        a.invocation_path(),
        a.invocation.model,
        a.invocation.outcome,
        a.invocation.cost.best_lower()
    );
    let _ = writeln!(
        out,
        "audit recorded: records/audits/{}/{}.json",
        a.audit.id.month(),
        a.audit.id
    );
    out
}

/// The mistake report: how many, which classes and causes recur, and the prevention proposed for each cause.
/// Counts are apart from the intervention categories. Empty-handed it says `mistakes none`.
pub fn mistakes(m: &athena_core::status::MistakeReport) -> String {
    if m.total == 0 {
        return "mistakes none\n".into();
    }
    let join = |map: &std::collections::BTreeMap<String, usize>| {
        map.iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut out = format!("mistakes {}: by class: {}\n", m.total, join(&m.by_class));
    let _ = writeln!(out, "mistakes by cause: {}", join(&m.by_cause));
    for p in &m.proposals {
        let _ = writeln!(
            out,
            "prevention ({}, {} mistake(s)): {} · for the cause: {} · from introspection {}",
            p.kind,
            p.mistakes,
            p.prevention,
            p.cause,
            p.introspections.join(", ")
        );
    }
    out
}

/// What `athena audit` prints: the mistake report first, so it shows even when no job audit was produced, then
/// the job audit when there is one.
pub fn audit_report(
    m: &athena_core::status::MistakeReport,
    audited: Option<&athena_core::auditor::Audited>,
) -> String {
    let mut out = mistakes(m);
    match audited {
        Some(a) => out.push_str(&audit(a)),
        None => out.push_str("no job audit produced\n"),
    }
    out
}

pub fn queued(job: &str, commit: &str) -> String {
    format!(
        "queued     {job} · {} (nothing read, no model called)\nnext       athena go {job}   # reads it, then asks to run it\n",
        &commit[..commit.len().min(12)]
    )
}

/// What `land --pr` prints.
pub fn land_pr(report: &athena_core::gh::PrReport) -> String {
    use athena_core::gh::Checks;
    use athena_core::pr::LinkState;
    let link = &report.link;
    let mut out = format!(
        "pull request  #{} on {}/{}\n",
        link.pr_number, link.host, link.repository
    );
    let merged = link.merged_commit.as_deref().unwrap_or("?");
    let line = match (link.state, report.checks) {
        (LinkState::Landed, _) => {
            format!("landed        merged as {merged}; the merged content is the verified content\n")
        }
        (LinkState::MergedUnverified, _) => format!(
            "merged-unverified  merged as {merged}, but its content is not the verified content; the job is not landed. Re-verify it on the new tip as a new job\n"
        ),
        (LinkState::Open, Some(Checks::Green)) if report.merge_requested => {
            "open          merge requested, not yet seen merged\n".to_string()
        }
        (LinkState::Open, Some(Checks::Green)) => format!(
            "open          checks are green; merge it on the host, then run `athena land {} --pr` again to land it\n",
            link.job
        ),
        (LinkState::Open, Some(Checks::Red)) => {
            // The failing test is named whether or not the failed job was re-run.
            let test = match &report.failing_test {
                Some(name) => format!("test {name} failed"),
                None => "a check failed (the failing test could not be named)".to_string(),
            };
            let rerun = if report.reruns > 0 {
                ", and it failed again after the failed job was re-run once"
            } else {
                ""
            };
            format!("open          {test}{rerun}; nothing was merged\n")
        }
        (LinkState::Open, Some(Checks::Pending)) if report.merge_requested => {
            "open          the host refused the merge by its repository rules while checks were not finished; waiting to merge. Run the command again later\n"
                .to_string()
        }
        (LinkState::Open, _) => {
            "open          checks are not finished; nothing was merged. Run the command again later\n"
                .to_string()
        }
    };
    out.push_str(&line);
    for warning in &report.warnings {
        out.push_str(&format!("warning       {warning}\n"));
    }
    if report.reruns > 0 && report.checks != Some(Checks::Red) {
        let after = if report.checks == Some(Checks::Green) {
            "and then passed"
        } else {
            "and has not finished"
        };
        out.push_str(&format!(
            "re-run        the failed job was re-run once {after}\n"
        ));
    }
    out
}

/// What `athena plan --frontier` prints: the open items by where they stand. `ready` items have every declared
/// dependency done; `reading` items are in the order but not read yet (an owed diagnosed read says since when);
/// `blocked` items name each blocker by id and why it is not done; `flagged` items lack part of their plan.
/// Each item shows where its request came from and what finishing it unlocks (the items that name it as a
/// dependency, then how many more sit further downstream).
pub fn frontier(f: &athena_core::plan::Frontier) -> String {
    use athena_core::plan::FrontierState;
    let mut out = String::new();
    if f.items.is_empty() {
        out.push_str("frontier    nothing is open\n");
        return out;
    }
    let count = |state| f.in_state(state).len();
    let _ = writeln!(
        out,
        "frontier    {} open: {} ready, {} need reading, {} blocked, {} flagged",
        f.items.len(),
        count(FrontierState::Ready),
        count(FrontierState::NeedsReading),
        count(FrontierState::Blocked),
        count(FrontierState::Flagged)
    );
    for (state, label) in [
        (FrontierState::Ready, "ready"),
        (FrontierState::NeedsReading, "reading"),
        (FrontierState::Blocked, "blocked"),
        (FrontierState::Flagged, "flagged"),
    ] {
        for item in f.in_state(state) {
            let _ = writeln!(out, "{label:<11} {} · {}", item.id, item.title);
            if let Some(origin) = &item.origin {
                let from = match &origin.request {
                    Some(request) if *request != item.id => {
                        format!("{} (the request of a person: {request})", origin.label)
                    }
                    _ => origin.label.clone(),
                };
                let _ = writeln!(out, "  from        {from}");
            }
            if state == FrontierState::NeedsReading {
                let why = item.owed_read.as_deref().unwrap_or(&item.reason);
                let _ = writeln!(out, "  needs       a reading: {why}");
            } else if state != FrontierState::Ready {
                let _ = writeln!(out, "  because     {}", item.reason);
            }
            for blocker in &item.blockers {
                let _ = writeln!(out, "  blocked on  {}: {}", blocker.id, blocker.why);
            }
            if item.unlocks.is_empty() {
                let _ = writeln!(out, "  unlocks     nothing");
            } else {
                let _ = writeln!(
                    out,
                    "  unlocks     {} (+{} downstream)",
                    item.unlocks.join(", "),
                    item.downstream
                );
            }
        }
    }
    out
}

/// What `athena plan` prints: the order, the parallel groups, each planned item's goal, rung, acceptance, open
/// questions, dependencies and touched paths, then the items held back with the reason (a `flagged` line for an
/// incomplete plan, a `held` line for a dependency that was rejected or failed with no landed retry). A `turn`
/// line names each item that takes the guaranteed improvement turn, and a `promoted` line each improvement
/// request raised to urgent (with the demotion that followed, if the urgent tier was full). With nothing open
/// it says so.
pub fn plan(report: &crate::drain::PlanReport) -> String {
    let mut out = String::new();
    if report.entries.is_empty() {
        out.push_str("plan        nothing is open: no queued request is waiting to be planned\n");
        return out;
    }
    let list = |items: &[String]| {
        if items.is_empty() {
            "none".to_string()
        } else {
            items.join("; ")
        }
    };
    let p = &report.plan;
    let _ = writeln!(
        out,
        "plan        {} open, {} planned, {} held back",
        report.entries.len(),
        p.order.len(),
        p.refused.len()
    );
    let _ = writeln!(out, "order       {}", list(&p.order).replace("; ", " → "));
    for (n, group) in p.groups.iter().enumerate() {
        let _ = writeln!(
            out,
            "group {}     {}{}",
            n + 1,
            group.join(", "),
            if group.len() > 1 {
                " (could run in parallel)"
            } else {
                ""
            }
        );
    }
    if !p.cyclic.is_empty() {
        let _ = writeln!(
            out,
            "cyclic      {} wait on each other",
            p.cyclic.join(", ")
        );
    }
    let title_of = |id: &str| {
        report
            .entries
            .iter()
            .find(|e| e.id == id)
            .map_or("", |e| e.title.as_str())
    };
    for t in &p.promoted {
        let _ = write!(
            out,
            "promoted    {} · {}: cause recorded in {} jobs, raised from {} to urgent",
            t.id,
            title_of(&t.id),
            t.jobs,
            t.from.as_str()
        );
        if let Some(d) = p.demoted.iter().find(|d| d.id == t.id) {
            let _ = write!(
                out,
                "; then demoted to {}: the {} tier was over its cap of {}",
                d.to.as_str(),
                d.from.as_str(),
                d.cap
            );
        }
        out.push('\n');
    }
    for t in &p.turns {
        let _ = writeln!(
            out,
            "turn        {} · {} takes the improvement turn at dispatch {} ({})",
            t.id,
            title_of(&t.id),
            t.position,
            if t.moved {
                "moved up from a later place: one dispatch in three is Athena's own"
            } else {
                "already stood there"
            }
        );
    }
    let entry_lines = |out: &mut String, e: &athena_core::plan::PlanEntry| {
        let _ = writeln!(out, "item        {} · {}", e.id, e.title);
        let _ = writeln!(
            out,
            "  goal        {}",
            if e.goal.is_empty() { "none" } else { &e.goal }
        );
        let _ = writeln!(
            out,
            "  rung        {}",
            e.rung.map_or("none", athena_data::roles::Ladder::as_str)
        );
        let _ = writeln!(out, "  priority    {}", e.priority.as_str());
        let _ = writeln!(out, "  acceptance  {}", list(&e.acceptance));
        let _ = writeln!(out, "  questions   {}", list(&e.open_questions));
        let _ = writeln!(out, "  depends on  {}", list(&e.depends_on));
        let _ = writeln!(out, "  touches     {}", list(&e.touches));
    };
    for id in &p.order {
        if let Some(e) = report.entries.iter().find(|e| &e.id == id) {
            entry_lines(&mut out, e);
        }
    }
    for r in &p.refused {
        if let Some(e) = report.entries.iter().find(|e| e.id == r.id) {
            entry_lines(&mut out, e);
        }
        if r.missing.is_empty() {
            // Held for a dependency that has not landed, or put on hold by the user (`athena hold`): the plan
            // is complete (or not the reason), so nothing "lacks".
            let _ = writeln!(out, "held        {} · {}: {}", r.id, r.title, r.reason);
        } else {
            let _ = writeln!(
                out,
                "flagged     {} · {} lacks {}: {}",
                r.id,
                r.title,
                r.missing.join(", "),
                r.reason
            );
        }
    }
    for note in &report.notes {
        let _ = writeln!(out, "note        {note}");
    }
    let _ = writeln!(
        out,
        "read        ${:.2} spent reading unread requests; nothing was run",
        report.spent_usd
    );
    out
}

/// What `athena drain` prints: why it stopped, each job and whether it landed, the money, the rating against
/// the target and whether it was taken after a landing, an `improvement` line for each item that took the
/// guaranteed improvement turn, and what is still queued or waiting for a person.
pub fn drain(report: &crate::drain::Report) -> String {
    let mut out = format!(
        "stopped     {}: {}\n",
        report.stop.label(),
        report.stop.meaning()
    );
    if let Some(output) = &report.rebuild_output {
        out.push_str("build output:\n");
        out.push_str(output);
        if !output.ends_with('\n') {
            out.push('\n');
        }
    }
    if report.jobs.is_empty() {
        out.push_str("jobs        none run\n");
    }
    for j in &report.jobs {
        let _ = write!(
            out,
            "job         {} (item {}) {} · {} · {}",
            j.job,
            j.item,
            j.outcome,
            usd(j.cost_usd),
            j.landing
        );
        if let Some(reason) = &j.reason {
            let _ = write!(out, " · {reason}");
        }
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "spent       {} of {}",
        usd(report.spent_usd),
        usd(report.budget_usd)
    );
    let _ = writeln!(out, "landed      {}", report.landed);
    match report.rating {
        Some(r) if r.after_landing => {
            let _ = writeln!(
                out,
                "rating      {}/5 against a target of {}, taken after a landing: {}",
                r.value,
                report.target_rating,
                if r.met_target {
                    "target met"
                } else if report.held_back.is_some() {
                    "target not met: held back by the source check"
                } else if r.value >= report.target_rating && !report.outcome_changed {
                    "target not met: no landing changed the outcome"
                } else {
                    "below the target"
                }
            );
        }
        Some(r) => {
            let _ = writeln!(
                out,
                "rating      {}/5 against a target of {}, an earlier rating, not taken after a landing in this run: it says nothing about this run",
                r.value, report.target_rating
            );
        }
        None => {
            let _ = writeln!(
                out,
                "rating      none (target {}); no rating was taken after a landing",
                report.target_rating
            );
        }
    }
    if let Some(why) = &report.held_back {
        let _ = writeln!(
            out,
            "held back   the rating reached the target, but the check of the page against the pinned source failed, so drain kept running: {why}"
        );
    }
    if report.page_unchanged {
        out.push_str("page        unchanged: nothing landed in this run\n");
    } else if !report.outcome_changed {
        out.push_str(
            "outcome     no landing changed the outcome: none touched studies/, the site generator or the publish workflow, so the page is as it was and a rating cannot meet the target\n",
        );
    }
    for (n, group) in report.plan_groups.iter().enumerate() {
        let _ = writeln!(
            out,
            "plan        group {}: {}{}",
            n + 1,
            group.join(", "),
            if group.len() > 1 {
                " (could run in parallel)"
            } else {
                ""
            }
        );
    }
    if !report.plan_group_sizes.is_empty() || report.unplanned > 0 {
        let sizes = report
            .plan_group_sizes
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            out,
            "plan        group sizes {}; unplanned {}",
            if sizes.is_empty() { "none" } else { &sizes },
            report.unplanned
        );
    }
    for t in &report.improvement_turns {
        let _ = writeln!(
            out,
            "improvement {} · {} took the improvement turn at dispatch {}",
            t.job, t.title, t.dispatch
        );
    }
    for r in &report.refused {
        let _ = writeln!(out, "refused     {} · {}: {}", r.id, r.title, r.reason);
    }
    for note in &report.notes {
        let _ = writeln!(out, "note        {note}");
    }
    if report.queued.is_empty() {
        out.push_str("queued      nothing\n");
    }
    for i in &report.queued {
        let _ = writeln!(out, "queued      {} · {}", i.job, i.title);
    }
    for w in &report.waiting {
        let _ = writeln!(
            out,
            "waiting     {} · {} (rung {}); needs a person: above its role's limit or from an unknown role, so `athena approve-work` or `athena reject-work`",
            w.id, w.title, w.rung
        );
    }
    out
}

/// What a non-interactive `ask` or `correct` prints after the reading.
pub fn follow_up(p: &Proposal) -> String {
    let id = p.job.as_str();
    let mut out = format!("committed  {} (proposal)\n", &p.commit[..12]);
    match &p.reading {
        Some(r) if r.capability.is_some() => {
            let _ = writeln!(out, "next       athena go {id}");
            let _ = writeln!(
                out,
                "           athena correct {id} \"<one-line correction>\""
            );
            let _ = writeln!(out, "           athena close {id} --why \"...\"");
        }
        Some(_) => {
            let _ = writeln!(
                out,
                "next       athena correct {id} \"<one-line correction>\"   # or: athena close {id} --why \"...\""
            );
        }
        None => {
            let _ = writeln!(
                out,
                "the reader failed: {}",
                p.reader_error.as_deref().unwrap_or("unknown")
            );
            let _ = writeln!(
                out,
                "next       athena correct {id} \"<line>\"   # reads again · or: athena close {id} --why \"...\""
            );
        }
    }
    out
}

fn inside(q: &Quantiles, actual: f64) -> &'static str {
    if q.p10() <= actual && actual <= q.p90() {
        "inside the 80% interval"
    } else {
        "outside the 80% interval"
    }
}

/// The result block of `go`.
pub fn finished(f: &Finished) -> String {
    let mut out = String::new();
    let reader = &f.reading.forecasts.reader;
    if let Some(totals) = &f.totals {
        let cost = totals.cost_execution.best_lower();
        let _ = write!(
            out,
            "\ncost {} (predicted {}; {})",
            usd(cost),
            usd(reader.cost_usd.p50()),
            inside(&reader.cost_usd, cost)
        );
        if let Some(t) = totals.wall_time_execution.as_ref().and_then(|q| q.value()) {
            let _ = write!(
                out,
                " · time {} (predicted {}; {})",
                duration(t),
                duration(reader.wall_time_s.p50()),
                inside(&reader.wall_time_s, t)
            );
        }
        let _ = writeln!(
            out,
            "\nall-in cost {} including the reading",
            usd(totals.cost_all.best_lower())
        );
    }
    if let Some(score) = &f.score {
        let _ = writeln!(out, "{}", score_line(score));
    }
    let _ = writeln!(out, "outcome {} · {}", f.state.as_str(), f.reason);
    let _ = writeln!(out, "trace  athena status {}", f.job.as_str());
    if f.state == OutcomeState::Rejected
        && let Some(v) = &f.verification
    {
        for finding in v.findings.iter().take(5) {
            let _ = writeln!(
                out,
                "  {:?}: {} ({})",
                finding.severity, finding.summary, finding.evidence
            )
            .map(|_| ());
        }
        if v.reasons
            .iter()
            .any(|r| r.starts_with(athena_core::verify::UNJUDGED_REASON_PREFIX))
        {
            // The verifier timed out twice: nothing was judged, so there are no findings to keep in mind.
            let _ = writeln!(
                out,
                "next   the verifier timed out and nothing was judged; ask again, or `athena status {}`",
                f.job.as_str()
            );
        } else {
            let _ = writeln!(
                out,
                "next   ask again with the findings in mind, or `athena status {}`",
                f.job.as_str()
            );
        }
    }
    if f.state == OutcomeState::Stale {
        let _ = writeln!(
            out,
            "next   nothing landed and the branch is as you left it; ask again to redo the work on top of it (`athena status {}` shows the request)",
            f.job.as_str()
        );
    }
    out
}

/// One line of scores.
pub fn score_line(score: &Score) -> String {
    let events = |forecaster: &str| -> Option<f64> {
        let values: Vec<f64> = score
            .events
            .iter()
            .filter_map(|e| e.brier.get(forecaster).copied())
            .collect();
        (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
    };
    let mut parts = Vec::new();
    if let (Some(reader), Some(reference)) = (events("reader"), events("reference")) {
        parts.push(format!(
            "events Brier {reader:.3} (reference {reference:.3})"
        ));
    }
    if let Some(d) = &score.deliverables {
        parts.push(format!("deliverables {:.3}", d.sum));
    }
    for q in &score.quantities {
        if let Some(s) = q.forecasts.get("reader") {
            let name = if q.quantity == "cost_usd" {
                "cost"
            } else {
                "time"
            };
            parts.push(format!("{name} WIS {:.2}", s.wis));
        }
    }
    if parts.is_empty() {
        "score  (nothing resolved)".into()
    } else {
        format!("score  {}", parts.join(" · "))
    }
}

/// The priority and plan state at the end of a job's line. The priority shows only when it is not normal
/// (absence means normal); the plan state is empty for a job that was not planned. A job the user put on hold
/// (`athena hold`) ends with ` · on hold`; that is not the disk-space hold shown before it.
fn plan_suffix(j: &athena_core::status::JobLine) -> String {
    let priority = if j.priority == athena_core::plan::Priority::Normal {
        String::new()
    } else {
        format!(" · priority {}", j.priority.as_str())
    };
    let plan = j
        .plan
        .as_ref()
        .map_or(String::new(), |plan| format!(" · {plan}"));
    let hold = j.hold.as_ref().map_or(String::new(), |hold| {
        if j.state == "interrupted" {
            format!(" · {hold} (held; the next drain resumes it from its kept candidate)")
        } else {
            format!(" · {hold} (still queued)")
        }
    });
    let retried = j
        .retried_as
        .as_ref()
        .map_or(String::new(), |new| format!(" · retried as {new}"));
    let on_hold = if j.on_hold { " · on hold" } else { "" };
    let set_aside = j
        .set_aside
        .as_ref()
        .map_or(String::new(), |reason| format!(" · {reason}"));
    let worker = j
        .worker
        .as_ref()
        .map_or(String::new(), |note| format!(" · {note}"));
    format!("{priority}{plan}{hold}{retried}{on_hold}{set_aside}{worker}")
}

/// The lines of work the scope guard flagged or paused, one block each: level, first id and signals (T1 to
/// T5), the numbers in words, and for a pause what lifts it. Empty text when there are none.
fn lines_section(lines: &[athena_core::scope_guard::LineMark]) -> String {
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        let label = if i == 0 { "lines" } else { "" };
        let level = if l.is_pause() { "paused" } else { "flagged" };
        let _ = writeln!(out, "{label:<11} {level} {} · {}", l.line, l.signal_names());
        for s in &l.signals {
            let _ = writeln!(out, "{:<11}   {} {}: {}", "", s.signal, s.level, s.detail);
        }
        if l.is_pause() {
            let _ = writeln!(out, "{:<11}   to lift: {}", "", l.lift);
        }
    }
    out
}

/// The open repeated causes of Hestia's error review: each with how many times and in how many jobs it
/// occurred, and the request that addresses it.
/// The `trend` line of `athena status`: the classes of work that improved and the ones that got worse.
fn trend_section(trend: &athena_core::class_trend::ClassTrend) -> String {
    let mut out = String::new();
    for (i, line) in trend.lines().iter().enumerate() {
        if i == 0 {
            let _ = writeln!(out, "trend       {line}");
        } else {
            let _ = writeln!(out, "           {line}");
        }
    }
    out
}

/// The `context` line of `athena status`: tokens loaded per landed job by class of work.
fn context_section(context: &athena_core::context_load::ContextLoad) -> String {
    let mut out = String::new();
    for (i, line) in context.lines().iter().enumerate() {
        if i == 0 {
            let _ = writeln!(out, "context     {line}");
        } else {
            let _ = writeln!(out, "            {line}");
        }
    }
    out
}

fn repeated_causes_section(causes: &[athena_core::hestia::RepeatedCause]) -> String {
    let mut out = String::new();
    for (i, c) in causes.iter().enumerate() {
        let label = if i == 0 { "repeated" } else { "" };
        let request = match &c.request {
            Some(r) => format!("request {} ({})", r.job, r.state),
            None => "no request yet".to_string(),
        };
        let _ = writeln!(
            out,
            "{label:<11} {} time(s) in {} jobs · {} · {request}",
            c.count(),
            c.jobs.len(),
            c.cause
        );
        if let Some(class) = &c.class {
            let _ = writeln!(out, "{:<11}   class: {class}", "");
        }
        let _ = writeln!(
            out,
            "{:<11}   introspections: {}",
            "",
            c.introspections.join(", ")
        );
    }
    out
}

/// The failure-class lines of `athena status` (requirement OLY-9-09): each repeated class with its request and
/// the outcome of that request's class of work. The `repeated` label heads them when no open cause printed one.
fn learning_section(lines: &[String], label_here: bool) -> String {
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        let label = if i == 0 && label_here { "repeated" } else { "" };
        let _ = writeln!(out, "{label:<11} {line}");
    }
    out
}

/// The repeated causes whose stage `athena.toml` has switched off: apart from the others, because the error
/// review backfill does not queue a request for them.
fn dormant_causes_section(causes: &[athena_core::hestia::DormantCause]) -> String {
    let mut out = String::new();
    for (i, d) in causes.iter().enumerate() {
        let label = if i == 0 { "dormant" } else { "" };
        let _ = writeln!(
            out,
            "{label:<11} {} time(s) in {} jobs · {} · {} stage is off in athena.toml, no request queued",
            d.cause.count(),
            d.cause.jobs.len(),
            d.cause.cause,
            d.stage.name()
        );
        let _ = writeln!(
            out,
            "{:<11}   introspections: {}",
            "",
            d.cause.introspections.join(", ")
        );
    }
    out
}

/// `athena status --snapshot <dir>`: the evidence snapshot's base, history, job counts and throughput. The
/// throughput block is the one `athena status` prints, from the same text function.
pub fn snapshot_status(v: &athena_core::snapshot::SnapshotView) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "snapshot    {}", v.dir);
    let _ = writeln!(out, "base        {}", &v.base[..v.base.len().min(12)]);
    let commit = |c: &athena_core::snapshot::HistoryEntry| {
        format!(
            "{} {} {}",
            &c.hash[..c.hash.len().min(12)],
            c.committed_at,
            c.subject
        )
    };
    match (&v.history.newest, &v.history.oldest) {
        (Some(newest), Some(oldest)) => {
            let _ = writeln!(
                out,
                "history     {} first-parent commit(s)\n            newest {}\n            oldest {}",
                v.history.commits,
                commit(newest),
                commit(oldest)
            );
        }
        _ => {
            let _ = writeln!(out, "history     no commits");
        }
    }
    let jobs: Vec<String> = v
        .jobs_by_state
        .iter()
        .map(|(state, n)| format!("{n} {state}"))
        .collect();
    let _ = writeln!(
        out,
        "jobs        {}",
        if jobs.is_empty() {
            "none".to_string()
        } else {
            jobs.join(" · ")
        }
    );
    let _ = writeln!(out, "landings    {} landing record(s)", v.landing_records);
    if !v.invalid_records.is_empty() {
        let _ = writeln!(
            out,
            "invalid     {} file(s) under records/ are not acceptable records: {}",
            v.invalid_records.len(),
            v.invalid_records.join(", ")
        );
    }
    if let Some(throughput) = &v.throughput {
        let _ = writeln!(out, "{}", throughput.text());
    }
    out
}

/// The `forecasts` rows of `athena status`: the reader's and the reference's mean event Brier score per class.
fn forecast_headline_lines(forecasts: &[athena_core::status::ClassHeadline]) -> String {
    let mut out = String::new();
    let fmt = |x: Option<f64>| x.map_or("-".into(), |v| format!("{v:.3}"));
    for (i, h) in forecasts.iter().enumerate() {
        let label = if i == 0 {
            "forecasts   "
        } else {
            "            "
        };
        let _ = writeln!(
            out,
            "{label}{}: {} scored · mean event Brier reader {} · reference {}",
            h.class,
            h.scored_jobs,
            fmt(h.reader_mean_brier),
            fmt(h.reference_mean_brier)
        );
    }
    out
}

/// `athena status`.
pub fn status(v: &StatusView) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "athena {} ({}{}) · driver {}",
        v.athena.version,
        &v.athena.source_commit[..v.athena.source_commit.len().min(12)],
        if v.athena.dirty { ", dirty" } else { "" },
        v.driver
    );
    if let Some(line) = &v.stale_build {
        let _ = writeln!(out, "{line}");
    }
    let _ = writeln!(
        out,
        "repository  {} · {} @ {}",
        v.repository,
        v.branch.as_deref().unwrap_or("(detached)"),
        &v.head[..12]
    );
    if let Some(n) = &v.nested {
        let _ = writeln!(out, "nested      inside job {n}");
    }
    let _ = writeln!(
        out,
        "kill switch {}",
        if v.kill_switch_on {
            "ON (athena start turns it off)"
        } else {
            "off"
        }
    );
    if let Some(focus) = &v.focus {
        let _ = writeln!(out, "focus       {focus}");
    }
    let _ = writeln!(out, "bootstrap   {}", v.bootstrap.note);
    if let Some(report) = v.reconcile.as_ref().filter(|r| !r.is_quiet()) {
        for line in report.lines() {
            let _ = writeln!(out, "{line}");
        }
    }
    if v.jobs_by_state.is_empty() {
        let _ = writeln!(out, "jobs        none yet");
    } else {
        let counts: Vec<String> = v
            .jobs_by_state
            .iter()
            .map(|(s, n)| format!("{s} {n}"))
            .collect();
        let _ = writeln!(out, "jobs        {}", counts.join(" · "));
        for (i, j) in v.recent.iter().enumerate() {
            let label = if i == 0 { "recent" } else { "" };
            let _ = writeln!(
                out,
                "{label:<11} {} {:<11} {} · {}{}",
                j.id,
                j.state,
                usd(j.cost_usd),
                j.title,
                plan_suffix(j)
            );
        }
    }
    if let Some(p) = &v.planning {
        let _ = writeln!(
            out,
            "planning    first round: {} accepted · {} stopped",
            p.accepted, p.stopped
        );
    }
    if let Some(p) = &v.planning_cost {
        out.push_str(&planning_cost_lines(p));
    }
    if let Some(k) = &v.keep_rule {
        out.push_str(&keep_rule_lines(k));
    }
    if !v.producer_settings.is_empty() {
        out.push_str(&producer_settings_lines(&v.producer_settings));
    }
    out.push_str(&specialization_lines(&v.specialization));
    if let Some(durations) = &v.check_durations {
        let _ = writeln!(out, "{}", durations.text());
    }
    if !v.gate_counts.is_empty() {
        out.push_str(&gate_counts_lines(&v.gate_counts));
    }
    if let Some(rules) = &v.reading_rules {
        out.push_str(&rules.text());
    }
    out.push_str(&duties_lines(&v.duties));
    if let Some(throughput) = &v.throughput {
        let _ = writeln!(out, "{}", throughput.text());
    }
    let _ = writeln!(out, "{}", v.build_measurement);
    let _ = writeln!(out, "{}", v.improvement_cycle);
    if let Some(trend) = &v.class_trend {
        out.push_str(&trend_section(trend));
    }
    if let Some(context) = &v.context_load {
        out.push_str(&context_section(context));
    }
    if let Some(need) = v.role_need.as_ref()
        && let Some(line) = need.line()
    {
        let _ = writeln!(out, "role need   {line}");
        for replay in need.replay() {
            let _ = writeln!(out, "            {replay}");
        }
    }
    for (i, j) in v.open.iter().enumerate() {
        let label = if i == 0 { "open" } else { "" };
        let _ = writeln!(
            out,
            "{label:<11} {} {} · {}{}",
            j.id,
            j.state,
            j.title,
            plan_suffix(j)
        );
    }
    out.push_str(&lines_section(&v.lines));
    out.push_str(&repeated_causes_section(&v.repeated_causes));
    out.push_str(&learning_section(&v.learning, v.repeated_causes.is_empty()));
    out.push_str(&dormant_causes_section(&v.dormant_causes));
    for (i, n) in v.open_interventions.iter().enumerate() {
        let label = if i == 0 { "follow-up" } else { "" };
        let _ = writeln!(
            out,
            "{label:<11} {} [{}] {} · {}",
            n.id, n.category, n.what, n.next
        );
    }
    let total: usize = v.interventions_by_category.values().sum();
    if total > 0 {
        let cats: Vec<String> = v
            .interventions_by_category
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        let classes: Vec<String> = v
            .interventions_by_class
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        let _ = writeln!(
            out,
            "interventions {total}: {} · by class: {}",
            cats.join(", "),
            classes.join(", ")
        );
    } else {
        let _ = writeln!(out, "interventions none");
    }
    if v.mistakes.total > 0 {
        out.push_str(&mistakes(&v.mistakes));
    }
    let _ = writeln!(out, "restarts    {}", v.restarts);
    out.push_str(&forecast_headline_lines(&v.forecasts));
    for (i, p) in v.pending.iter().enumerate() {
        let label = if i == 0 { "pending" } else { "" };
        let state = match &p.resolved_by {
            Some(r) => format!("resolved by {r}"),
            None => format!("unresolved: {}", p.basis),
        };
        let _ = writeln!(out, "{label:<11} {}#{} — {state}", p.record, p.field);
    }
    let _ = writeln!(
        out,
        "unreviewed  {} introspection(s) with no class label{}",
        v.unreviewed_introspections,
        if v.unreviewed_introspections > 0 {
            " (athena review <id>)"
        } else {
            ""
        }
    );
    for (i, p) in v.proposals.iter().enumerate() {
        let label = if i == 0 { "proposals" } else { "" };
        let _ = writeln!(
            out,
            "{label:<11} {} [{}] version {} -> {} · class {}: {}",
            p.id, p.kind, p.version_from, p.version_to, p.failure_class, p.statement
        );
        let _ = writeln!(out, "{:<11}   applies to: {}", "", p.applies_to.join(", "));
        for source in &p.sources {
            let _ = writeln!(out, "{:<11}   source: {source}", "");
        }
    }
    for (i, w) in v.work_proposals.iter().enumerate() {
        let label = if i == 0 { "steward" } else { "" };
        let _ = writeln!(out, "{label:<11} {} [{}] {}", w.id, w.rung, w.title);
        let _ = writeln!(out, "{:<11}   source: {}", "", w.source);
        for evidence in &w.evidence {
            let _ = writeln!(out, "{:<11}   evidence: {evidence}", "");
        }
    }
    if let Some(a) = &v.audience {
        let _ = writeln!(
            out,
            "audience    {}/5 from a {} reading {} ({})",
            a.rating, a.audience, a.target, a.at
        );
        for finding in &a.findings {
            let _ = writeln!(out, "{:<11}   finding: {finding}", "");
        }
    }
    if let Some(a) = &v.audit {
        let _ = writeln!(out, "audit       job {}: {} ({})", a.job, a.summary, a.at);
        for finding in &a.findings {
            let _ = writeln!(out, "{:<11}   finding: {finding}", "");
        }
    }
    if let Some(health) = &v.code_health {
        out.push_str(&code_health_section(health));
    }
    if !v.invalid_records.is_empty() {
        let _ = writeln!(
            out,
            "invalid    {} (run athena check)",
            v.invalid_records.join(", ")
        );
    }
    for (i, n) in v.next.iter().enumerate() {
        let label = if i == 0 { "next" } else { "" };
        let _ = writeln!(out, "{label:<11} {n}");
    }
    out
}

/// The code-health block of `athena status`: a heading, the limits, the table with aligned columns (a file's
/// lines, longest function, landings in the last week, citations, its limits, and whether it is over), and the
/// test suite's run time.
fn code_health_section(health: &athena_core::code_health::CodeHealth) -> String {
    use athena_core::code_health::{suite_line, table_text, thresholds_line};
    let mut out = format!("code health {}\n", thresholds_line());
    for line in table_text(health).lines() {
        let _ = writeln!(out, "  {line}");
    }
    let over = health.over().len();
    let _ = writeln!(
        out,
        "  {over} file(s) over a limit; {}",
        suite_line(health.suite_seconds)
    );
    out
}

/// One introspection, as a block of labeled lines in `athena status <job>`.
fn introspection(out: &mut String, i: &athena_core::status::IntrospectionView) {
    let none = "-".to_string();
    let _ = writeln!(
        out,
        "introspection {} · {} · {}{}",
        i.id,
        i.trigger,
        i.status,
        i.intervention
            .as_ref()
            .map_or(String::new(), |id| format!(" · intervention {id}"))
    );
    if let Some(why) = &i.failure {
        let _ = writeln!(out, "  failed        {why}");
    }
    let field = |label: &str, value: &Option<String>, out: &mut String| {
        let _ = writeln!(out, "  {label:<13} {}", value.as_ref().unwrap_or(&none));
    };
    field("what happened", &i.what_happened, out);
    let class = i.failure_class.as_ref().map(|c| {
        if i.new_class {
            format!("{c} · new, proposed")
        } else {
            c.clone()
        }
    });
    field("class", &class, out);
    let cases = if i.earlier_cases.is_empty() {
        "none".to_string()
    } else {
        i.earlier_cases.join(", ")
    };
    let _ = writeln!(out, "  earlier cases {cases}");
    if !i.decisions_matched.is_empty() {
        let _ = writeln!(out, "  decisions     {}", i.decisions_matched.join(", "));
    }
    field("cause", &i.cause, out);
    let prevention = i
        .prevention
        .as_ref()
        .map(|p| format!("{}: {p}", i.prevention_kind.as_deref().unwrap_or("?")));
    field("prevention", &prevention, out);
    field("next request", &i.proposed_request, out);
    for flag in &i.flags {
        let _ = writeln!(out, "  flag          {flag}");
    }
    for id in &i.dropped_ids {
        let _ = writeln!(
            out,
            "  dropped id    {id} (not on the list passed to the model)"
        );
    }
    if let Some(jev) = &i.jev {
        let line = match (&jev.error, &jev.class, jev.repeat_probability) {
            (Some(why), _, _) => format!("not answered: {why}"),
            (None, Some(class), Some(repeat)) => format!(
                "class {} (confidence {:.2}) · repeat {repeat:.2}",
                class.choice, class.confidence
            ),
            _ => "no answers".to_string(),
        };
        let _ = writeln!(
            out,
            "  jev (shadow)  {line}; recorded only, decides nothing"
        );
    }
    let _ = writeln!(
        out,
        "  written by    a language model, not Jev{}",
        i.cost_usd.map_or(String::new(), |c| format!(" · ${c:.4}"))
    );
}

/// `athena review`: the introspection that was shown and the verdict that was recorded.
pub fn review(r: &athena_core::review::Review) -> String {
    let s = &r.shown;
    let dash = "-";
    let mut out = String::new();
    let _ = writeln!(
        out,
        "introspection {} · {}{}",
        s.id,
        s.trigger,
        s.job
            .as_ref()
            .map_or(String::new(), |j| format!(" · job {j}"))
    );
    let _ = writeln!(
        out,
        "  what happened {}",
        s.what_happened.as_deref().unwrap_or(dash)
    );
    let _ = writeln!(
        out,
        "  class         {}",
        s.class.as_deref().unwrap_or(dash)
    );
    let _ = writeln!(
        out,
        "  cause         {}",
        s.cause.as_deref().unwrap_or(dash)
    );
    let prevention = s
        .prevention
        .as_ref()
        .map(|p| format!("{}: {p}", s.prevention_kind.as_deref().unwrap_or("?")));
    let _ = writeln!(
        out,
        "  prevention    {}",
        prevention.as_deref().unwrap_or(dash)
    );
    let jev = &s.jev;
    if !jev.asked {
        let _ = writeln!(out, "  jev (shadow)  Jev was not asked");
    } else if let Some(why) = &jev.error {
        let _ = writeln!(out, "  jev (shadow)  Jev failed: {why}");
    } else if let Some(choice) = &jev.choice {
        let _ = writeln!(
            out,
            "  jev (shadow)  chose {choice} (confidence {:.2}){}",
            jev.confidence.unwrap_or(0.0),
            jev.repeat_probability
                .map_or(String::new(), |p| format!(" · repeat {p:.2}")),
        );
        for o in &jev.options {
            let _ = writeln!(
                out,
                "                {:.2}  {}{}",
                o.probability,
                o.option,
                o.name.as_ref().map_or(String::new(), |n| format!(" ({n})"))
            );
        }
    } else {
        let _ = writeln!(out, "  jev (shadow)  no answers");
    }
    if let Some(old) = &r.replaces {
        let _ = writeln!(
            out,
            "this introspection was already reviewed (label {}); this review replaces it",
            old.id
        );
    }
    if let Some(class) = &r.new_class {
        let _ = writeln!(
            out,
            "added class {} ({}), proposed by this introspection",
            class.name, class.id
        );
    }
    let _ = writeln!(
        out,
        "recorded: class {} (label {}, by {}){}",
        r.assigned,
        r.label.id,
        r.label.labeled_by.as_str(),
        r.label
            .note
            .as_ref()
            .map_or(String::new(), |n| format!(" · note: {n}"))
    );
    out
}

/// `athena score-jev`: the labeled set, what was left out, and either the score and the promotion verdict or
/// the statement that there are too few labeled cases.
pub fn jev_score(r: &athena_core::labeled::Report) -> String {
    let mut out = String::new();
    let e = &r.excluded;
    let _ = writeln!(out, "Jev shadow answers against reviewed labels");
    let _ = writeln!(
        out,
        "  introspections read      {}\n  labeled (scored set)     {}\n  left out: unreviewed     {}\n  left out: no Jev answer  {}\n  left out: Jev call failed {}",
        e.introspections, e.labeled, e.unreviewed, e.no_jev_answer, e.jev_error
    );
    if e.labels_without_introspection > 0 {
        let _ = writeln!(
            out,
            "  labels naming no recorded introspection  {}",
            e.labels_without_introspection
        );
    }
    let s = &r.sources;
    let kinds = if s.evidence_by_kind.is_empty() {
        "none".to_string()
    } else {
        s.evidence_by_kind
            .iter()
            .map(|(kind, n)| format!("{kind} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let _ = writeln!(
        out,
        "  labels derived from evidence  {} (by kind: {kinds}); labeled by a person or stronger model  {}; evidence labels overridden by a review  {}",
        s.evidence, s.reviewed, s.evidence_overridden
    );
    if let Some(d) = &r.derivation {
        let _ = writeln!(
            out,
            "  derivation just run      {} new labels written ({} already derived, {} reviewed and skipped, {} with no evidence left unlabeled, {} with conflicting evidence left unlabeled) of {} recorded introspections that name a class{}",
            d.derived,
            d.already_derived,
            d.reviewed,
            d.no_evidence,
            d.conflicting,
            d.recorded,
            d.commit
                .as_ref()
                .map_or(String::new(), |c| format!("; commit {c}"))
        );
    }
    let _ = writeln!(
        out,
        "  split by time            {} calibration, {} test (cut {})",
        r.calibration,
        r.test,
        r.cut.map_or("none".to_string(), |c| c.to_string())
    );
    if let Some(message) = &r.insufficient {
        let _ = writeln!(out, "\n{message}");
        return out;
    }
    let (Some(s), Some(v)) = (&r.score, &r.verdict) else {
        return out;
    };
    let _ = writeln!(out, "\nClass answers, test part (n = {})", s.n);
    let _ = writeln!(
        out,
        "  Brier, Jev               {:.3}\n  Brier, always none       {:.3}\n  Brier, word overlap      {:.3} (threshold {:.1}, set on the calibration part)\n  better reference         {}\n  skill over it            {:.3}",
        s.jev_brier,
        s.always_none_brier,
        s.overlap_brier,
        s.overlap_threshold,
        s.better_reference,
        s.skill
    );
    match (&s.interval, &s.no_bound_note) {
        (Some(i), _) => {
            let _ = writeln!(
                out,
                "  95% interval on skill    {:.3} to {:.3}",
                i.low, i.high
            );
        }
        (None, Some(note)) => {
            let _ = writeln!(out, "  {note}");
        }
        (None, None) => {}
    }
    let _ = writeln!(out, "  top-1 accuracy           {}", pct(s.top1_accuracy));
    let _ = writeln!(
        out,
        "  false-match rate         {}",
        s.false_match_rate.map_or(
            "not defined (no `none` labels in the test part)".to_string(),
            |x| format!("{} of {} `none` labels", pct(x), s.none_labels)
        )
    );
    match &s.repeat {
        Some(p) => {
            let _ = writeln!(
                out,
                "  is-repeat answer         Brier {:.3} (always false {:.3}{}), skill over {} {:.3}, n = {}",
                p.jev_brier,
                p.always_false_brier,
                p.base_rate_brier
                    .map_or(String::new(), |b| format!(", base rate {b:.3}")),
                p.better_reference,
                p.skill,
                p.n
            );
        }
        None => {
            let _ = writeln!(
                out,
                "  is-repeat answer         not scored (no test label says whether the event repeats)"
            );
        }
    }
    let _ = writeln!(out, "\nPromotion (section 10.4): {}", v.summary);
    for item in &v.items {
        let _ = writeln!(
            out,
            "  {}. {} - {}: {}",
            item.item,
            item.name,
            item.status.as_str(),
            item.detail
        );
    }
    let _ = writeln!(out, "\nPer record (test part)");
    for row in &s.per_record {
        let _ = writeln!(
            out,
            "  {}  label {}  by {}  Jev says {}  Brier Jev {:.3}, none {:.3}, overlap {:.3}",
            row.introspection,
            row.label.as_deref().unwrap_or("none"),
            row.labeled_by.as_str(),
            row.jev_choice,
            row.jev_brier,
            row.always_none_brier,
            row.overlap_brier
        );
    }
    out
}

/// `athena status <job>`.
pub fn trace(t: &JobTrace) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "job {} · {} · records in {}/",
        t.id, t.state, t.directory
    );
    if let Some(note) = &t.worker {
        let _ = writeln!(out, "worker      {note}");
    }
    if let Some(req) = &t.request {
        let _ = writeln!(out, "\nrequest     {}", req.trim());
    }
    for r in &t.readings {
        let accepted = if t.accepted_reading == Some(r.n) {
            " (accepted)"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "reading {}{accepted}  {} · class {} · {}",
            r.n,
            r.title,
            r.class_of_work,
            r.summary.trim()
        );
        let f = &r.forecasts.reader;
        let _ = writeln!(
            out,
            "  predicted  cost {} · time {} · accepted {} · passes {} · intervene {}",
            cost_quantiles(&f.cost_usd),
            time_quantiles(&f.wall_time_s),
            pct(f.p_reading_accepted),
            pct(f.p_verification_passes),
            pct(f.p_user_intervenes)
        );
    }
    for c in &t.corrections {
        let _ = writeln!(out, "correction  {c}");
    }
    if let Some(owner) = &t.owner {
        let _ = writeln!(out, "owner       {owner}");
    }
    if let Some(v) = &t.verifier {
        let _ = writeln!(out, "verifier    {v}");
    }
    for i in &t.invocations {
        let _ = writeln!(
            out,
            "invocation  {:02} {:<8} {} · {} · {} · {} · {} commands{}",
            i.seq,
            i.role,
            i.model,
            i.outcome,
            i.cost,
            i.wall_time_s.map(duration).unwrap_or_else(|| "?".into()),
            i.commands_run,
            if i.denials > 0 {
                format!(" · {} denials", i.denials)
            } else {
                String::new()
            }
        );
        let _ = writeln!(out, "            tokens {}", i.tokens);
    }
    if let Some(plan) = &t.plan {
        let _ = writeln!(out, "planning    {plan}");
    }
    let rounds = t
        .plans
        .iter()
        .map(|p| p.round)
        .chain(t.critiques.iter().map(|c| c.round))
        .collect::<std::collections::BTreeSet<u32>>();
    for round in rounds {
        let plan = t.plans.iter().find(|p| p.round == round);
        let critique = t.critiques.iter().find(|c| c.round == round);
        let plan_text = plan.map_or("no plan", |p| p.approach.trim());
        let verdict = critique.map_or("no critique".to_string(), |c| {
            let mut text = format!("{:?}", c.final_verdict).to_lowercase();
            if let Some(agent) = c.agent_verdict
                && agent != c.final_verdict
            {
                text.push_str(&format!(
                    " (critic said {})",
                    format!("{agent:?}").to_lowercase()
                ));
            }
            text
        });
        let _ = writeln!(out, "plan round {round}  {verdict} · {plan_text}");
        if let Some(c) = critique {
            // The stored field is set only for a real misread (the agent's `request_misread` was true).
            if let Some(m) = &c.request_reading_mismatch {
                let _ = writeln!(out, "            misread the request: {m}");
            }
            for f in &c.findings {
                let _ = writeln!(
                    out,
                    "            {:?}: {} ({})",
                    f.severity, f.summary, f.evidence
                );
            }
        }
    }
    if let Some(c) = &t.candidate {
        let paths: Vec<String> = c["changes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|e| e["path"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "candidate   {} · {}",
            paths.join(", "),
            c["fingerprint"].as_str().unwrap_or("-")
        );
    }
    if let Some(v) = &t.verification {
        let _ = writeln!(
            out,
            "verification final {} · agent {}",
            v["final_verdict"].as_str().unwrap_or("?"),
            v["agent_verdict"].as_str().unwrap_or("-")
        );
        if let Some(reasons) = v["reasons"].as_array().filter(|r| !r.is_empty()) {
            let reasons: Vec<&str> = reasons.iter().filter_map(|r| r.as_str()).collect();
            let _ = writeln!(out, "            {}", reasons.join("; "));
        }
    }
    for outcome in [&t.outcome, &t.later_outcome].into_iter().flatten() {
        let _ = writeln!(
            out,
            "outcome     {} · {}",
            outcome["state"].as_str().unwrap_or("?"),
            outcome["reason"].as_str().unwrap_or("")
        );
    }
    if let Some(score) = &t.score
        && let Ok(score) = serde_json::from_value::<Score>(score.clone())
    {
        let _ = writeln!(
            out,
            "{}",
            score_line(&score).replacen("score  ", "score       ", 1)
        );
    }
    for i in &t.interventions {
        let _ = writeln!(out, "intervention {i}");
    }
    for i in &t.introspections {
        introspection(&mut out, i);
    }
    for c in &t.commits {
        let _ = writeln!(out, "commit      {c}");
    }
    out
}

/// `athena drain-status`: whether a drain is running, found through the pid file only, and if not, why not.
pub fn drain_status(state: &crate::drain::DrainState, stop_asked: bool) -> String {
    use crate::drain::DrainState;
    let mut out = match state {
        DrainState::Running(drain) => format!(
            "drain running: pid {}, {}, started {}\n",
            drain.pid, drain.build, drain.at
        ),
        DrainState::NotRunning(why) => format!("no drain is running: {}\n", why.reason()),
    };
    if stop_asked {
        out.push_str(match state {
            DrainState::Running(_) => {
                "stop asked for: it finishes its current job and starts no further one\n"
            }
            DrainState::NotRunning(_) => {
                "a stop file is left over; the next drain removes it when it starts\n"
            }
        });
    }
    out
}

/// The line printed when no drain runs and jobs were left interrupted, as after a reclaimed container or a
/// launcher that ended the drain: it says the work was cut off, names each job, and names the way to resume.
/// `None` while a drain runs or when `jobs` (job id, title) is empty.
pub fn dead_drain_notice(
    state: &crate::drain::DrainState,
    jobs: &[(String, String)],
) -> Option<String> {
    use crate::drain::DrainState;
    if jobs.is_empty() || matches!(state, DrainState::Running(_)) {
        return None;
    }
    let mut out = format!(
        "the drain is not running and {} job{} left interrupted (its worker was ended, for example by a reclaimed container or a time-limited launcher):\n",
        jobs.len(),
        if jobs.len() == 1 { " was" } else { "s were" }
    );
    for (job, title) in jobs {
        let _ = writeln!(out, "  {job}  {title}");
    }
    out.push_str(
        "resume them with `athena drain`, which starts a detached worker that retries each from where it stopped.\n",
    );
    Some(out)
}

/// `athena drain-stop`: what was asked and what was found.
pub fn drain_stop(outcome: &crate::drain::StopOutcome) -> String {
    use crate::drain::StopOutcome;
    match outcome {
        StopOutcome::Asked(drain) => format!(
            "stop asked for: drain pid {} finishes its current job and starts no further one; run `athena drain-stop --wait` or `athena drain-status` to see when it has exited\n",
            drain.pid
        ),
        StopOutcome::Exited(drain) => {
            format!("drain pid {} finished its job and exited\n", drain.pid)
        }
        StopOutcome::TimedOut(drain, waited) => format!(
            "drain pid {} is still on its job after {}s; the stop is still asked for and it will exit at the next job boundary; run `athena drain-stop --wait` to wait again\n",
            drain.pid,
            waited.as_secs()
        ),
        StopOutcome::NotRunning(why) => format!(
            "stop asked for, but no drain is running: {}; a drain started by a build before the pid file existed would still stop at its next job boundary\n",
            why.reason()
        ),
    }
}

/// `athena drain-restart`: the build the new drain runs, or why the old one has not exited yet.
pub fn drain_restart(outcome: &crate::drain::RestartOutcome) -> String {
    use crate::drain::RestartOutcome;
    match outcome {
        RestartOutcome::Started(report) => {
            let mut out = String::new();
            if let Some(old) = &report.old {
                let _ = writeln!(out, "old drain pid {} exited", old.pid);
            }
            let _ = writeln!(
                out,
                "drain restarted: pid {} runs {}",
                report.new.pid, report.new.build
            );
            let _ = writeln!(
                out,
                "it runs in the background, in its own session, and logs to {}; `athena drain-status` shows whether it is alive",
                report.log.display()
            );
            out
        }
        RestartOutcome::StillStopping(old, waited) => format!(
            "drain pid {} is still on its job after {}s. The stop is still asked for and no new drain was started; it exits at its next job boundary. Run `athena drain-restart` again then, or `athena drain` to start one yourself.\n",
            old.pid,
            waited.as_secs()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_run_notice_says_what_runs_for_how_long_and_how_to_check() {
        let q = Quantiles::new(1.0, 5.0, 60.0).unwrap();
        let log = Path::new("/state/workers/20261010-153012-k7q2.log");
        let text = run_notice("20261010-153012-k7q2", 4242, log, &q);
        for needle in [
            "runs the whole job 20261010-153012-k7q2 in a detached worker",
            "pid 4242",
            "its own session",
            "Estimate",
            "5s typical",
            "1m at the slow end",
            "/state/workers/20261010-153012-k7q2.log",
            "athena status",
            "worker ended",
            "kill -0 4242",
            "athena retry 20261010-153012-k7q2",
            "--foreground",
        ] {
            assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
        }
        for banned in ["in the foreground", "nohup", "setsid", "in this process"] {
            assert!(!text.contains(banned), "{banned:?} in:\n{text}");
        }
    }

    #[test]
    fn the_foreground_notice_keeps_the_old_caution() {
        let q = Quantiles::new(1.0, 5.0, 60.0).unwrap();
        let text = foreground_notice("20261010-153012-k7q2", 4242, &q);
        for needle in [
            "runs the whole job 20261010-153012-k7q2 here, in this process, in the foreground",
            "5s typical",
            "pid 4242",
            "kill -0 4242",
            "athena retry 20261010-153012-k7q2",
            "athena drain",
            "ends with its launcher",
            "Run without `--foreground` or `--json`",
        ] {
            assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
        }
        assert!(!text.contains("nohup"), "{text}");
    }

    #[test]
    fn the_reading_foreground_notice_says_the_work_ends_with_its_launcher() {
        let text = reading_foreground_notice();
        for needle in [
            "ends with its launcher",
            "athena retry",
            "athena drain",
            "Run without `--foreground`",
        ] {
            assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
        }
        // The strings the run notice test finds by first position must not appear before the job's own notice.
        for banned in [
            "candidate ",
            "verdict",
            "landed",
            "runs the whole job",
            "(pid ",
            "nohup",
        ] {
            assert!(!text.contains(banned), "{banned:?} in:\n{text}");
        }
    }

    #[test]
    fn the_queued_run_notice_says_the_job_is_recorded_and_how_to_resume() {
        let log = Path::new("/state/workers/20261010-153012-k7q2.log");
        let text = queued_run_notice("20261010-153012-k7q2", 4242, log);
        for needle in [
            "recorded the request as job 20261010-153012-k7q2 before reading anything",
            "pid 4242",
            "its own session",
            "kill -0 4242",
            "/state/workers/20261010-153012-k7q2.log",
            "athena status",
            "athena go 20261010-153012-k7q2",
            "athena drain",
            "athena retry 20261010-153012-k7q2",
            "--foreground",
        ] {
            assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
        }
        assert_eq!(text.matches("in a detached worker").count(), 1, "{text}");
        for banned in ["in the foreground", "nohup", "in this process"] {
            assert!(!text.contains(banned), "{banned:?} in:\n{text}");
        }
    }

    #[test]
    fn the_drain_notice_says_it_runs_in_a_detached_worker_with_its_log_and_the_foreground_way() {
        let log = Path::new("/state/drain.log");
        let text = drain_notice(4242, log, "athena 0.1.0 (commit abc123)");
        for needle in [
            "runs the drain in a detached worker",
            "pid 4242",
            "its own session",
            "athena 0.1.0 (commit abc123)",
            "/state/drain.log",
            "`athena drain-status`",
            "`athena drain-stop --wait`",
            "resumes the jobs it left interrupted",
            "`athena drain --foreground`",
        ] {
            assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
        }
        for banned in ["nohup", "setsid"] {
            assert!(!text.contains(banned), "{banned:?} in:\n{text}");
        }
    }

    #[test]
    fn the_drain_foreground_notice_names_the_caution_and_the_drain_restart_line_names_the_session()
    {
        let text = drain_foreground_notice(4242);
        for needle in [
            "runs the drain here, in this process (pid 4242)",
            "time limit",
            "Run without `--foreground` or `--json`",
        ] {
            assert!(text.contains(needle), "{needle:?} missing from:\n{text}");
        }
        let started = crate::drain::RestartOutcome::Started(crate::drain::RestartReport {
            old: None,
            new: crate::drain::PidRecord {
                pid: 7,
                started: "1".into(),
                build: "athena 0.1.0".into(),
                at: "2026-12-17T00:00:00Z".into(),
            },
            log: "/state/drain.log".into(),
        });
        let line = drain_restart(&started);
        assert!(line.contains("in its own session"), "{line}");
        assert!(!line.contains("process group"), "{line}");
    }

    #[test]
    fn the_trace_shows_the_note_of_a_worker_that_ended() {
        let mut t = trace_with_critique(None);
        assert!(!trace(&t).contains("worker  "), "{}", trace(&t));
        t.worker = Some("worker ended, exit code 1: error: x (log /l)".into());
        let text = trace(&t);
        assert!(
            text.contains("worker      worker ended, exit code 1: error: x (log /l)"),
            "{text}"
        );
    }

    #[test]
    fn forecast_headline_lines_start_with_the_forecasts_label_and_show_each_class() {
        let head = |class: &str, reader: Option<f64>| athena_core::status::ClassHeadline {
            class: class.into(),
            scored_jobs: 3,
            reader_mean_brier: reader,
            reference_mean_brier: Some(0.25),
        };
        let text = forecast_headline_lines(&[head("docs", Some(0.12)), head("code", None)]);
        let rows: Vec<&str> = text.lines().collect();
        assert_eq!(
            rows[0],
            "forecasts   docs: 3 scored · mean event Brier reader 0.120 · reference 0.250"
        );
        assert_eq!(
            rows[1],
            "            code: 3 scored · mean event Brier reader - · reference 0.250"
        );
        assert_eq!(forecast_headline_lines(&[]), "");
    }

    /// A trace of a job with one critique whose stored misread field is `misread`.
    fn trace_with_critique(misread: Option<&str>) -> JobTrace {
        use athena_data::records::{Critique, CritiqueVerdict};
        let critique = Critique {
            job: athena_data::JobId::parse("20261114-012353-pbvc").unwrap(),
            round: 1,
            at: jiff::Timestamp::UNIX_EPOCH,
            invocation_seq: None,
            agent_verdict: Some(CritiqueVerdict::Accept),
            final_verdict: CritiqueVerdict::Accept,
            findings: vec![],
            request_reading_mismatch: misread.map(String::from),
            summary: None,
        };
        JobTrace {
            id: "20261114-012353-pbvc".into(),
            state: "failed".into(),
            request: None,
            readings: vec![],
            corrections: vec![],
            accepted_reading: None,
            owner: None,
            verifier: None,
            invocations: vec![],
            plan: None,
            plans: vec![],
            critiques: vec![critique],
            candidate: None,
            verification: None,
            outcome: None,
            later_outcome: None,
            score: None,
            interventions: vec![],
            introspections: vec![],
            commits: vec![],
            directory: "records/jobs/x".into(),
            worker: None,
        }
    }

    #[test]
    fn the_trace_shows_a_misread_line_only_when_the_stored_field_is_set() {
        // The stored field is set only when the critic's `request_misread` was true.
        assert!(!trace(&trace_with_critique(None)).contains("misread the request"));
        let text = trace(&trace_with_critique(Some(
            "It reads the request as a refactor",
        )));
        assert!(
            text.contains("misread the request: It reads the request as a refactor"),
            "{text}"
        );
    }

    use athena_core::gh::{Checks, PrReport};
    use athena_core::pr::{LinkState, PrLink};

    fn report(checks: Checks, reruns: u32, test: Option<&str>) -> PrReport {
        PrReport {
            link: PrLink {
                pr_number: 7,
                host: "github.com".into(),
                repository: "example/project".into(),
                head: "abc".into(),
                job: "j".into(),
                state: LinkState::Open,
                merged_commit: None,
                base_jobs: Vec::new(),
            },
            checks: Some(checks),
            merge_requested: false,
            reruns,
            failing_test: test.map(str::to_string),
            warnings: Vec::new(),
        }
    }

    fn plan_entry(id: &str, title: &str) -> athena_core::plan::PlanEntry {
        athena_core::plan::PlanEntry::bare(id, title)
    }

    fn drain_report() -> crate::drain::Report {
        crate::drain::Report {
            stop: crate::drain::Stop::QueueEmpty,
            jobs: Vec::new(),
            spent_usd: 0.0,
            budget_usd: 5.0,
            target_rating: 4,
            landed: 0,
            page_unchanged: true,
            outcome_changed: false,
            rating: None,
            held_back: None,
            queued: Vec::new(),
            waiting: Vec::new(),
            plan_groups: Vec::new(),
            plan_group_sizes: Vec::new(),
            unplanned: 0,
            refused: Vec::new(),
            notes: Vec::new(),
            rebuild_output: None,
            restart: None,
            rebases: Default::default(),
            improvement_turns: Vec::new(),
        }
    }

    #[test]
    fn the_plan_names_each_item_that_takes_the_improvement_turn_and_each_promotion() {
        use athena_core::plan::{Demotion, ImprovementTurn, Plan, Priority, RepeatPromotion};
        let mut plan = Plan {
            order: vec!["u1".into(), "u2".into(), "s1".into(), "h1".into()],
            groups: vec![
                vec!["u1".into(), "u2".into()],
                vec!["s1".into()],
                vec!["h1".into()],
            ],
            ..Plan::default()
        };
        let shown = |plan: &Plan| {
            plan_text(crate::drain::PlanReport {
                entries: vec![
                    plan_entry("u1", "Person one"),
                    plan_entry("u2", "Person two"),
                    plan_entry("s1", "Steward fix"),
                    plan_entry("h1", "Hestia fix"),
                ],
                plan: plan.clone(),
                spent_usd: 0.0,
                notes: Vec::new(),
                frontier: Default::default(),
            })
        };
        // Nothing takes a turn and nothing is promoted: neither line is printed.
        let plain = shown(&plan);
        assert!(
            !plain.contains("turn  ") && !plain.contains("promoted"),
            "{plain}"
        );

        plan.turns = vec![ImprovementTurn {
            id: "s1".into(),
            position: 3,
            moved: true,
        }];
        plan.promoted = vec![RepeatPromotion {
            id: "h1".into(),
            jobs: 3,
            from: Priority::Normal,
        }];
        let text = shown(&plan);
        let turn = text.lines().find(|l| l.starts_with("turn ")).expect(&text);
        assert!(
            turn.contains("s1 · Steward fix takes the improvement turn at dispatch 3"),
            "{turn}"
        );
        assert!(
            !text
                .lines()
                .any(|l| l.starts_with("turn ") && l.contains("h1"))
        );
        let promoted = text
            .lines()
            .find(|l| l.starts_with("promoted "))
            .expect(&text);
        assert!(
            promoted.contains(
                "h1 · Hestia fix: cause recorded in 3 jobs, raised from normal to urgent"
            ),
            "{promoted}"
        );
        assert!(!promoted.contains("demoted"), "{promoted}");

        // A full urgent tier demoted the raised request again: the same line says so.
        plan.demoted = vec![Demotion {
            id: "h1".into(),
            from: Priority::Urgent,
            to: Priority::High,
            cap: 3,
        }];
        let text = shown(&plan);
        let promoted = text
            .lines()
            .find(|l| l.starts_with("promoted "))
            .expect(&text);
        assert!(
            promoted.contains("then demoted to high: the urgent tier was over its cap of 3"),
            "{promoted}"
        );
    }

    fn plan_text(report: crate::drain::PlanReport) -> String {
        plan(&report)
    }

    #[test]
    fn the_frontier_text_lists_ready_blocked_and_unlocks_with_the_origin() {
        use athena_core::plan::{
            Blocker, Frontier, FrontierItem, FrontierState, Origin, OriginKind,
        };
        let item = |id: &str, state, reason: &str| FrontierItem {
            id: id.into(),
            title: format!("Title {id}"),
            state,
            reason: reason.into(),
            blockers: Vec::new(),
            unlocks: Vec::new(),
            downstream: 0,
            origin: None,
            owed_read: None,
        };
        let mut a = item("a1", FrontierState::Ready, "");
        a.unlocks = vec!["b2".into()];
        a.downstream = 3;
        a.origin = Some(Origin {
            kind: OriginKind::Person,
            label: "person (cli)".into(),
            request: Some("a1".into()),
        });
        let mut b = item("b2", FrontierState::Blocked, "waits on a1");
        b.blockers = vec![Blocker {
            id: "a1".into(),
            why: "open, not done yet".into(),
        }];
        let mut g = item("g7", FrontierState::NeedsReading, "owes a diagnosed read");
        g.owed_read = Some("owes a diagnosed read since 2026-10-01 (79 days)".into());
        let text = frontier(&Frontier {
            items: vec![a, g, b],
        });
        assert!(
            text.contains("3 open: 1 ready, 1 need reading, 1 blocked, 0 flagged"),
            "{text}"
        );
        assert!(text.contains("ready       a1 · Title a1"), "{text}");
        assert!(text.contains("from        person (cli)"), "{text}");
        assert!(text.contains("unlocks     b2 (+3 downstream)"), "{text}");
        assert!(text.contains("blocked     b2 · Title b2"), "{text}");
        assert!(
            text.contains("blocked on  a1: open, not done yet"),
            "{text}"
        );
        assert!(
            text.contains("owes a diagnosed read since 2026-10-01 (79 days)"),
            "{text}"
        );
        assert!(text.contains("unlocks     nothing"), "{text}");
        assert_eq!(
            frontier(&Frontier::default()),
            "frontier    nothing is open\n"
        );
    }

    #[test]
    fn the_drain_report_lists_the_items_that_took_the_improvement_turn() {
        let mut report = drain_report();
        let none = drain(&report);
        assert!(!none.contains("improvement"), "{none}");
        report.improvement_turns = vec![
            crate::drain::ImprovementTaken {
                job: "20261107-000000-aaaa".into(),
                title: "Steward fix".into(),
                dispatch: 3,
                moved: true,
            },
            crate::drain::ImprovementTaken {
                job: "20261107-000000-bbbb".into(),
                title: "Hestia fix".into(),
                dispatch: 6,
                moved: false,
            },
        ];
        let text = drain(&report);
        for line in [
            "improvement 20261107-000000-aaaa · Steward fix took the improvement turn at dispatch 3",
            "improvement 20261107-000000-bbbb · Hestia fix took the improvement turn at dispatch 6",
        ] {
            assert!(text.lines().any(|l| l == line), "{line:?} not in\n{text}");
        }
    }

    #[test]
    fn the_drain_printers_say_why_no_drain_runs_and_which_build_started() {
        use crate::drain::{
            DrainState, NotRunning, PidRecord, RestartOutcome, RestartReport, StopOutcome,
        };
        use std::time::Duration;
        let record = |pid| PidRecord {
            pid,
            started: "123".into(),
            build: "athena 0.1.0 (commit abcdef123456)".into(),
            at: "2026-11-05T20:00:00Z".into(),
        };
        let running = drain_status(&DrainState::Running(record(41)), true);
        assert!(running.contains("drain running: pid 41"), "{running}");
        assert!(running.contains("abcdef123456"), "{running}");
        assert!(running.contains("stop asked for"), "{running}");
        for (why, words) in [
            (NotRunning::Missing, "no pid file"),
            (NotRunning::Unreadable("bad json".into()), "bad json"),
            (NotRunning::Dead(7), "has exited"),
            (NotRunning::Recycled(7), "different process"),
        ] {
            let text = drain_status(&DrainState::NotRunning(why.clone()), false);
            assert!(text.starts_with("no drain is running"), "{text}");
            assert!(text.contains(words), "{text}");
            assert!(drain_stop(&StopOutcome::NotRunning(why)).contains(words));
        }
        let started = drain_restart(&RestartOutcome::Started(RestartReport {
            old: Some(record(41)),
            new: record(42),
            log: "/state/drain.log".into(),
        }));
        assert!(started.contains("old drain pid 41 exited"), "{started}");
        assert!(
            started.contains("pid 42 runs athena 0.1.0 (commit abcdef123456)"),
            "{started}"
        );
        assert!(started.contains("/state/drain.log"), "{started}");
        let waiting = drain_restart(&RestartOutcome::StillStopping(
            record(41),
            Duration::from_secs(90),
        ));
        assert!(waiting.contains("no new drain was started"), "{waiting}");
        assert!(waiting.contains("athena drain-restart"), "{waiting}");
    }

    #[test]
    fn the_trend_line_lists_improving_and_worse_classes() {
        use athena_core::class_trend::{ClassChange, ClassTrend};
        let change = |class: &str, older, newer, after: Option<&str>| ClassChange {
            class: class.into(),
            jobs: 6,
            older_median: older,
            newer_median: newer,
            after_job: after.map(str::to_string),
        };
        let text = trend_section(&ClassTrend {
            compared: 2,
            improving: vec![change("docs", 20.0, 9.0, None)],
            worse: vec![change("code", 10.0, 22.0, Some("20261027-080000-aaaa"))],
        });
        assert!(text.starts_with("trend       2 class(es)"), "{text}");
        assert!(text.contains("improving: docs 20.0 to 9.0 min"), "{text}");
        assert!(
            text.contains("worse: code 10.0 to 22.0 min over 6 jobs; the rise followed landed job 20261027-080000-aaaa"),
            "{text}"
        );
    }

    #[test]
    fn repeated_causes_are_listed_with_their_counts_and_the_request_that_addresses_them() {
        use athena_core::hestia::{AddressingRequest, RepeatedCause};
        let cause = |request| RepeatedCause {
            key: "class:20261027-090001-1abc".into(),
            class: Some("Reading ignores the earlier finding (20261027-090001-1abc)".into()),
            cause: "The reading stage does not load the earlier verdict.".into(),
            introspections: vec!["20261027-090010-1abc".into(), "20261027-090020-1abc".into()],
            jobs: vec!["20261027-080000-aaaa".into(), "20261027-080100-bbbb".into()],
            request,
        };
        let text = repeated_causes_section(&[
            cause(Some(AddressingRequest {
                job: "20261027-090030-cccc".into(),
                state: "queued".into(),
                landed: false,
            })),
            cause(None),
        ]);
        assert!(
            text.starts_with("repeated    2 time(s) in 2 jobs"),
            "{text}"
        );
        assert!(
            text.contains("request 20261027-090030-cccc (queued)"),
            "{text}"
        );
        assert!(text.contains("no request yet"), "{text}");
        assert!(
            text.contains("introspections: 20261027-090010-1abc, 20261027-090020-1abc"),
            "{text}"
        );
        assert_eq!(repeated_causes_section(&[]), "");
        assert_eq!(learning_section(&[], true), "");
        let lines = ["learning: c (FC-1) · request j (landed) · o".to_string()];
        assert_eq!(
            learning_section(&lines, true),
            "repeated    learning: c (FC-1) · request j (landed) · o\n"
        );
        assert!(learning_section(&lines, false).starts_with("            learning:"));
    }

    #[test]
    fn dormant_causes_are_listed_apart_with_their_stage() {
        use athena_core::hestia::{DormantCause, RepeatedCause, Stage};
        let dormant = DormantCause {
            stage: Stage::Planner,
            cause: RepeatedCause {
                key: "cause:the planner drops acceptance".into(),
                class: None,
                cause: "The planner drops acceptance.".into(),
                introspections: vec!["20261027-090010-1abc".into(), "20261027-090020-1abc".into()],
                jobs: vec!["20261027-080000-aaaa".into(), "20261027-080100-bbbb".into()],
                request: None,
            },
        };
        let text = dormant_causes_section(&[dormant]);
        assert!(
            text.starts_with("dormant     2 time(s) in 2 jobs"),
            "{text}"
        );
        assert!(
            text.contains("planner stage is off in athena.toml, no request queued"),
            "{text}"
        );
        assert!(
            text.contains("introspections: 20261027-090010-1abc"),
            "{text}"
        );
        assert_eq!(dormant_causes_section(&[]), "");
    }

    #[test]
    fn planning_cost_lines_show_both_groups_the_cutover_and_the_measured_numbers() {
        let group = |jobs, rounds, cost, own_rounds, own_cost| PlanningGroup {
            jobs,
            mean_rounds: rounds,
            mean_cost_usd: cost,
            own_mean_rounds: own_rounds,
            own_mean_cost_usd: own_cost,
        };
        let text = planning_cost_lines(&PlanningCost {
            before: group(4, 5.5, 1.25, 3.0, 0.75),
            after: group(1, 2.0, 0.4, 2.0, 0.4),
            first_resumed: Some(("20261026-150803-c7d4".into(), "2026-10-26T15:08:03Z".into())),
        });
        assert!(text.contains("measured from records"), "{text}");
        assert!(
            text.contains("before: 4 landed · 5.5 rounds, $1.25 per job (own 3.0, $0.75)"),
            "{text}"
        );
        assert!(
            text.contains("after:  1 landed · 2.0 rounds, $0.40 per job (own 2.0, $0.40)"),
            "{text}"
        );
        assert!(
            text.contains(
                "since the first resumed planning (20261026-150803-c7d4, 2026-10-26T15:08:03Z)"
            ),
            "{text}"
        );

        let none = planning_cost_lines(&PlanningCost {
            before: group(2, 3.0, 0.5, 3.0, 0.5),
            after: PlanningGroup::default(),
            first_resumed: None,
        });
        assert!(
            none.contains("after:  no planning has resumed yet"),
            "{none}"
        );
        assert!(!none.contains("since the first"), "{none}");
    }

    #[test]
    fn gate_counts_lines_print_each_gates_ends_and_overruled_count_in_the_order_given() {
        let gate = |gate: &str, ends: u32, disagreements: u32| GateCount {
            gate: gate.into(),
            ends,
            disagreements,
        };
        let text = gate_counts_lines(&[gate("test", 5, 5), gate("fmt", 2, 0)]);
        assert!(text.starts_with("gates       ended / overruled"), "{text}");
        assert!(text.contains("overruled (a later try landed the same change)"));
        let test = text.find("test: ended 5 · overruled 5").expect(&text);
        let fmt = text.find("fmt: ended 2 · overruled 0").expect(&text);
        assert!(test < fmt, "{text}");
    }

    #[test]
    fn producer_settings_lines_list_the_three_measures_per_model_and_effort() {
        let stats = |effort: &str, landed: usize, cost: Option<f64>| ProducerSettingStats {
            model: "claude-sonnet-5-5".into(),
            effort: effort.into(),
            jobs: 4,
            verified: 4,
            first_pass: 3,
            first_pass_rate: Some(0.75),
            landed,
            landed_share: landed as f64 / 4.0,
            total_cost_usd: 6.0,
            cost_per_landed_usd: cost,
        };
        let text =
            producer_settings_lines(&[stats("medium", 2, Some(3.0)), stats("high", 0, None)]);
        assert!(
            text.contains("claude-sonnet-5-5 · medium: 4 jobs · first-pass 75% (3 of 4) · landed 50% (2 of 4) · cost per landed job $3.00"),
            "{text}"
        );
        // Nothing landed: no cost per landed job, and a landed share of zero rather than a success.
        let high = text.lines().find(|l| l.contains("· high:")).expect(&text);
        assert!(
            high.contains("landed 0% (0 of 4) · cost per landed job n/a"),
            "{text}"
        );
        let mut unverified = stats("low", 0, None);
        unverified.verified = 0;
        unverified.first_pass = 0;
        unverified.first_pass_rate = None;
        let text = producer_settings_lines(&[unverified]);
        assert!(text.contains("first-pass n/a"), "{text}");
    }

    #[test]
    fn specialization_lines_start_a_line_and_list_classes_with_flag_or_not_enough_jobs() {
        let setting = |effort: &str, jobs: usize, landed: usize| ProducerSettingStats {
            model: "m".into(),
            effort: effort.into(),
            jobs,
            verified: jobs,
            first_pass: landed,
            first_pass_rate: Some(landed as f64 / jobs as f64),
            landed,
            landed_share: landed as f64 / jobs as f64,
            total_cost_usd: 1.0,
            cost_per_landed_usd: None,
        };
        let class = |name: &str, verdict| ClassSpecialization {
            class: name.into(),
            baseline_model: "m".into(),
            baseline_effort: "medium".into(),
            settings: vec![setting("medium", 4, 1), setting("high", 3, 3)],
            verdict,
        };
        let text = specialization_lines(&[
            class(
                "code",
                SpecializationVerdict::Helps {
                    model: "m".into(),
                    effort: "high".into(),
                },
            ),
            class("docs", SpecializationVerdict::NotEnoughJobs),
        ]);
        assert!(text.starts_with("specialization   per class"), "{text}");
        assert!(
            text.contains("code: specialization helps: m · high beat the default"),
            "{text}"
        );
        assert!(text.contains("docs: not enough jobs"), "{text}");
        assert!(
            text.contains("m · high: 3 jobs · first-pass 100% (3 of 3) · landed 100% (3 of 3)"),
            "{text}"
        );
        // No classes: nothing is printed, so empty records never read as shown.
        assert_eq!(specialization_lines(&[]), "");
    }

    fn keep_rule(landed: usize, planned: usize, verdict: KeepVerdict) -> KeepRule {
        KeepRule {
            planned,
            landed,
            share: landed as f64 / planned as f64,
            baseline_share: 0.64,
            total_cost_usd: 100.0,
            cost_per_landed_usd: Some(100.0 / landed as f64),
            first_round_accepted: 20,
            first_round_planned: 40,
            first_round_accept_rate: Some(0.5),
            verdict,
            later_harm: LaterHarm::default(),
        }
    }

    #[test]
    fn keep_rule_lines_show_later_cited_landings_for_planned_and_unplanned_jobs_beside_the_share() {
        use athena_core::status::LaterHarmGroup;
        let mut rule = keep_rule(28, 51, KeepVerdict::Keep);
        rule.later_harm = LaterHarm {
            planned: LaterHarmGroup {
                jobs: 51,
                landed: 28,
                share: Some(28.0 / 51.0),
                cited: 3,
                failures: 2,
                reverts: 0,
                fixes: 1,
            },
            unplanned: LaterHarmGroup::default(),
        };
        let text = keep_rule_lines(&rule);
        assert!(
            text.contains("landings later cited as the cause of a failure, revert or fix job:"),
            "{text}"
        );
        assert!(
            text.contains(
                "planned   3 of 28 landings cited (2 failure · 0 revert · 1 fix) · 28 of 51 jobs landed (55%)"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "unplanned 0 of 0 landings cited (0 failure · 0 revert · 0 fix) · 0 of 0 jobs landed (n/a)"
            ),
            "{text}"
        );
    }

    #[test]
    fn keep_rule_lines_show_the_measures_and_a_breach_line_only_when_breached() {
        let text = keep_rule_lines(&keep_rule(28, 51, KeepVerdict::Breach));
        for want in [
            "28 of 51 planned jobs landed (55%)",
            "baseline 64%",
            "cost per landed job $3.57",
            "first-round accept rate 50% (20 of 40)",
        ] {
            assert!(text.contains(want), "{want}: {text}");
        }
        let breach = text.lines().find(|l| l.contains("BREACH")).expect(&text);
        assert!(breach.contains("28 of 51") && breach.contains("55%") && breach.contains("64%"));

        let off = keep_rule_lines(&keep_rule(60, 100, KeepVerdict::TurnOff));
        assert!(
            off.contains("BREACH: the keep rule says turn planning off"),
            "{off}"
        );

        let kept = keep_rule_lines(&keep_rule(40, 51, KeepVerdict::Keep));
        assert!(
            kept.contains("40 of 51 planned jobs landed (78%)"),
            "{kept}"
        );
        assert!(!kept.contains("BREACH"), "{kept}");

        let mut none = keep_rule(0, 5, KeepVerdict::Breach);
        none.cost_per_landed_usd = None;
        none.first_round_accept_rate = None;
        let none = keep_rule_lines(&none);
        assert!(
            none.contains("cost per landed job n/a · first-round accept rate n/a"),
            "{none}"
        );
    }

    #[test]
    fn status_lines_show_a_non_normal_priority_and_the_plan_item_always_shows_one() {
        use athena_core::plan::Priority;
        let line = |priority| athena_core::status::JobLine {
            id: "j".into(),
            state: "open".into(),
            title: "t".into(),
            class: None,
            cost_usd: 0.0,
            plan: Some("plan accepted r1".into()),
            priority,
            hold: None,
            retried_as: None,
            on_hold: false,
            set_aside: None,
            worker: None,
        };
        let mut ended = line(Priority::Normal);
        ended.worker = Some("worker ended, exit code 1: error: x (log /l)".into());
        assert_eq!(
            plan_suffix(&ended),
            " · plan accepted r1 · worker ended, exit code 1: error: x (log /l)"
        );
        assert_eq!(
            plan_suffix(&line(Priority::High)),
            " · priority high · plan accepted r1"
        );
        assert_eq!(plan_suffix(&line(Priority::Normal)), " · plan accepted r1");
        let mut held = line(Priority::Low);
        held.on_hold = true;
        assert_eq!(
            plan_suffix(&held),
            " · priority low · plan accepted r1 · on hold"
        );
    }

    #[test]
    fn an_on_hold_item_is_listed_on_a_held_line() {
        use athena_core::plan::{Plan, PlanEntry, Priority};
        let mut entry = PlanEntry::bare("20261030-000000-abcd", "Hold me");
        entry.priority = Priority::Urgent;
        entry.goal = "g".into();
        entry.rung = Some(athena_data::roles::Ladder::Implementation);
        entry.acceptance = vec!["it works".into()];
        let report_of = |entry: &PlanEntry| {
            let plan = Plan::build(std::slice::from_ref(entry));
            crate::drain::PlanReport {
                entries: vec![entry.clone()],
                plan,
                notes: Vec::new(),
                spent_usd: 0.0,
                frontier: Default::default(),
            }
        };
        entry.on_hold = true;
        let text = plan(&report_of(&entry));
        assert!(text.contains("1 held back"), "{text}");
        let line = text.lines().find(|l| l.starts_with("held")).expect(&text);
        assert!(
            line.contains("20261030-000000-abcd") && line.contains("on hold"),
            "{line}"
        );
        entry.on_hold = false;
        let text = plan(&report_of(&entry));
        assert!(text.contains("0 held back"), "{text}");
        assert!(!text.lines().any(|l| l.starts_with("held")), "{text}");
    }

    #[test]
    fn status_shows_each_duty_with_its_last_run_and_next_due_and_marks_the_overdue_one() {
        use athena_core::hestia::DutyStanding;
        let duty = |id: &str, last: Option<&str>, next: &str, overdue: bool| DutyStanding {
            id: id.into(),
            name: "A duty".into(),
            cadence: "every landing".into(),
            runs_in: "somewhere".into(),
            last_run: last.map(|t| t.parse().unwrap()),
            last_failed_at: None,
            next_due: next.into(),
            overdue,
        };
        let text = duties_lines(&[
            duty(
                "code-health",
                Some("2026-10-27T09:00:01Z"),
                "at the next landing",
                false,
            ),
            duty("keep-rule", None, "due now (never run)", true),
        ]);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].starts_with("duties"), "{text}");
        assert!(lines[0].contains("last run 2026-10-27T09:00:01Z"), "{text}");
        assert!(lines[0].contains("next due at the next landing"), "{text}");
        assert!(!lines[0].contains("OVERDUE"), "{text}");
        assert!(lines[1].contains("last run never"), "{text}");
        assert!(lines[1].ends_with("OVERDUE"), "{text}");
        assert!(duties_lines(&[]).is_empty());
    }

    #[test]
    fn status_line_shows_retried_as() {
        let line = athena_core::status::JobLine {
            id: "old".into(),
            state: "interrupted".into(),
            title: "t".into(),
            class: None,
            cost_usd: 0.0,
            plan: None,
            priority: athena_core::plan::Priority::Normal,
            hold: None,
            retried_as: Some("20260101-000000-abcd".into()),
            on_hold: false,
            set_aside: None,
            worker: None,
        };
        assert_eq!(plan_suffix(&line), " · retried as 20260101-000000-abcd");
        let mut set_aside = line.clone();
        set_aside.retried_as = None;
        set_aside.set_aside = Some("needs rewording: refused by reading rule x: y.".into());
        assert_eq!(
            plan_suffix(&set_aside),
            " · needs rewording: refused by reading rule x: y."
        );
    }

    #[test]
    fn status_renders_code_health_as_an_aligned_table_with_limits_and_suite_time() {
        use athena_core::code_health::{Breach, CodeHealth, FileHealth};
        let file = |path: &str, lines: u32, weekly: u32, over: bool| FileHealth {
            path: path.into(),
            lines,
            longest_fn: 40,
            longest_fn_name: "f".into(),
            weekly_landings: weekly,
            citations: 3,
            limit_lines: 2000,
            limit_fn: 200,
            breaches: if over {
                vec![Breach::FileLength { lines }]
            } else {
                vec![]
            },
        };
        let health = CodeHealth {
            files: vec![
                file("crates/athena-core/src/run.rs", 2412, 6, true),
                file("crates/athena-core/src/pr.rs", 310, 0, false),
            ],
            suite_seconds: Some(612.5),
        };
        let text = code_health_section(&health);
        assert!(text.contains("2000 production lines per file"), "{text}");
        assert!(text.contains("200 lines per function"), "{text}");
        assert!(
            text.contains("1500 lines with 5 or more landings"),
            "{text}"
        );
        assert!(text.contains("test suite run time: 612.5s"), "{text}");
        let header = text.lines().find(|l| l.contains("FILE")).unwrap();
        for name in [
            "LINES",
            "LONGEST FN",
            "LANDINGS 7D",
            "CITED",
            "LIMITS",
            "OVER",
        ] {
            assert!(header.contains(name), "{header}");
        }
        let over = text.lines().find(|l| l.contains("run.rs")).unwrap();
        let under = text.lines().find(|l| l.contains("pr.rs")).unwrap();
        let col = |line: &str, needle: &str| line.find(needle).unwrap();
        assert_eq!(col(header, "LINES"), col(over, "2412"));
        assert_eq!(col(header, "LINES"), col(under, "310"));
        assert_eq!(col(header, "LIMITS"), col(over, "2000 / 200"));
        assert_eq!(col(header, "OVER"), col(over, "yes: file length"));
        assert_eq!(col(header, "OVER"), col(under, "no"));
        assert!(text.contains("1 file(s) over a limit"), "{text}");
    }

    #[test]
    fn status_lists_flagged_and_paused_lines() {
        use athena_core::scope_guard::{LineMark, MarkNumbers, SignalFact};
        let mark = |level: &str, line: &str, signal: &str| LineMark {
            level: level.into(),
            line: line.into(),
            job: line.into(),
            at: "2026-10-26T00:00:00Z".into(),
            signals: vec![SignalFact {
                signal: signal.into(),
                level: level.into(),
                detail: "two rejections".into(),
            }],
            numbers: MarkNumbers {
                attempts: 2,
                rejections: 2,
                spend_usd: 0.5,
                forecast_p90_usd: 0.0,
                agent_minutes: 3,
                matched_criterion: None,
            },
            reason: "r".into(),
            lift: "narrow the request".into(),
        };
        assert_eq!(lines_section(&[]), "", "no marks, no section");
        let text = lines_section(&[mark("pause", "line-p", "T4"), mark("flag", "line-f", "T1")]);
        let paused = text.lines().find(|l| l.contains("line-p")).unwrap();
        assert!(paused.contains("paused") && paused.contains("T4"), "{text}");
        let flagged = text.lines().find(|l| l.contains("line-f")).unwrap();
        assert!(
            flagged.contains("flagged") && flagged.contains("T1"),
            "{text}"
        );
        assert!(text.contains("to lift: narrow the request"), "{text}");
    }

    #[test]
    fn a_red_report_names_the_test_and_says_the_failed_job_was_re_run_once() {
        let text = land_pr(&report(Checks::Red, 1, Some("gh::tests::x")));
        assert!(text.contains("test gh::tests::x failed"), "{text}");
        assert!(text.contains("re-run once"), "{text}");
        assert!(text.contains("nothing was merged"), "{text}");
    }

    #[test]
    fn a_red_report_names_the_test_even_when_nothing_was_re_run() {
        let text = land_pr(&report(Checks::Red, 0, Some("gh::tests::x")));
        assert!(text.contains("test gh::tests::x failed"), "{text}");
        assert!(!text.contains("re-run"), "{text}");
    }

    #[test]
    fn a_red_report_with_no_name_says_so() {
        let text = land_pr(&report(Checks::Red, 1, None));
        assert!(text.contains("could not be named"), "{text}");
    }

    #[test]
    fn a_green_report_after_a_rerun_says_so() {
        let text = land_pr(&report(Checks::Green, 1, None));
        assert!(text.contains("re-run once and then passed"), "{text}");
        assert!(!land_pr(&report(Checks::Green, 0, None)).contains("re-run"));
    }

    #[test]
    fn a_refused_merge_with_pending_checks_is_shown_as_waiting_to_merge() {
        let mut refused = report(Checks::Pending, 0, None);
        refused.merge_requested = true;
        let text = land_pr(&refused);
        assert!(text.contains("waiting to merge"), "{text}");
        assert!(text.contains("repository rules"), "{text}");
        // Pending checks with no merge asked for keep the plain text.
        let plain = land_pr(&report(Checks::Pending, 0, None));
        assert!(!plain.contains("waiting to merge"), "{plain}");
        assert!(plain.contains("checks are not finished"), "{plain}");
    }

    #[test]
    fn the_json_report_carries_the_rerun_and_the_failing_test() {
        let json = serde_json::to_value(report(Checks::Red, 1, Some("gh::tests::x"))).unwrap();
        assert_eq!(json["reruns"], 1);
        assert_eq!(json["failing_test"], "gh::tests::x");
    }

    #[test]
    fn durations_read_like_people_write_them() {
        assert_eq!(duration(42.0), "42s");
        assert_eq!(duration(240.0), "4m");
        assert_eq!(duration(365.0), "6m05s");
        assert_eq!(duration(3900.0), "1h05m");
    }
}

/// End to end: records are committed in a temporary repository, `Athena::status` builds the view from them
/// through the real loader, and `status` prints it. Nothing is hand-built.
#[cfg(test)]
mod context_status_tests {
    use super::*;
    use athena_agent::fake::Script;
    use athena_data::records::{
        AnyRecord, Build, DriverInfo, Intervention, InterventionCategory, InterventionSource,
        Invocation, InvocationCaps, InvocationContext, InvocationOutcome, Job, JobKind, Outcome,
        OutcomeState, Owner, Role, Tokens, Totals,
    };
    use athena_data::{JobId, Quantity, RecordId, Unit};
    use athena_git::Git;
    use std::collections::BTreeMap;

    fn job_id(n: u32) -> JobId {
        JobId::parse(&format!("202611{n:02}-120000-k{n:03}")).unwrap()
    }

    fn tokens(v: f64) -> Quantity {
        Quantity::measured(v, Unit::Tokens, "result.usage")
    }

    /// A closed job of `class` that loaded `loaded` tokens (all as input) and ended as `state`.
    fn closed_job(n: u32, class: &str, loaded: f64, state: OutcomeState) -> Vec<AnyRecord> {
        let id = job_id(n);
        let job = Job {
            id: id.clone(),
            kind: JobKind::Request,
            title: "A job".into(),
            class_of_work: Some(class.into()),
            capability: None,
            accepted_reading: None,
            accepted_by: None,
            owner: Owner {
                role: "athena".into(),
                capability: None,
                model: None,
                note: None,
            },
            verifier_model: None,
            caps: None,
            base_commit: None,
            config_sha256: None,
            defaults_sha256: None,
            athena: None,
            driver: None,
            brief_sha256: None,
            dispatched_at: None,
            request_path: None,
            request_sha256: None,
            cost: None,
            tokens: None,
            note: None,
            pin: None,
            dispatch_branch: None,
            allowed_paths: None,
        };
        let invocation = Invocation {
            job: id.clone(),
            seq: 1,
            role: Role::Producer,
            driver: DriverInfo {
                name: "claude-code".into(),
                version: "2.1.299".into(),
            },
            athena: Build {
                version: "0.1.0".into(),
                source_commit: "0".repeat(40),
                dirty: false,
            },
            model: "m".into(),
            effort: None,
            context: InvocationContext {
                components: vec![],
                prompt_sha256: "0".repeat(64),
                prompt_tokens: tokens(1.0),
                host_baseline: tokens(600.0),
                tools: vec![],
            },
            caps: InvocationCaps {
                max_budget_usd: 1.0,
                timeout_s: 600,
            },
            started_at: "2026-11-01T12:00:00Z".parse().unwrap(),
            ended_at: "2026-11-01T12:05:00Z".parse().unwrap(),
            wall_time: Quantity::measured(60.0, Unit::Seconds, "athena clock"),
            tokens: Tokens {
                input: tokens(loaded),
                output: tokens(7777.0),
                cache_read: tokens(0.0),
                cache_write: tokens(0.0),
            },
            models_used: BTreeMap::new(),
            cost: Quantity::reported(0.5, Unit::Usd, "Claude Code total_cost_usd"),
            outcome: InvocationOutcome::Success,
            detail: None,
            turns: None,
            commands_run: vec![],
            policy_denials: vec![],
            reading_attempt: None,
        };
        let outcome = Outcome {
            job: id,
            state,
            reason: "r".into(),
            at: "2026-11-10T12:00:00Z".parse().unwrap(),
            totals: Some(Totals {
                cost_all: Quantity::reported(1.5, Unit::Usd, "Claude Code total_cost_usd"),
                cost_execution: Quantity::reported(1.0, Unit::Usd, "Claude Code total_cost_usd"),
                wall_time_execution: None,
                tokens: BTreeMap::new(),
                invocations: 1,
            }),
            branch: None,
            base_commit: None,
            candidate_commit: None,
            after_blocked: false,
            through_commit: None,
        };
        vec![
            AnyRecord::Job(Box::new(job)),
            AnyRecord::Invocation(Box::new(invocation)),
            AnyRecord::Outcome(Box::new(outcome)),
        ]
    }

    fn mistake_on(n: u32, class: &str, job: u32) -> AnyRecord {
        AnyRecord::Intervention(Intervention {
            id: RecordId::parse(&format!("20261105-1200{n:02}-1abc")).unwrap(),
            at: "2026-11-05T12:00:00Z".parse().unwrap(),
            what: "what".into(),
            why: "why".into(),
            class_of_work: class.into(),
            category: InterventionCategory::Mistake,
            job: Some(job_id(job)),
            source: InterventionSource::User,
            with_staged_changes: false,
        })
    }

    fn commit_records(git: &Git, root: &std::path::Path, records: &[AnyRecord]) {
        for r in records {
            let path = root.join(r.canonical_path());
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, r.to_json()).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run(["commit", "-q", "-m", "Add fixture records"])
            .unwrap();
    }

    fn context_lines(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut inside = false;
        for line in text.lines() {
            if line.starts_with("context ") {
                inside = true;
                found.push(line.to_string());
            } else if inside && line.starts_with("            ") {
                found.push(line.to_string());
            } else {
                inside = false;
            }
        }
        found
    }

    #[test]
    fn status_prints_the_context_line_from_seeded_records_and_not_without_them() {
        let repo = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let git = Git::at(repo.path());
        git.run(["init", "-q", "-b", "main"]).unwrap();
        for (key, value) in [
            ("user.name", "Test User"),
            ("user.email", "noreply@example.com"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            git.run(["config", key, value]).unwrap();
        }
        for (path, content) in [
            ("athena.toml", include_str!("../../../athena.toml")),
            ("defaults.toml", include_str!("../../../defaults.toml")),
            ("README.md", "# Demo\n"),
        ] {
            std::fs::write(repo.path().join(path), content).unwrap();
        }
        git.run(["add", "-A"]).unwrap();
        git.run([
            "commit",
            "-q",
            "-m",
            "Start a demo repository\n\nAthena-Job: bootstrap",
        ])
        .unwrap();
        // Status runs no agent: the script must never be called.
        let script: Script = Box::new(|_| panic!("status runs no agent"));
        let athena = athena_core::test_support::make_athena(
            &git,
            &state.path().join("repo"),
            vec![],
            script,
        );
        let shown =
            |athena: &athena_core::Athena| context_lines(&status(&athena.status().unwrap()));

        // No records: no context line.
        assert_eq!(shown(&athena), Vec::<String>::new());

        // Two landed jobs per class: below the floor, still no line.
        let mut thin = Vec::new();
        thin.extend(closed_job(1, "code", 1000.0, OutcomeState::Landed));
        thin.extend(closed_job(2, "code", 2000.0, OutcomeState::Landed));
        thin.extend(closed_job(5, "docs", 500.0, OutcomeState::Landed));
        thin.extend(closed_job(6, "docs", 1500.0, OutcomeState::Landed));
        commit_records(&git, repo.path(), &thin);
        assert_eq!(shown(&athena), Vec::<String>::new());

        // A third landed job in each class, one failed code job, and two mistakes on code jobs.
        let mut more = Vec::new();
        more.extend(closed_job(3, "code", 3000.0, OutcomeState::Landed));
        more.extend(closed_job(4, "code", 9000.0, OutcomeState::Failed));
        more.extend(closed_job(7, "docs", 1000.0, OutcomeState::Landed));
        more.push(mistake_on(1, "code", 1));
        more.push(mistake_on(2, "code", 4));
        commit_records(&git, repo.path(), &more);
        assert_eq!(
            shown(&athena),
            vec![
                "context     mean input, cache-read and cache-write tokens loaded per landed job, by class of work, with the landed share and the mistakes of the same closed jobs".to_string(),
                "            code: 2000 tokens per landed job over 3 landed jobs · landed 3 of 4 closed (75%) · 2 mistakes in those 4 jobs".to_string(),
                "            docs: 1000 tokens per landed job over 3 landed jobs · landed 3 of 3 closed (100%) · 0 mistakes in those 3 jobs".to_string(),
            ]
        );
    }
}
