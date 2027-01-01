//! The notebook: a branch of its own with lessons for agents (`NOTEBOOK.md`) and one public line per finished job
//! (`jobs.jsonl`).

use crate::agent::{self, Call, Role};
use crate::engine::Engine;
use crate::git::{Git, command, remote_commit};
use crate::home::{append_line, read_lines};
use crate::job::{self, Ask, Job, Stage};
use crate::publish::Outgoing;
use crate::{Bug, Stop, prompts};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::Path;

const WORDS: usize = 1200;

impl Engine {
    /// The lessons as they are now, or nothing when there are none yet.
    pub fn notebook_text(&self) -> Result<String> {
        let name = "refs/small-notebook";
        let text = match self
            .git
            .fetch(&self.owner.repo, &self.owner.notebook_branch, name)?
        {
            Some(commit) => self.git.file(&commit, "NOTEBOOK.md")?,
            None => None,
        };
        Ok(text.unwrap_or_default())
    }

    pub fn write_notebook(&self, job: &mut Job) -> Result<()> {
        if let Some(reply) = &job.reply {
            self.keep_lesson(job, &reply.lesson)?;
        }
        self.change_notebook("Record finished jobs", |dir| {
            let path = dir.join("jobs.jsonl");
            let known = read_lines(&path)?;
            // All that are missing, so that a line that could not be pushed once is made up for later.
            for (ask, job) in job::all(&self.home)?
                .iter()
                .filter(|(_, job)| job.state.is_over())
            {
                let line = self.public_line(ask, job)?;
                let same = |known: &Value| {
                    known["id"] == line["id"] && known["outcome"] == line["outcome"]
                };
                if job.broken_version.is_none() && !known.iter().any(same) {
                    append_line(&path, &line)?;
                }
            }
            Ok(())
        })?;
        job.stage = Stage::Upgrade;
        job.save(&self.home)
    }

    fn public_line(&self, ask: &Ask, job: &Job) -> Result<Value> {
        let understood = job.reply.as_ref().map_or("", |reply| &reply.understood);
        let cost: f64 = agent::records(&self.home, &job.id)?
            .iter()
            .filter_map(|(_, record)| record.cost_usd)
            .sum();
        Ok(json!({
            "id": job.id,
            "from": ask.from,
            "words": self.publisher.withhold(&ask.words)?,
            "understood": self.publisher.withhold(understood)?,
            "outcome": job.state,
            "commit": job.undo_commit.as_ref().or(job.commit.as_ref()),
            "cost_usd": (cost * 10_000.0).round() / 10_000.0,
            "minutes": job.minutes(),
            "rounds": job.round,
            "at": job.ended,
        }))
    }

    /// Works a lesson into the notebook. A lesson is worth little next to the job it came from, so when this fails it is
    /// written down and the job goes on.
    pub fn keep_lesson(&self, job: &Job, lesson: &str) -> Result<()> {
        if lesson.trim().is_empty() {
            return Ok(());
        }
        match self.rewrite_notebook(job, lesson) {
            Err(error) if error.is::<Stop>() || error.is::<Bug>() => Err(error),
            Err(error) => self.event(
                job,
                "lesson_not_kept",
                json!({"lesson": lesson, "what": format!("{error:#}")}),
            ),
            Ok(()) => self.event(job, "lesson_kept", json!({"lesson": lesson})),
        }
    }

    fn rewrite_notebook(&self, job: &Job, lesson: &str) -> Result<()> {
        let settings = self.settings(job)?;
        let current = self.notebook_text()?;
        let dir = self.home.job(&job.id).join("lesson");
        std::fs::create_dir_all(&dir)?;
        let mut prompt = prompts::notebook(&current, lesson, WORDS);
        for length in ["any", "shorter"] {
            let call = Call {
                job: &job.id,
                role: Role::Notebook,
                step: format!(
                    "{}-{}-{length}",
                    job.turn,
                    serde_json::to_value(job.stage)?
                        .as_str()
                        .unwrap_or_default()
                ),
                dir: &dir,
                prompt: prompt.clone(),
                resume: None,
                schema: prompts::notebook_reply(),
                readable: Vec::new(),
            };
            let (reply, _): (Value, String) = self.ask_agent(&settings, call, &mut || ())?;
            let text = reply["notebook"]
                .as_str()
                .context("the reply holds no notebook")?
                .trim()
                .to_owned();
            let count = text.split_whitespace().count();
            if count == 0 {
                bail!("the new notebook would be empty");
            }
            if count <= WORDS {
                let write = |dir: &Path| {
                    Ok(std::fs::write(
                        dir.join("NOTEBOOK.md"),
                        format!("{text}\n"),
                    )?)
                };
                return self.change_notebook("Keep a lesson", write);
            }
            prompt = format!(
                "{prompt}\n\nAn earlier answer had {count} words, which is too many. Keep only what matters most."
            );
        }
        bail!("the new notebook was over {WORDS} words twice")
    }

    /// Changes files of the notebook branch and pushes the result, starting over if somebody else was faster.
    fn change_notebook(&self, message: &str, change: impl Fn(&Path) -> Result<()>) -> Result<()> {
        let (url, branch, dir) = (
            &self.owner.repo,
            &self.owner.notebook_branch,
            self.home.notebook(),
        );
        let notebook = Git {
            dir: dir.join(".git"),
        };
        let remote = format!("refs/remotes/origin/{branch}");
        for _ in 0..3 {
            if !notebook.dir.join("HEAD").exists() {
                let output = command()
                    .args(["init", "-q", "-b", branch])
                    .arg(&dir)
                    .output()?;
                anyhow::ensure!(output.status.success(), "cannot make {}", dir.display());
            }
            let run = |args: &[&str]| -> Result<String> {
                let output = command().arg("-C").arg(&dir).args(args).output()?;
                let errors = String::from_utf8_lossy(&output.stderr);
                anyhow::ensure!(
                    output.status.success(),
                    "git {} in the notebook failed: {errors}",
                    args[0]
                );
                Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
            };
            let tip = notebook.fetch(url, branch, &remote)?;
            if let Some(tip) = &tip {
                run(&["reset", "-q", "--hard", tip])?;
            } else if notebook.commit("HEAD").is_ok() {
                // A first commit that never reached the remote; make it again.
                run(&["update-ref", "-d", "HEAD"])?;
            }
            change(&dir)?;
            run(&["add", "--all"])?;
            if run(&["status", "--porcelain"])?.is_empty() {
                return Ok(());
            }
            run(&["commit", "-q", "-m", self.with_trailers(message).as_str()])?;
            let commit = notebook.commit("HEAD")?;
            let push = Outgoing::Push {
                git: &notebook,
                commit: &commit,
                public: tip.as_deref(),
                branch,
                force: false,
            };
            match self.publisher.send(push) {
                Ok(_) => return Ok(()),
                Err(_) if remote_commit(url, branch)? != tip => continue,
                Err(error) => return Err(error.context("the notebook was not pushed")),
            }
        }
        bail!("the notebook branch moved each time it was to be pushed")
    }
}
