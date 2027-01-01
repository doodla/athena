//! What a person gets to see: `status`, `show` and `report`. Each builds its facts as JSON and prints them as such or
//! in plain words.

use crate::agent::{records, spent_today};
use crate::config::Owner;
use crate::home::{Home, read_lines};
use crate::job::{self, Ask, From, Job, State, Waiting};
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::HashMap;

fn cost(home: &Home, id: &str) -> Result<f64> {
    Ok(records(home, id)?.iter().filter_map(|(_, record)| record.cost_usd).sum())
}

fn short(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    if line.chars().count() <= 80 { line.into() } else { line.chars().take(79).chain(['…']).collect() }
}

fn explain(waiting: &Waiting) -> String {
    format!(
        "Waiting since {:.0}; the same step is tried again at {:.0}, and nothing counts as failed: {}",
        waiting.since,
        waiting.again,
        waiting.what.lines().next().unwrap_or_default()
    )
}

pub fn status(home: &Home, as_json: bool) -> Result<()> {
    let jobs = job::all(home)?;
    let line = |(ask, job): &(Ask, Job)| {
        json!({"id": job.id, "state": job.state, "stage": job.stage, "round": job.round, "from": ask.from,
            "words": ask.words, "commit": job.commit, "waits_for": job.waits_for, "note": job.note})
    };
    let open: Vec<Value> = jobs.iter().filter(|(_, job)| !job.state.is_over()).map(line).collect();
    let mut landed: Vec<&(Ask, Job)> = jobs.iter().filter(|(_, job)| job.state == State::Landed).collect();
    landed.sort_by_key(|(_, job)| std::cmp::Reverse(job.ended));
    let landed: Vec<Value> = landed.into_iter().take(10).map(line).collect();
    let dropped = jobs.iter().rev().filter(|(_, job)| job.state == State::Dropped && job.broken_version.is_none());
    let dropped: Vec<Value> = dropped.take(5).map(line).collect();
    // Also a job that has landed, and only has to tell the notebook.
    let waiting: Vec<(&String, &Waiting)> =
        jobs.iter().filter_map(|(_, job)| Some((&job.id, job.waiting.as_ref()?))).collect();
    // Asking works before owner.toml is written, and so does looking.
    let owner = Owner::load(home);
    let (spent, unknown) = owner.as_ref().map_or(Ok((0.0, 0)), |owner| spent_today(home, owner))?;
    let limit = owner.as_ref().ok().map(|owner| owner.daily_usd);
    if as_json {
        let facts = json!({"open": open, "landed": landed, "dropped": dropped, "spent_today_usd": spent, "daily_usd": limit,
            "calls_of_unknown_cost": unknown,
            "waiting": waiting.iter().map(|(id, waiting)| json!({"id": id, "since": waiting.since, "again": waiting.again,
                "what": waiting.what})).collect::<Vec<_>>()});
        println!("{facts:#}");
        return Ok(());
    }
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    println!("Open jobs: {}", if open.is_empty() { "none" } else { "" });
    for job in &open {
        let waits = job["waits_for"].as_str().map_or(String::new(), |id| format!(" (waits for {id})"));
        println!(
            "  {}  {}{waits}  {}",
            text(&job["id"]),
            text(&job["state"]).replace('_', " "),
            short(&text(&job["words"]))
        );
        if job["state"] == "needs_you" {
            println!("      {}", short(&text(&job["note"])));
        }
    }
    for (id, waiting) in waiting {
        println!("{id} could not reach a service. {}", explain(waiting));
    }
    println!("Newest landed: {}", if landed.is_empty() { "none" } else { "" });
    for job in &landed {
        println!("  {}  {}", text(&job["id"]), short(&text(&job["words"])));
    }
    for job in &dropped {
        println!("  {}  dropped  {}", text(&job["id"]), short(&text(&job["words"])));
    }
    match limit {
        Some(limit) => println!("Spent today: ${spent:.2} of ${limit:.2}"),
        None => println!("Spent today: unknown, because owner.toml cannot be read"),
    }
    if unknown > 0 {
        println!("  {unknown} calls were cut off, or are going on, and have not said what they cost.");
    }
    Ok(())
}

pub fn show(home: &Home, id: &str, as_json: bool) -> Result<()> {
    let job = Job::load(home, id)?;
    let ask = job.ask(home)?;
    let calls_dir = home.job(id).join("calls");
    let mut calls = Vec::new();
    for (number, record) in records(home, id)? {
        let mut call = serde_json::to_value(&record)?;
        call["transcript"] = json!(calls_dir.join(format!("{number:02}-{}.jsonl", record.role.name())));
        calls.push(call);
    }
    let events = read_lines(&home.job(id).join("events.jsonl"))?;
    let total = cost(home, id)?;
    if as_json {
        let mut facts = serde_json::to_value(&job)?;
        facts["ask"] = serde_json::to_value(&ask)?;
        facts["cost_usd"] = json!(total);
        facts["minutes"] = json!(job.minutes());
        facts["events"] = json!(events);
        facts["calls"] = json!(calls);
        println!("{facts:#}");
        return Ok(());
    }
    println!("{id}: {}", job.state.name());
    let from = serde_json::to_value(ask.from)?;
    println!("Asked by {}: {}", from.as_str().unwrap_or_default(), ask.words);
    let part = |name: &str, text: &str| {
        if !text.trim().is_empty() {
            println!("{name}: {}", text.trim());
        }
    };
    part("Note", &job.note);
    if let Some(reply) = &job.reply {
        part("Understood as", &reply.understood);
        part("What was done", &reply.summary);
        part("How to tell it worked", &reply.how_to_tell);
        part("Not sure about", &reply.unsure);
    }
    if let Some(review) = &job.review {
        println!("Review: {}. {}", if review.passes() { "passed" } else { "not passed" }, review.evidence);
        part("Could not be checked", &review.could_not_check);
        review.notes.iter().for_each(|note| println!("  - {note}"));
    }
    if let Some(failure) = &job.failure {
        println!("Last failure, at the step \"{}\": {}", failure.stage, failure.what);
    }
    if let Some(finding) = &job.finding {
        println!("Investigated: {} Answer: {:?}", finding.cause, finding.answer);
    }
    part("Service", &job.waiting.as_ref().map_or(String::new(), explain));
    part("Waits for", job.waits_for.as_deref().unwrap_or_default());
    part("Commit", job.commit.as_deref().unwrap_or_default());
    part("Undone by", job.undo_commit.as_deref().unwrap_or_default());
    println!("Attempt {}, {} extra rounds, ${total:.2}", job.attempt, job.round);
    println!("\nWhat happened:");
    for event in &events {
        let details: Vec<String> = event
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| *key != "at" && *key != "event")
            .map(|(key, value)| format!("{key}: {}", value.as_str().map_or(value.to_string(), str::to_owned)))
            .collect();
        let name = event["event"].as_str().unwrap_or_default().replace('_', " ");
        println!("  {} {name} {}", event["at"].as_str().unwrap_or_default(), details.join(", "));
    }
    println!("\nAgent calls (the transcripts hold everything they did):");
    for call in &calls {
        let cost = call["cost_usd"].as_f64().map_or("unknown cost".into(), |cost| format!("${cost:.2}"));
        println!(
            "  {} {} {cost}",
            call["role"].as_str().unwrap_or_default(),
            call["transcript"].as_str().unwrap_or_default()
        );
    }
    Ok(())
}

pub fn report(home: &Home, first: Option<usize>, as_json: bool) -> Result<()> {
    let jobs = job::all(home)?;
    let mut helped: HashMap<&str, bool> = HashMap::new();
    for (_, job) in &jobs {
        let events = read_lines(&home.job(&job.id).join("events.jsonl"))?;
        let by_person = |event: &Value| event["event"] == "helped" || event["event"] == "retried_by_hand";
        helped.insert(&job.id, events.iter().any(by_person));
    }
    let asks: Vec<&(Ask, Job)> =
        jobs.iter().filter(|(ask, _)| ask.from == From::User).take(first.unwrap_or(usize::MAX)).collect();
    let mut rows = Vec::new();
    for (ask, job) in &asks {
        let alone = matches!(job.state, State::Landed | State::Dropped) && !helped[job.id.as_str()];
        rows.push(json!({"id": job.id, "words": ask.words, "state": job.state, "without_help": alone,
            "cost_usd": cost(home, &job.id)?, "minutes": job.minutes(), "rounds": job.round, "attempts": job.attempt}));
    }
    let mut repairs = Vec::new();
    for (ask, job) in jobs.iter().filter(|(ask, _)| ask.from == From::Repair) {
        // It held if it is still in, and what it was made for has not failed since.
        let origin = jobs.iter().find(|(_, other)| ask.origin.as_ref() == Some(&other.id)).map(|(_, other)| other);
        let failed_since = origin
            .and_then(|origin| origin.failure.as_ref())
            .is_some_and(|failure| job.ended.is_some_and(|ended| failure.at > ended));
        let held = job.commit.is_some().then_some(job.state == State::Landed && !failed_since);
        repairs.push(json!({"id": job.id, "words": ask.words, "state": job.state, "for": ask.origin, "held": held,
            "cost_usd": cost(home, &job.id)?}));
    }
    let alone = rows.iter().filter(|row| row["without_help"] == true).count();
    let sum = |rows: &[Value], name: &str| rows.iter().filter_map(|row| row[name].as_f64()).sum::<f64>();
    let held = repairs.iter().filter(|repair| repair["held"] == true).count();
    let landed = repairs.iter().filter(|repair| !repair["held"].is_null()).count();
    if as_json {
        let facts = json!({"asks": rows.len(), "without_help": alone, "cost_usd": sum(&rows, "cost_usd"),
            "repair_cost_usd": sum(&repairs, "cost_usd"), "minutes": sum(&rows, "minutes"), "repairs_landed": landed,
            "repairs_held": held, "jobs": rows, "repairs": repairs});
        println!("{facts:#}");
        return Ok(());
    }
    println!("{alone} of {} asks finished without help.", rows.len());
    println!("They cost ${:.2} and took {:.0} minutes.", sum(&rows, "cost_usd"), sum(&rows, "minutes"));
    println!("{landed} repairs landed, {held} of them held. All repairs cost ${:.2}.", sum(&repairs, "cost_usd"));
    for row in rows.iter().chain(&repairs) {
        let note = match (&row["without_help"], &row["held"]) {
            (Value::Bool(true), _) => "without help",
            (_, Value::Bool(true)) => "held",
            (_, Value::Bool(false)) => "did not hold",
            _ => "",
        };
        let text = |name: &str| row[name].as_str().unwrap_or_default();
        let state = text("state").replace('_', " ");
        println!(
            "  {}  {state:<9} {note:<12} ${:<6.2} {}",
            text("id"),
            row["cost_usd"].as_f64().unwrap_or(0.0),
            short(text("words"))
        );
    }
    Ok(())
}
