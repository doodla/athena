//! The command line.

use crate::engine::{Engine, Ran};
use crate::home::Home;
use crate::job::{self, Ask, Exchange, From, Job, Stage, State, event};
use crate::{report, selftest};
use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

const FINE: u8 = 0;
const NEW_ENGINE: u8 = 75;

/// Turns a short request into a finished, checked change, and repairs itself when it fails.
#[derive(Parser)]
#[command(name = "small", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Put a request in the queue; prints the job id
    Ask {
        words: String,
        /// A file with the conversation around the request
        #[arg(long)]
        context: Option<PathBuf>,
        #[arg(long, value_enum, default_value = "user")]
        from: From,
    },
    /// Work through the queue until it is empty
    Run {
        /// Stop after one job
        #[arg(long)]
        once: bool,
    },
    /// Open jobs, the newest landed jobs, and today's spending
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Everything about one job
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Answer a question the worker asked
    Answer { id: String, words: String },
    /// Take one landed change back out
    Undo { id: String },
    /// Put a failed job back in the queue
    Retry { id: String },
    /// Record that a person had to step in
    Helped { id: String, why: String },
    /// The scoreboard
    Report {
        /// Only the first N asks of the user
        #[arg(long)]
        first: Option<usize>,
        #[arg(long)]
        json: bool,
    },
    /// Run one whole loop with a scripted agent in a temporary directory
    Selftest,
}

pub fn main() -> Result<u8> {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            error.print()?;
            return Ok(if error.use_stderr() {
                crate::COULD_NOT
            } else {
                FINE
            });
        }
    };
    if let Command::Selftest = cli.command {
        return selftest::run().map(|()| FINE);
    }
    let home = Home::find()?;
    match cli.command {
        Command::Ask {
            words,
            context,
            from,
        } => {
            if words.trim().is_empty() {
                bail!("the request is empty");
            }
            let context = match context {
                Some(path) => std::fs::read_to_string(&path)
                    .with_context(|| format!("cannot read the context {}", path.display()))?,
                None => String::new(),
            };
            println!(
                "{}",
                job::create(&home, Ask::new(&words, from, &context), |_| ())?
            );
        }
        Command::Run { once } => return run(home, once),
        Command::Status { json } => report::status(&home, json)?,
        Command::Show { id, json } => report::show(&home, &id, json)?,
        Command::Answer { id, words } => answer(&home, &id, words)?,
        Command::Undo { id } => return undo(home, &id),
        Command::Retry { id } => retry(&home, &id)?,
        Command::Helped { id, why } => {
            Job::load(&home, &id)?;
            event(&home, &id, "helped", json!({"why": why}))?;
        }
        Command::Report { first, json } => report::report(&home, first, json)?,
        Command::Selftest => unreachable!("handled above"),
    }
    Ok(FINE)
}

fn run(home: Home, once: bool) -> Result<u8> {
    let Some(_lock) = home.lock()? else {
        let holder = std::fs::read_to_string(home.0.join("lock")).unwrap_or_default();
        bail!("another run is in progress (process {holder}); it takes up new asks by itself");
    };
    Ok(match Engine::open(home)?.run(once)? {
        Ran::QueueEmpty | Ran::OneJob => FINE,
        Ran::NewEngine => NEW_ENGINE,
    })
}

fn answer(home: &Home, id: &str, words: String) -> Result<()> {
    let mut job = Job::load(home, id)?;
    let (State::NeedsYou, Some(question)) = (job.state, job.question.take()) else {
        bail!("{id} has not asked anything (it is {})", job.state.name());
    };
    event(
        home,
        id,
        "answered",
        json!({"question": question, "answer": words}),
    )?;
    job.message = Some(format!(
        "You asked: {question}\n\nThe user answers: {words}"
    ));
    job.exchanges.push(Exchange {
        question,
        answer: words,
    });
    job.turn += 1;
    job.note = String::new();
    job.state = State::Queued;
    job.save(home)
}

fn retry(home: &Home, id: &str) -> Result<()> {
    let mut job = Job::load(home, id)?;
    if !matches!(job.state, State::Failed | State::NeedsYou) {
        bail!("{id} has not failed (it is {})", job.state.name());
    }
    // A run may be looking into the failure at this moment, and it would write over the change.
    let lock = home.lock()?;
    if job.state == State::Failed && lock.is_none() {
        bail!(
            "{id} is being investigated by a run in progress, which will decide about another attempt"
        );
    }
    event(home, id, "retried_by_hand", json!({}))?;
    job.failures = 0;
    job.question = None;
    job.waits_for = None;
    job.note = String::new();
    job.state = State::Queued;
    job.stage = Stage::Clone;
    job.save(home)
}

fn undo(home: Home, id: &str) -> Result<u8> {
    let lock = home.lock()?;
    let engine = Engine::open(home)?;
    let mut job = engine.request_undo(id)?;
    if lock.is_none() {
        println!("A run is in progress; it undoes {id} as soon as its current job rests.");
        return Ok(FINE);
    }
    engine.advance(&mut job)?;
    if job.state != State::Undone {
        bail!("{id} is not undone yet. {}", job.note);
    }
    println!(
        "{id} is undone{}",
        job.undo_commit
            .as_ref()
            .map_or(String::new(), |commit| format!(" by commit {commit}"))
    );
    Ok(if engine.new_engine.load(Ordering::Relaxed) {
        NEW_ENGINE
    } else {
        FINE
    })
}
