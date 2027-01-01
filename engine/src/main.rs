//! `small-engine`: everything the small core does. See DESIGN.md.

/// Prints a line of a command's output. Unlike `println!` it does not panic when that fails, because a panic means that
/// the engine is broken.
macro_rules! say {
    ($($words:tt)*) => {
        $crate::unless_closed(std::io::Write::write_fmt(&mut std::io::stdout(), format_args!("{}\n", format_args!($($words)*))))
    };
}

mod agent;
mod commands;
mod config;
mod engine;
mod git;
mod home;
mod host;
mod investigate;
mod job;
mod notebook;
mod outage;
mod prompts;
mod publish;
mod report;
mod scripted;
mod selftest;
#[cfg(test)]
mod testing;
mod undo;
mod versions;

use anyhow::{Context, Result};
use std::io::{self, ErrorKind};
use std::process::ExitCode;

/// The engine itself is broken, as opposed to a job that failed.
#[derive(Debug)]
pub struct Bug(pub String);

/// The run has to stop here, and the job goes on from the same step later.
#[derive(Debug)]
pub struct Stop(pub String);

impl std::fmt::Display for Bug {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "a bug in the engine: {}", self.0)
    }
}
impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Bug {}
impl std::error::Error for Stop {}

const COULD_NOT: u8 = 1;
const ENGINE_BROKE: u8 = 70;

/// The result of writing output. When the reader has gone, as `head` does, it has all it wanted, and nothing is wrong.
fn unless_closed(written: io::Result<()>) -> Result<()> {
    match written {
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        written => written.context("cannot write the output"),
    }
}

fn main() -> ExitCode {
    // The scripted agent is this same program under another name, so that a selftest needs nothing else.
    if let Some(program) = scripted::called_as_agent() {
        return scripted::main(&program);
    }
    versions::die_with_the_launcher();
    match std::panic::catch_unwind(commands::main) {
        Ok(Ok(code)) => ExitCode::from(code),
        Ok(Err(error)) => {
            eprintln!("small: {error:#}");
            ExitCode::from(if error.is::<Bug>() { ENGINE_BROKE } else { COULD_NOT })
        }
        // The panic has already printed what happened and where.
        Err(_) => ExitCode::from(ENGINE_BROKE),
    }
}
