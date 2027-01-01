//! Where tests run and how a change gets onto the target branch: on GitHub, or next to a local bare repository.

use crate::agent::{dies_with_the_engine, only_harmless_environment};
use crate::git::{Git, remote_commit};
use crate::home::tail;
use crate::job::{Tests, Version};
use crate::outage::Outage;
use crate::publish::{Outgoing, Publisher, github_read};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// How much of the output of failed tests the worker gets to see.
const OUTPUT: usize = 20_000;

pub enum Landing {
    Landed(String),
    /// The target branch is no longer where the version starts from.
    Moved,
}

pub struct Place<'a> {
    pub git: &'a Git,
    pub publisher: &'a Publisher,
    pub url: &'a str,
    pub target: &'a str,
}

pub trait Host: Sync {
    /// Runs the full tests on a version. `dir` is free for a clone, and `branch` for a push.
    fn test(&self, place: &Place, version: &Version, branch: &str, dir: &Path) -> Result<Tests>;
    /// Puts a tested version on the target branch. Asked again after a crash, it finds what it did before.
    fn land(&self, place: &Place, version: &Version, branch: &str) -> Result<Landing>;
    fn delete_branch(&self, place: &Place, branch: &str) -> Result<()>;
}

impl Place<'_> {
    /// Brings the mirror up to date with the target branch and returns where that is.
    pub fn fetch_target(&self) -> Result<String> {
        self.git
            .fetch(self.url, self.target, &format!("refs/heads/{}", self.target))?
            .with_context(|| format!("{} has no branch {}", self.url, self.target))
    }

    /// Pushes the very commit that was tested to the target branch. Without force, so it is refused when the branch
    /// has moved. `announce` comes just before the push.
    fn land(&self, version: &Version, announce: impl FnOnce() -> Result<()>) -> Result<Landing> {
        let landed = || Ok(Landing::Landed(version.commit.clone()));
        let tip = self.fetch_target()?;
        if self.git.contains(&tip, &version.commit)? {
            return landed();
        }
        if tip != version.base {
            return Ok(Landing::Moved);
        }
        announce()?;
        let push = Outgoing::Push {
            git: self.git,
            commit: &version.commit,
            public: Some(&tip),
            branch: self.target,
            force: false,
        };
        let Err(error) = self.publisher.send(push) else {
            return landed();
        };
        // Somebody else may have pushed in the same moment, just before this push or right on top of it.
        let now = self.fetch_target()?;
        if self.git.contains(&now, &version.commit)? {
            landed()
        } else if now != tip {
            Ok(Landing::Moved)
        } else {
            Err(error)
        }
    }
}

pub struct Local {
    pub checks: Vec<String>,
}

impl Host for Local {
    fn test(&self, place: &Place, version: &Version, branch: &str, dir: &Path) -> Result<Tests> {
        place.git.clone_for_agent(dir, branch, &version.commit, &[])?;
        for check in &self.checks {
            let mut command = Command::new("sh");
            command.args(["-c", check]).current_dir(dir);
            only_harmless_environment(&mut command);
            dies_with_the_engine(&mut command);
            let output = command.output().context("cannot run sh")?;
            if !output.status.success() {
                let text = [output.stdout, output.stderr].concat();
                let text = String::from_utf8_lossy(&text).into_owned();
                return Ok(Tests {
                    passed: false,
                    output: format!("$ {check}\n{}\n{}", tail(&text, OUTPUT), output.status),
                });
            }
        }
        Ok(Tests { passed: true, output: String::new() })
    }

    fn land(&self, place: &Place, version: &Version, _branch: &str) -> Result<Landing> {
        place.land(version, || Ok(()))
    }

    fn delete_branch(&self, place: &Place, branch: &str) -> Result<()> {
        place.publisher.send(Outgoing::DeleteBranch { git: place.git, branch }).map(drop)
    }
}

pub struct GitHub {
    /// "owner/repository".
    pub name: String,
}

impl GitHub {
    pub fn new(url: &str) -> Result<GitHub> {
        let name = url.trim_end_matches('/').trim_end_matches(".git").strip_prefix("https://github.com/");
        match name.filter(|name| name.split('/').filter(|part| !part.is_empty()).count() == 2) {
            Some(name) => Ok(GitHub { name: name.into() }),
            None => bail!("with host = \"github\", repo in owner.toml must look like https://github.com/owner/name"),
        }
    }

    fn checks_of(&self, commit: &str) -> Result<Vec<Value>> {
        let answer = github_read(&format!("repos/{}/commits/{commit}/check-runs?per_page=100", self.name))?;
        Ok(answer["check_runs"].as_array().cloned().unwrap_or_default())
    }

    fn log_of(&self, check: &Value) -> Result<String> {
        let name = check["name"].as_str().unwrap_or("a check");
        let end = check["conclusion"].as_str().unwrap_or("unknown");
        let log = match github_read(&format!("repos/{}/actions/jobs/{}/logs", self.name, check["id"])) {
            Ok(Value::String(log)) => tail(&log, OUTPUT).to_owned(),
            Ok(other) => other.to_string(),
            Err(error) if error.is::<Outage>() => return Err(error),
            Err(error) => format!("(its log could not be read: {error:#})"),
        };
        Ok(format!("{name} ended with {end}. The end of its log:\n{log}\n"))
    }

    fn open_pull_from(&self, branch: &str) -> Result<Option<Value>> {
        let owner = self.name.split('/').next().unwrap_or_default();
        let path = format!("repos/{}/pulls?state=open&head={owner}:{branch}", self.name);
        Ok(github_read(&path)?.get(0).cloned())
    }

    /// Opens a pull request, or brings the text of an open one up to date.
    fn open_pull(&self, place: &Place, version: &Version, branch: &str) -> Result<()> {
        let mut body = json!({"title": version.title, "body": version.pull_text, "base": place.target});
        let (method, path) = match self.open_pull_from(branch)? {
            Some(open) => ("PATCH", format!("repos/{}/pulls/{}", self.name, open["number"])),
            None => {
                body["head"] = json!(branch);
                ("POST", format!("repos/{}/pulls", self.name))
            }
        };
        place.publisher.send(Outgoing::GitHub { method, path: &path, body }).map(drop)
    }
}

fn push(place: &Place, version: &Version, branch: &str) -> Result<()> {
    let public = Some(version.base.as_str());
    let push = Outgoing::Push { git: place.git, commit: &version.commit, public, branch, force: true };
    place.publisher.send(push).map(drop)
}

impl Host for GitHub {
    fn test(&self, place: &Place, version: &Version, branch: &str, _dir: &Path) -> Result<Tests> {
        push(place, version, branch)?;
        let begun = Instant::now();
        let (mut seen, mut pause) = (0, 1);
        loop {
            // The first check shows up after a few seconds; after that there is no hurry.
            std::thread::sleep(Duration::from_secs(pause));
            let checks = self.checks_of(&version.commit)?;
            // While a check waits for a machine it may start at any moment, so look more often.
            let longest = if checks[0]["status"] == "queued" { 5 } else { 15 };
            pause = longest.min(pause * 2);
            if checks.is_empty() && begun.elapsed() > Duration::from_secs(15 * 60) {
                bail!("GitHub started no check for {branch} within 15 minutes; does a workflow run on pushes to it?");
            }
            // One more look once all are complete, because a workflow may start further jobs when one ends.
            let complete = !checks.is_empty() && checks.iter().all(|check| check["status"] == "completed");
            if !complete || checks.len() != seen {
                seen = if complete { checks.len() } else { 0 };
                continue;
            }
            let ended =
                |check: &Value, ways: &[&str]| check["conclusion"].as_str().is_some_and(|end| ways.contains(&end));
            let failed = checks.iter().filter(|check| !ended(check, &["success", "neutral", "skipped"]));
            let mut output = failed.map(|check| self.log_of(check)).collect::<Result<String>>()?;
            if output.is_empty() && !checks.iter().any(|check| ended(check, &["success"])) {
                output = "No check succeeded: all were skipped or ended as neutral, so nothing was tested.".into();
            }
            return Ok(Tests { passed: output.is_empty(), output });
        }
    }

    /// The pull request is for the record. GitHub marks it as merged once its commit is on the target branch.
    fn land(&self, place: &Place, version: &Version, branch: &str) -> Result<Landing> {
        place.land(version, || {
            // Already there after a test, and then this changes nothing. An undo may come here without one.
            push(place, version, branch)?;
            self.open_pull(place, version, branch)
        })
    }

    /// Through the API, because a push that deletes may be refused where the API is not.
    fn delete_branch(&self, place: &Place, branch: &str) -> Result<()> {
        if remote_commit(place.url, branch)?.is_none() {
            return Ok(());
        }
        // GitHub needs a few seconds to mark a pull request as merged. Without its branch it would count as closed.
        for pause in [1, 2, 4, 8, 15] {
            if self.open_pull_from(branch)?.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_secs(pause));
        }
        let path = format!("repos/{}/git/refs/heads/{branch}", self.name);
        place.publisher.send(Outgoing::GitHub { method: "DELETE", path: &path, body: Value::Null }).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_github_address_names_a_github_repository() {
        assert_eq!(GitHub::new("https://github.com/o/r.git").unwrap().name, "o/r");
        assert!(GitHub::new("https://token@github.com/o/r").is_err());
        assert!(GitHub::new("/srv/r.git").is_err());
    }
}
