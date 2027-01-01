//! When GitHub or the model service cannot be reached, that says nothing about the work. This is the one place that
//! decides what such an outage is, and the one place that waits for its end.

use crate::engine::Engine;
use crate::job::{Job, Waiting};
use anyhow::{Error, Result, anyhow};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use std::fmt;
use std::time::Duration;

const FIRST_PAUSE: i64 = 5;
const LONGEST_PAUSE: i64 = 30 * 60;

/// The trouble is the service and not the work: the same step is to be tried again later.
#[derive(Debug)]
pub struct Outage(pub String);

impl fmt::Display for Outage {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Outage {}

/// What git and gh say when no answer came, or only part of one. Git names the address, because it has the same
/// words for a local file; gh names it in quotes.
const NO_ANSWER: [&str; 8] = [
    "unable to access 'http",
    "RPC failed",
    "ssh: connect to host",
    "ssh: Could not resolve",
    "error connecting to",
    " \"http",
    "read tcp ",
    "unexpected EOF",
];

/// By the HTTP status of an answer that was an error, or by there being no answer.
fn is_outage(status: Option<u64>) -> bool {
    matches!(status, None | Some(401 | 429 | 500..=599))
}

/// Whether a call to Claude Code that ended with this result was ended by the service.
pub fn ended_call(result: &Value) -> bool {
    result["is_error"] == true
        && result["terminal_reason"] == "api_error"
        && (result["api_error_status"].is_null() || is_outage(result["api_error_status"].as_u64()))
}

/// The error for a git or gh that failed to reach a remote, told from what it wrote to standard error.
pub fn remote_error(errors: &str, message: String) -> Error {
    let outage = match status(errors) {
        // GitHub also uses 403 for this.
        Some(403) => errors.contains("rate limit"),
        Some(status) => is_outage(Some(status)),
        // Git's words for 401.
        None if errors.contains("Authentication failed") => is_outage(Some(401)),
        None => NO_ANSWER.iter().any(|words| errors.contains(words)) && is_outage(None),
    };
    if outage { Outage(message).into() } else { anyhow!(message) }
}

/// The first HTTP status in the text that stands for an error. An answer that began with 200 may still be cut off.
fn status(errors: &str) -> Option<u64> {
    let after = ["HTTP ", "returned error: "].iter().flat_map(|words| errors.split(words).skip(1));
    after.filter_map(|rest| rest.get(..3)?.parse().ok()).find(|status| *status >= 400)
}

/// How long to wait after the last pause.
fn next_pause(last: Option<i64>) -> i64 {
    last.map_or(FIRST_PAUSE, |last| (last * 2).min(LONGEST_PAUSE))
}

impl Engine {
    /// Waits, if the error is an outage, and returns when the job's step is to be tried again. Any other error is
    /// handed back. `last` is the wait before this one, if the step has waited already.
    pub fn wait_out(&self, job: &mut Job, last: &mut Option<Waiting>, error: Error) -> Result<()> {
        if !error.is::<Outage>() {
            if last.take().is_some() {
                let mut kept = Job::load(&self.home, &job.id)?;
                kept.waiting = None;
                kept.save(&self.home)?;
            }
            return Err(error);
        }
        let now = Timestamp::now();
        // A try that went on for longer than any pause did reach the service, so this is another outage.
        let same = last.take().filter(|last| now.as_second() - last.again.as_second() <= LONGEST_PAUSE);
        let pause = next_pause(same.as_ref().map(|last| last.pause_s));
        let waiting = Waiting {
            since: same.map_or(now, |last| last.since),
            pause_s: pause,
            again: now + SignedDuration::from_secs(pause),
            what: format!("{error:#}"),
        };
        let details = json!({"step": job.stage, "pause_s": pause, "since": waiting.since, "what": waiting.what});
        self.event(job, "waiting_for_service", details)?;
        let mut kept = Job::load(&self.home, &job.id)?;
        kept.waiting = Some(waiting);
        kept.save(&self.home)?;
        std::thread::sleep(Duration::from_secs(pause.unsigned_abs()));
        // The step begins again from what is on disk, as it would after a crash.
        *last = kept.waiting.take();
        *job = kept;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_ended_by_an_outage_only_when_the_service_is_to_blame() {
        let ended = |status: Value| {
            ended_call(&json!({"is_error": true, "terminal_reason": "api_error", "api_error_status": status}))
        };
        for status in [json!(null), json!(401), json!(429), json!(500), json!(503), json!(529)] {
            assert!(ended(status.clone()), "{status}");
        }
        for status in [json!(400), json!(403), json!(404)] {
            assert!(!ended(status.clone()), "{status}");
        }
        assert!(!ended_call(&json!({"is_error": true, "terminal_reason": "max_turns"})));
        assert!(!ended_call(&json!({"is_error": false, "terminal_reason": "completed"})));
        assert!(!ended_call(&Value::Null));
    }

    /// Texts as git 2.43 and gh 2.89 really write them.
    #[test]
    fn what_git_and_gh_write_tells_an_outage_from_a_refusal() {
        let outage = |errors: &str| remote_error(errors, "m".into()).is::<Outage>();
        for errors in [
            "fatal: unable to access 'https://github.com/o/r.git/': Could not resolve host: github.com",
            "fatal: unable to access 'https://github.com/o/r.git/': CONNECT tunnel failed, response 403",
            "fatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 502",
            "fatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 429",
            "fatal: Authentication failed for 'https://github.com/o/r.git/'",
            "error: RPC failed; HTTP 200 curl 18 transfer closed with outstanding read data remaining",
            "error: RPC failed; curl 56 Recv failure: Connection reset by peer\nfatal: early EOF",
            "error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com",
            "Get \"https://api.github.com/repos/o/r\": proxyconnect tcp: dial tcp 127.0.0.1:9: connect: connection refused",
            "unexpected EOF",
            "gh: HTTP 502",
            "gh: Bad credentials (HTTP 401)",
            "gh: API rate limit exceeded for user ID 1. (HTTP 403)",
        ] {
            assert!(outage(errors), "{errors}");
        }
        for errors in [
            "fatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 403",
            "fatal: repository 'https://github.com/o/r.git/' not found",
            "fatal: '/srv/r.git' does not appear to be a git repository",
            "warning: unable to access '/root/.gitconfig': Permission denied",
            "error: RPC failed; HTTP 413 curl 22 The requested URL returned error: 413",
            " ! [rejected]        x -> target (fetch first)",
            "gh: Not Found (HTTP 404)",
            "gh: Validation Failed (HTTP 422)\nA pull request already exists for o:small/x.",
            "gh: Resource not accessible by integration (HTTP 403)",
        ] {
            assert!(!outage(errors), "{errors}");
        }
    }

    #[test]
    fn pauses_grow_up_to_half_an_hour() {
        let pauses: Vec<i64> =
            std::iter::successors(Some(next_pause(None)), |last| Some(next_pause(Some(*last)))).take(11).collect();
        assert_eq!(pauses, [5, 10, 20, 40, 80, 160, 320, 640, 1280, 1800, 1800]);
    }
}
