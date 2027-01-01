//! Asks and jobs: what was asked, how far the work on it is, and what happened along the way.

use crate::home::{Home, append_line, read_json, write_json};
use anyhow::{Result, bail};
use clap::ValueEnum;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Read;

/// So many steps the system goes on by itself from one request. Work it makes beyond that waits for a person.
const STEPS: usize = 3;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum From {
    User,
    Repair,
    FollowUp,
    /// A version of the engine broke. Nobody asked for anything; the job is there to be looked into.
    #[value(skip)]
    Engine,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Ask {
    #[serde(default)]
    pub id: String,
    pub words: String,
    pub from: From,
    #[serde(default)]
    pub context: String,
    pub at: Timestamp,
    /// The failure (an id in `failures.jsonl`) this repair is for, the case that failed, and what should change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repairs: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failing_case: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<String>,
    /// The job this ask came out of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// The landed job this ask takes back out, when a plain revert was not possible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undoes: Option<String>,
}

impl Ask {
    pub fn new(words: &str, from: From, context: &str) -> Ask {
        Ask {
            id: String::new(),
            words: words.into(),
            from,
            context: context.into(),
            at: Timestamp::now(),
            repairs: None,
            failing_case: None,
            expect: None,
            origin: None,
            undoes: None,
        }
    }

    /// Work the system made for itself. Looking into a broken engine, and taking out what was asked to be undone,
    /// only finish what is there.
    fn is_own_work(&self) -> bool {
        matches!(self.from, From::Repair | From::FollowUp) && self.undoes.is_none()
    }

    /// How many pieces of work the system has made for itself, one out of the other, from a request up to this ask.
    fn steps(&self, home: &Home) -> Result<usize> {
        let mut steps = usize::from(self.is_own_work());
        let mut ask = self.clone();
        while let Some(origin) = ask.origin.filter(|_| ask.from != From::User) {
            ask = read_json(&home.job(&origin).join("ask.json"))?;
            steps += usize::from(ask.is_own_work());
        }
        Ok(steps)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Queued,
    Working,
    Checking,
    Landing,
    Landed,
    Undone,
    Failed,
    NeedsYou,
    Dropped,
}

impl State {
    pub fn name(self) -> String {
        serde_json::to_value(self).expect("a plain enum").as_str().expect("a string").replace('_', " ")
    }
    pub fn is_over(self) -> bool {
        matches!(self, State::Landed | State::Undone | State::Dropped)
    }
}

/// The step to do next. It is on disk before the step begins, and every step can be begun again.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Clone,
    Work,
    Check,
    Land,
    Investigate,
    /// Carry out what the investigator answered.
    Act,
    Undo,
    /// Write the outcome, and any lesson, into the notebook.
    Notebook,
    /// Install the engine again if the change touched it.
    Upgrade,
    Done,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkStatus {
    #[default]
    Done,
    Question,
    Stuck,
}

/// What the worker replies.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct WorkReply {
    pub status: WorkStatus,
    #[serde(default)]
    pub understood: String,
    #[serde(default)]
    pub how_to_tell: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub unsure: String,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub next: Vec<String>,
    #[serde(default)]
    pub lesson: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Fail,
}

/// What the reviewer replies. Every part that decides is required: a reply without it is no review.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Review {
    pub verdict: Verdict,
    pub is_what_they_meant: bool,
    #[serde(default)]
    pub evidence: String,
    pub problems: Vec<Problem>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub could_not_check: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Problem {
    pub what: String,
    #[serde(default)]
    pub evidence: String,
}

impl Review {
    pub fn passes(&self) -> bool {
        self.verdict == Verdict::Pass && self.is_what_they_meant && self.problems.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Wait,
    Retry,
    Remove,
    Fix,
    Undo,
}

/// What the investigator replies.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Finding {
    pub what: String,
    pub cause: String,
    #[serde(default)]
    pub reproduced: String,
    #[serde(default)]
    pub how: String,
    pub answer: Answer,
    #[serde(default)]
    pub request: String,
    #[serde(default)]
    pub case: String,
    #[serde(default)]
    pub expect: String,
    #[serde(default)]
    pub undo: String,
    #[serde(default)]
    pub guidance: String,
    #[serde(default)]
    pub lesson: String,
}

/// One commit, on top of the target branch, holding the whole change as it would land.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Version {
    pub commit: String,
    pub base: String,
    /// The commit that lands: its first line, and the rest.
    pub title: String,
    /// Read only by earlier versions of the engine, which may have to take over and cannot read a job without it.
    pub message: String,
    pub pull_text: String,
    /// False when the result is exactly what is on the target branch already.
    pub changes_something: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Tests {
    pub passed: bool,
    pub output: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Failure {
    pub stage: String,
    pub what: String,
    pub at: Timestamp,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
}

/// The job's step could not reach a service, and is tried again after a pause.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Waiting {
    pub since: Timestamp,
    pub pause_s: i64,
    pub again: Timestamp,
    pub what: String,
}

/// `job.json`. Fields that are not set yet are left out of the file.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Job {
    pub id: String,
    pub state: State,
    pub round: u32,
    pub stage: Stage,
    /// How often the ask was tried, how often that failed, and how often the worker was called on.
    #[serde(default)]
    pub attempt: u32,
    #[serde(default)]
    pub failures: u32,
    #[serde(default)]
    pub turn: u32,
    /// The commit the attempt started from; `small.toml` is read there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// What to tell the worker in its open session, and that session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exchanges: Vec<Exchange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub guidance: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<WorkReply>,
    /// The worker's tree as last seen, on top of its own commits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<Tests>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier_findings: Vec<String>,
    /// The one round to take a secret out has been used.
    #[serde(default)]
    pub asked_to_remove_secret: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finding: Option<Finding>,
    /// Goes before everything else in the queue.
    #[serde(default)]
    pub ahead: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<Waiting>,
    /// Set on the job that stands for a broken version of the engine, which has nothing to work on by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broken_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo_commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undone: Option<Timestamp>,
    /// A plain revert was not enough, and a worker has been asked to take the change out.
    #[serde(default)]
    pub undo_queued: bool,
    /// Why the job is where it is, in plain words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Job {
    pub fn new(id: &str) -> Job {
        let empty = json!({"id": id, "state": "queued", "round": 0, "stage": "clone"});
        serde_json::from_value(empty).expect("the other fields have defaults")
    }

    pub fn load(home: &Home, id: &str) -> Result<Job> {
        let path = home.job(id).join("job.json");
        if id.is_empty() || id.contains('/') || !path.is_file() {
            bail!("there is no job {id:?}; `small status` lists them");
        }
        read_json(&path)
    }

    pub fn save(&self, home: &Home) -> Result<()> {
        write_json(&home.job(&self.id).join("job.json"), self)
    }

    pub fn ask(&self, home: &Home) -> Result<Ask> {
        read_json(&home.job(&self.id).join("ask.json"))
    }

    pub fn is_repair(&self, home: &Home) -> Result<bool> {
        Ok(self.ask(home)?.from == From::Repair)
    }

    pub fn minutes(&self) -> Option<f64> {
        let seconds = self.ended?.as_second() - self.started?.as_second();
        Some((seconds as f64 / 6.0).round() / 10.0)
    }

    /// Nothing more happens to it in this run unless it is picked from the queue again.
    pub fn rests(&self) -> bool {
        matches!(self.state, State::Queued | State::NeedsYou) || self.stage == Stage::Done
    }
}

/// Puts an ask in the queue, or before the user when it is too many steps from a request: work the system makes for
/// itself has to end. The job appears as a whole or not at all.
pub fn create(home: &Home, mut ask: Ask, prepare: impl FnOnce(&mut Job)) -> Result<String> {
    let id = new_id(ask.at)?;
    ask.id = id.clone();
    let mut job = Job::new(&id);
    prepare(&mut job);
    let too_far = ask.is_own_work() && ask.steps(home)? > STEPS;
    if too_far {
        job.state = State::NeedsYou;
        job.note = format!(
            "Not started by itself: {STEPS} steps in a row came before it.\n`small retry {id}` starts it; to leave it, do nothing."
        );
    }
    let hidden = home.jobs().join(format!(".{id}"));
    write_json(&hidden.join("ask.json"), &ask)?;
    write_json(&hidden.join("job.json"), &job)?;
    std::fs::rename(&hidden, home.job(&id))?;
    event(home, &id, "asked", json!({"from": ask.from, "words": ask.words}))?;
    if too_far {
        event(home, &id, "needs_you", json!({"why": job.note}))?;
    }
    Ok(id)
}

fn new_id(at: Timestamp) -> Result<String> {
    let mut random = [0u8; 4];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let letters: String =
        random.iter().map(|byte| b"abcdefghijklmnopqrstuvwxyz234567"[usize::from(byte % 32)] as char).collect();
    Ok(format!("{}-{letters}", at.strftime("%Y%m%d-%H%M%S")))
}

/// All jobs with their asks, oldest first.
pub fn all(home: &Home) -> Result<Vec<(Ask, Job)>> {
    let mut jobs = Vec::new();
    if !home.jobs().exists() {
        return Ok(jobs);
    }
    for entry in std::fs::read_dir(home.jobs())? {
        let id = entry?.file_name().to_string_lossy().into_owned();
        if !id.starts_with('.') {
            let job = Job::load(home, &id)?;
            jobs.push((job.ask(home)?, job));
        }
    }
    jobs.sort_by(|(a, x), (b, y)| (a.at, &x.id).cmp(&(b.at, &y.id)));
    Ok(jobs)
}

/// Records what happened, and tells whoever is watching the run.
pub fn event(home: &Home, id: &str, name: &str, details: Value) -> Result<()> {
    let mut line = json!({"at": Timestamp::now(), "event": name});
    for (key, value) in details.as_object().into_iter().flatten() {
        line[key] = value.clone();
    }
    append_line(&home.job(id).join("events.jsonl"), &line)?;
    let words: Vec<String> = details
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, value)| format!("{key}: {}", value.as_str().map_or(value.to_string(), str::to_owned)))
        .collect();
    let text: String = words.join(", ").replace('\n', " ").chars().take(300).collect();
    eprintln!("{id} {} {text}", name.replace('_', " "));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_created_job_reads_back_and_the_order_is_by_time() {
        let home = Home(crate::testing::temp("jobs"));
        let first = create(&home, Ask::new("one", From::User, "chat"), |_| ()).unwrap();
        let second = create(&home, Ask::new("two", From::FollowUp, ""), |job| job.ahead = true).unwrap();
        let ids: Vec<String> = all(&home).unwrap().into_iter().map(|(_, job)| job.id).collect();
        assert_eq!(ids, [first.clone(), second]);
        let file: Value = read_json(&home.job(&first).join("job.json")).unwrap();
        assert_eq!((file["state"].as_str(), file["stage"].as_str()), (Some("queued"), Some("clone")));
        let ask: Value = read_json(&home.job(&first).join("ask.json")).unwrap();
        assert_eq!((ask["id"].as_str(), ask["from"].as_str()), (Some(first.as_str()), Some("user")));
        assert!(Job::load(&home, "../jobs").is_err());
    }

    #[test]
    fn work_the_system_makes_for_itself_waits_after_three_steps() {
        let home = Home(crate::testing::temp("steps"));
        let after = |origin: &str, from, undoes: bool| {
            let mut ask = Ask::new("x", from, "");
            ask.origin = Some(origin.to_owned());
            ask.undoes = undoes.then(|| origin.to_owned());
            let id = create(&home, ask, |_| ()).unwrap();
            let state = Job::load(&home, &id).unwrap().state;
            (id, state)
        };
        let mut last = create(&home, Ask::new("x", From::User, ""), |_| ()).unwrap();
        for from in [From::Repair, From::Engine, From::FollowUp, From::Engine, From::Repair] {
            let (id, state) = after(&last, from, false);
            assert_eq!(state, State::Queued, "{from:?}");
            last = id;
        }
        let (fourth, state) = after(&last, From::Repair, false);
        assert_eq!(state, State::NeedsYou);
        assert_eq!(after(&fourth, From::FollowUp, true).1, State::Queued, "what is to be taken out is taken out");
        let (new_request, _) = after(&fourth, From::User, true);
        assert_eq!(after(&new_request, From::FollowUp, false).1, State::Queued, "counted from the newest request");
    }

    #[test]
    fn a_pass_with_any_doubt_is_a_fail() {
        let review = |text: &str| serde_json::from_str::<Review>(text).unwrap().passes();
        assert!(review(r#"{"verdict":"pass","is_what_they_meant":true,"problems":[]}"#));
        assert!(!review(r#"{"verdict":"pass","is_what_they_meant":false,"problems":[]}"#));
        assert!(!review(r#"{"verdict":"pass","is_what_they_meant":true,"problems":[{"what":"x"}]}"#));
        assert!(!review(r#"{"verdict":"fail","is_what_they_meant":true,"problems":[]}"#));
    }
}
