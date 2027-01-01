//! Taking a landed change back out: a plain revert made by the engine, or a job for the worker when that is not enough.

use crate::engine::Engine;
use crate::git::Merge;
use crate::job::{self, Ask, From, Job, Stage, State};
use crate::{Bug, prompts};
use anyhow::{Result, bail};
use serde_json::json;

impl Engine {
    /// Marks a landed job to be undone. The next thing any run does is undo it.
    pub fn request_undo(&self, id: &str) -> Result<Job> {
        let mut job = Job::load(&self.home, id)?;
        match (job.state, &job.commit) {
            (State::Undone, _) => bail!("{id} has been undone already"),
            (State::Landed, None) => bail!("{id} changed nothing, so there is nothing to undo"),
            // Asked before, and not done yet.
            (State::Landed, Some(_)) if job.stage == Stage::Undo => return Ok(job),
            // A run that is finishing the job would write over the mark.
            (State::Landed, Some(_)) if !job.rests() => bail!("{id} has only just landed; try again in a moment"),
            (State::Landed, Some(_)) => (),
            (state, _) => bail!("{id} has not landed (it is {}), so there is nothing to undo", state.name()),
        }
        job.stage = Stage::Undo;
        (job.version, job.tests) = (None, None);
        job.note = String::new();
        job.undo_queued = false;
        job.save(&self.home)?;
        self.event(&job, "undo_asked", json!({}))?;
        Ok(job)
    }

    pub fn undo(&self, job: &mut Job) -> Result<()> {
        let landed = job.commit.clone().ok_or_else(|| Bug("a job without a commit is to be undone".into()))?;
        let branch = format!("small/{}-undo", job.id);
        let before = format!("{landed}^");
        if job.version.is_none() {
            let tip = self.place().fetch_target()?;
            let tree = match self.git.merge(&tip, &before, Some(&landed))? {
                Merge::Clean(tree) => tree,
                Merge::Conflict(files) => {
                    let why = format!("Later changes touch the same lines in {}.", files.join(", "));
                    return self.undo_by_worker(job, &landed, &why);
                }
            };
            if tree == self.git.tree(&tip)? {
                job.note = "Its change was no longer there.".into();
                return self.undone(job, None);
            }
            let title = self.git.run(&["show", "-s", "--format=%s", &landed])?;
            let text = format!("This takes back out what job {} landed in {landed}.", job.id);
            let title: String = format!("Undo: {title}").chars().take(72).collect();
            job.version = Some(self.version(&tree, &tip, &title, &text, &text, true)?);
            job.save(&self.home)?;
        }
        let version = job.version.clone().ok_or_else(|| Bug("an undo was made but not kept".into()))?;
        // When nothing landed since, the result is what was tested before the change came in.
        if self.git.tree(&version.commit)? != self.git.tree(&before)? && job.tests.is_none() {
            let tests = self.test_version(job, &version, &branch)?;
            self.event(job, "tested", json!({"passed": tests.passed, "commit": version.commit}))?;
            if !tests.passed {
                let why = format!("The tests fail when it is simply taken out:\n\n{}", tests.output);
                return self.undo_by_worker(job, &landed, &why);
            }
            job.tests = Some(tests);
            job.save(&self.home)?;
        }
        match self.land_version(job, &version, &branch)? {
            Some(commit) => self.undone(job, Some(commit)),
            None => {
                (job.version, job.tests) = (None, None);
                job.save(&self.home)
            }
        }
    }

    fn undone(&self, job: &mut Job, commit: Option<String>) -> Result<()> {
        self.event(job, "undone", json!({"commit": commit}))?;
        job.undo_commit = commit;
        self.finish(job, State::Undone)
    }

    /// Another job took this one's change out.
    pub fn mark_undone(&self, id: &str, commit: Option<String>) -> Result<()> {
        let mut job = Job::load(&self.home, id)?;
        if job.state == State::Landed {
            self.undone(&mut job, commit)?;
        }
        Ok(())
    }

    fn undo_by_worker(&self, job: &mut Job, landed: &str, why: &str) -> Result<()> {
        let waiting = job::all(&self.home)?
            .into_iter()
            .find(|(ask, other)| ask.undoes.as_ref() == Some(&job.id) && !other.state.is_over())
            .map(|(_, other)| other.id);
        let id = match waiting {
            Some(id) => id,
            None => {
                let original = job.ask(&self.home)?;
                let words = format!(
                    "Take the change of job {} back out (commit {landed}), and keep what landed after it working.",
                    job.id
                );
                // Only the user can have anything but a repair undone.
                let from = if original.from == From::Repair { From::FollowUp } else { From::User };
                let context = format!(
                    "The change was made for this request, which {} wrote:\n\n{}\n\nA plain revert was not enough:\n\n{}",
                    if original.from == From::User && original.undoes.is_none() { "the user" } else { "an agent" },
                    prompts::quote(&original.words),
                    prompts::quote(why)
                );
                let mut ask = Ask::new(&words, from, &context);
                ask.origin = Some(job.id.clone());
                ask.undoes = Some(job.id.clone());
                job::create(&self.home, ask, |new| new.ahead = true)?
            }
        };
        self.event(job, "undo_needs_a_worker", json!({"job": id, "why": why}))?;
        job.note = format!("It could not simply be taken out. Job {id} is queued to do it.");
        job.stage = Stage::Done;
        job.undo_queued = true;
        job.save(&self.home)
    }

    pub fn cannot_undo(&self, job: &mut Job, what: &str) -> Result<()> {
        self.event(job, "undo_failed", json!({"what": what}))?;
        job.note = format!("It could not be undone: {what}");
        job.stage = Stage::Done;
        job.save(&self.home)
    }
}
