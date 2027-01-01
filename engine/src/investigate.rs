//! After a failure: the investigator looks into it, and the engine carries out its answer.

use crate::agent::{Call, Role};
use crate::engine::{ATTEMPTS, Engine};
use crate::home::{append_line, read_lines};
use crate::job::{self, Answer, Ask, Finding, From, Job, Stage, State};
use crate::{Bug, prompts};
use anyhow::{Result, bail};
use serde_json::json;

impl Engine {
    pub fn investigate(&self, job: &mut Job) -> Result<()> {
        let settings = self.settings(job)?;
        let job_dir = self.home.job(&job.id);
        // What the worker had done when it failed, including what it did not commit.
        if job.version.is_none()
            && job_dir.join("repo").is_dir()
            && let Ok(snapshot) = self.git.snapshot(&job_dir.join("repo"), &job.id)
        {
            job.snapshot = Some(snapshot);
            job.save(&self.home)?;
        }
        let left = [&job.snapshot, &job.start]
            .into_iter()
            .flatten()
            .next()
            .cloned();
        let commit = match left {
            Some(commit) => commit,
            None => self.place().fetch_target()?,
        };
        let dir = job_dir.join("investigation");
        self.git
            .clone_for_agent(&dir, "investigation", &commit, &[])?;

        let ask = job.ask(&self.home)?;
        let notebook = self.notebook_text()?;
        let evidence = prompts::Evidence {
            job_dir: job_dir.display().to_string(),
            failures: &read_lines(&self.home.failures())?,
            repairs: &self.landed_repairs()?,
            notebook: &notebook,
        };
        let call = Call {
            job: &job.id,
            role: Role::Investigator,
            step: job.turn.to_string(),
            dir: &dir,
            prompt: prompts::investigator(&ask, job, &evidence),
            resume: None,
            schema: prompts::investigator_reply(),
            readable: vec![self.home.sources(), job_dir.clone()],
        };
        let (finding, _): (Finding, String) = self.ask_agent(&settings, call, &mut || ())?;
        self.event(
            job,
            "investigated",
            json!({"what": finding.what, "cause": finding.cause, "answer": finding.answer}),
        )?;
        job.finding = Some(finding);
        job.stage = Stage::Act;
        job.save(&self.home)
    }

    fn landed_repairs(&self) -> Result<Vec<String>> {
        let landed = job::all(&self.home)?
            .into_iter()
            .filter(|(ask, job)| ask.from == From::Repair && job.commit.is_some());
        Ok(landed
            .map(|(ask, job)| {
                let expect = ask.expect.unwrap_or_default();
                format!(
                    "{} ({}, for failure {}): {} Expected: {expect}",
                    job.id,
                    job.state.name(),
                    ask.repairs.unwrap_or_default(),
                    ask.words
                )
            })
            .collect())
    }

    /// No finding is not a reason to stop: it is noted, and the ask gets its next attempt as after "wait".
    pub fn investigated_without_result(&self, job: &mut Job, what: &str) -> Result<()> {
        self.event(job, "investigation_failed", json!({"what": what}))?;
        let failed = job
            .failure
            .as_ref()
            .map_or_else(String::new, |failure| failure.what.clone());
        job.finding = Some(Finding {
            what: failed,
            cause: format!("unknown; the investigation itself failed: {what}"),
            reproduced: "not tried".into(),
            how: String::new(),
            answer: Answer::Wait,
            request: String::new(),
            case: String::new(),
            expect: String::new(),
            undo: String::new(),
            guidance: String::new(),
            lesson: String::new(),
        });
        job.stage = Stage::Act;
        job.save(&self.home)
    }

    /// Can be begun again after a crash: what was created is found by the failure it belongs to.
    pub fn act(&self, job: &mut Job) -> Result<()> {
        let failure = job
            .failure
            .clone()
            .ok_or_else(|| Bug("there is an answer but no failure".into()))?;
        let id = format!("{}-{}", job.id, job.failures);
        let is_repair = job.is_repair(&self.home)?;
        let mut line = json!({"id": id, "job": job.id, "at": failure.at, "stage": failure.stage, "what": failure.what,
            "cause": "not investigated: this repair failed before", "answer": "needs_you", "expect": "", "case": ""});
        job.waits_for = None;
        job.guidance = String::new();
        if let Some(finding) = &job.finding {
            line["what"] = json!(finding.what);
            line["cause"] = json!(finding.cause);
            line["answer"] = json!(finding.answer);
            line["expect"] = json!(finding.expect);
            line["case"] = json!(finding.case);
            job.guidance = [&finding.cause, &finding.guidance]
                .map(|text| text.trim())
                .join("\n\n")
                .trim()
                .to_owned();
            match finding.answer {
                Answer::Wait | Answer::Retry => (),
                // A repair of a repair of a repair would never end, so a repair takes this as advice for itself.
                Answer::Remove | Answer::Fix if is_repair && job.broken_version.is_none() => {
                    job.guidance += &format!("\n\n{}", finding.request);
                }
                Answer::Remove | Answer::Fix => {
                    let repair = self.repair(job, &id, finding)?;
                    line["repair_job"] = json!(repair);
                    job.waits_for = Some(repair);
                }
                Answer::Undo => match self.undo_repair(&finding.undo) {
                    Ok(()) => line["repair_job"] = json!(finding.undo),
                    Err(error) => self.event(
                        job,
                        "problem",
                        json!({"what": format!("nothing was undone: {error:#}")}),
                    )?,
                },
            }
        }
        if !read_lines(&self.home.failures())?
            .iter()
            .any(|known| known["id"] == id.as_str())
        {
            append_line(&self.home.failures(), &line)?;
        }
        if let Some(finding) = &job.finding {
            self.keep_lesson(job, &finding.lesson)?;
        }
        if job.broken_version.is_some() {
            job.note = "The failure is recorded, and its investigation is over.".into();
            job.state = State::Dropped;
            job.stage = Stage::Done;
            job.ended = Some(jiff::Timestamp::now());
            return job.save(&self.home);
        }
        let limit = if is_repair { 2 } else { ATTEMPTS };
        if job.failures >= limit {
            job.note = self.account(job)?;
            job.state = State::NeedsYou;
            self.event(
                job,
                "needs_you",
                json!({"why": format!("{} attempts failed", job.failures)}),
            )?;
        } else {
            job.state = State::Queued;
            self.event(job, "queued_again", json!({"after": job.waits_for}))?;
        }
        job.stage = Stage::Clone;
        job.save(&self.home)
    }

    fn repair(&self, job: &Job, failure: &str, finding: &Finding) -> Result<String> {
        let made = job::all(&self.home)?
            .into_iter()
            .find(|(ask, _)| ask.repairs.as_deref() == Some(failure));
        if let Some((_, repair)) = made {
            return Ok(repair.id);
        }
        let context = format!(
            "What failed: {}\nWhy: {}\nMade to happen again: {}. {}",
            finding.what, finding.cause, finding.reproduced, finding.how
        );
        let mut ask = Ask::new(&finding.request, From::Repair, &context);
        ask.repairs = Some(failure.to_owned());
        ask.failing_case = Some(finding.case.clone());
        ask.expect = Some(finding.expect.clone());
        ask.origin = Some(job.id.clone());
        job::create(&self.home, ask, |repair| repair.ahead = true)
    }

    fn undo_repair(&self, id: &str) -> Result<()> {
        let job = Job::load(&self.home, id)?;
        if !job.is_repair(&self.home)? {
            bail!("{id} is not a repair; only the user can have other changes undone");
        }
        // Begun again after a crash: it is undone, or about to be.
        if job.state != State::Undone && job.stage != Stage::Undo {
            self.request_undo(id)?;
        }
        Ok(())
    }

    /// What was tried, for the person who now has to decide.
    fn account(&self, job: &Job) -> Result<String> {
        let mut text = format!(
            "{} attempts failed. `small retry {}` tries again.\n",
            job.failures, job.id
        );
        for line in read_lines(&self.home.failures())?
            .iter()
            .filter(|line| line["job"] == job.id.as_str())
        {
            let field = |name: &str| line[name].as_str().unwrap_or_default();
            text += &format!(
                "- At the step \"{}\": {} Cause: {} Answer: {}.\n",
                field("stage"),
                field("what"),
                field("cause"),
                field("answer")
            );
        }
        Ok(text)
    }

    /// Hands a broken version of the engine to the investigator, as a job with nothing to do but be looked into.
    /// `name` tells one breakdown from another, so that each is reported once.
    pub fn report_engine_failure(&self, name: &str, version: &str, what: &str) -> Result<()> {
        let known = job::all(&self.home)?
            .iter()
            .any(|(ask, _)| ask.repairs.as_deref() == Some(name));
        if known {
            return Ok(());
        }
        let words = format!("Version {version} of the engine does not work. Find out why.");
        let mut ask = Ask::new(&words, From::Repair, "");
        ask.repairs = Some(name.to_owned());
        let failure = job::Failure {
            stage: "engine".into(),
            what: what.to_owned(),
            at: ask.at,
        };
        let start = self.git.commit(version).ok();
        job::create(&self.home, ask, |job| {
            job.broken_version = Some(version.to_owned());
            job.state = State::Failed;
            job.stage = Stage::Investigate;
            job.failures = 1;
            job.failure = Some(failure);
            job.start = start;
        })
        .map(drop)
    }
}
