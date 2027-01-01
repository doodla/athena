//! Where tests run and how a change gets onto the target branch: on GitHub, or next to a local bare repository.

use crate::agent::{dies_with_the_engine, only_harmless_environment};
use crate::git::Git;
use crate::home::tail;
use crate::job::{Tests, Version};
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
}

impl Place<'_> {
    /// Brings the mirror up to date with the target branch and returns where that is.
    pub fn fetch_target(&self) -> Result<String> {
        self.git
            .fetch(
                self.url,
                self.target,
                &format!("refs/heads/{}", self.target),
            )?
            .with_context(|| format!("{} has no branch {}", self.url, self.target))
    }
}

pub struct Local {
    pub checks: Vec<String>,
}

impl Host for Local {
    fn test(&self, place: &Place, version: &Version, branch: &str, dir: &Path) -> Result<Tests> {
        place
            .git
            .clone_for_agent(dir, branch, &version.commit, &[])?;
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
        Ok(Tests {
            passed: true,
            output: String::new(),
        })
    }

    fn land(&self, place: &Place, version: &Version, _branch: &str) -> Result<Landing> {
        let tip = place.fetch_target()?;
        if place.git.contains(&tip, &version.commit)? {
            return Ok(Landing::Landed(version.commit.clone()));
        }
        if tip != version.base {
            return Ok(Landing::Moved);
        }
        let push = Outgoing::Push {
            git: place.git,
            commit: &version.commit,
            public: Some(&tip),
            branch: place.target,
            force: false,
        };
        match place.publisher.send(push) {
            Ok(_) => Ok(Landing::Landed(version.commit.clone())),
            // Somebody else may have pushed in the same moment.
            Err(_) if place.fetch_target()? != tip => Ok(Landing::Moved),
            Err(error) => Err(error),
        }
    }
}

pub struct GitHub {
    /// "owner/repository".
    pub name: String,
}

impl GitHub {
    pub fn new(url: &str) -> Result<GitHub> {
        let name = url
            .trim_end_matches('/')
            .trim_end_matches(".git")
            .strip_prefix("https://github.com/");
        match name.filter(|name| name.split('/').filter(|part| !part.is_empty()).count() == 2) {
            Some(name) => Ok(GitHub { name: name.into() }),
            None => bail!(
                "with host = \"github\", repo in owner.toml must look like https://github.com/owner/name"
            ),
        }
    }

    fn checks_of(&self, commit: &str) -> Result<Vec<Value>> {
        let answer = github_read(&format!(
            "repos/{}/commits/{commit}/check-runs?per_page=100",
            self.name
        ))?;
        Ok(answer["check_runs"].as_array().cloned().unwrap_or_default())
    }

    fn log_of(&self, check: &Value) -> String {
        let name = check["name"].as_str().unwrap_or("a check");
        let end = check["conclusion"].as_str().unwrap_or("unknown");
        let log = match github_read(&format!(
            "repos/{}/actions/jobs/{}/logs",
            self.name, check["id"]
        )) {
            Ok(Value::String(log)) => tail(&log, OUTPUT).to_owned(),
            Ok(other) => other.to_string(),
            Err(error) => format!("(its log could not be read: {error:#})"),
        };
        format!("{name} ended with {end}. The end of its log:\n{log}\n")
    }

    fn pulls_from(&self, branch: &str) -> Result<Vec<Value>> {
        let owner = self.name.split('/').next().unwrap_or_default();
        let path = format!(
            "repos/{}/pulls?state=all&head={owner}:{branch}&per_page=100",
            self.name
        );
        Ok(github_read(&path)?.as_array().cloned().unwrap_or_default())
    }

    /// The commit on the target branch, if a pull request with exactly this version was merged.
    fn merged(&self, version: &Version, branch: &str) -> Result<Option<String>> {
        let pulls = self.pulls_from(branch)?;
        let this = |pull: &&Value| {
            pull["head"]["sha"] == version.commit.as_str() && !pull["merged_at"].is_null()
        };
        let Some(pull) = pulls.iter().find(this) else {
            return Ok(None);
        };
        let commit = pull["merge_commit_sha"]
            .as_str()
            .context("GitHub names no commit for a merged pull request")?;
        Ok(Some(commit.to_owned()))
    }

    /// Opens a pull request, or brings the text of an open one up to date. Returns its number.
    fn open_pull(&self, place: &Place, version: &Version, branch: &str) -> Result<u64> {
        let mut body =
            json!({"title": version.title, "body": version.pull_text, "base": place.target});
        let open = self
            .pulls_from(branch)?
            .into_iter()
            .find(|pull| pull["state"] == "open");
        let pull = match open {
            Some(open) => {
                let path = format!("repos/{}/pulls/{}", self.name, open["number"]);
                place.publisher.send(Outgoing::GitHub {
                    method: "PATCH",
                    path: &path,
                    body,
                })?
            }
            None => {
                body["head"] = json!(branch);
                let path = format!("repos/{}/pulls", self.name);
                place.publisher.send(Outgoing::GitHub {
                    method: "POST",
                    path: &path,
                    body,
                })?
            }
        };
        pull["number"]
            .as_u64()
            .context("GitHub gave the pull request no number")
    }
}

fn push(place: &Place, version: &Version, branch: &str) -> Result<()> {
    let public = Some(version.base.as_str());
    let push = Outgoing::Push {
        git: place.git,
        commit: &version.commit,
        public,
        branch,
        force: true,
    };
    place.publisher.send(push).map(drop)
}

impl Host for GitHub {
    fn test(&self, place: &Place, version: &Version, branch: &str, _dir: &Path) -> Result<Tests> {
        push(place, version, branch)?;
        let begun = Instant::now();
        let mut seen = 0;
        loop {
            std::thread::sleep(Duration::from_secs(15));
            let checks = self.checks_of(&version.commit)?;
            if checks.is_empty() && begun.elapsed() > Duration::from_secs(15 * 60) {
                bail!(
                    "GitHub started no check for {branch} within 15 minutes; does a workflow run on pushes to it?"
                );
            }
            // One more look once all are complete, because a workflow may start further jobs when one ends.
            let complete =
                !checks.is_empty() && checks.iter().all(|check| check["status"] == "completed");
            if !complete || checks.len() != seen {
                seen = if complete { checks.len() } else { 0 };
                continue;
            }
            let good = |check: &&Value| {
                matches!(
                    check["conclusion"].as_str(),
                    Some("success" | "neutral" | "skipped")
                )
            };
            let output: String = checks
                .iter()
                .filter(|check| !good(check))
                .map(|check| self.log_of(check))
                .collect();
            return Ok(Tests {
                passed: output.is_empty(),
                output,
            });
        }
    }

    fn land(&self, place: &Place, version: &Version, branch: &str) -> Result<Landing> {
        // Asked first: a merge that the last run did not get to write down has moved the target branch too.
        let merged = self.merged(version, branch)?;
        let tip = place.fetch_target()?;
        if let Some(commit) = merged {
            return Ok(Landing::Landed(commit));
        }
        if tip != version.base {
            return Ok(Landing::Moved);
        }
        // Already there after a test, and then this changes nothing. An undo may come here without one.
        push(place, version, branch)?;
        let number = self.open_pull(place, version, branch)?;
        let path = format!("repos/{}/pulls/{number}/merge", self.name);
        let (title, message) = (&version.title, &version.message);
        let order = json!({"merge_method": "squash", "sha": version.commit, "commit_title": title, "commit_message": message});
        // GitHub needs a moment after a pull request appears before it lets it be merged.
        for wait in [3, 10, 30, 0] {
            let error = match place.publisher.send(Outgoing::GitHub {
                method: "PUT",
                path: &path,
                body: order.clone(),
            }) {
                Ok(answer) => {
                    let commit = answer["sha"]
                        .as_str()
                        .context("GitHub names no commit for the merge")?;
                    place.fetch_target()?;
                    return Ok(Landing::Landed(commit.to_owned()));
                }
                Err(error) => error,
            };
            if let Some(commit) = self.merged(version, branch)? {
                place.fetch_target()?;
                return Ok(Landing::Landed(commit));
            }
            if place.fetch_target()? != tip {
                return Ok(Landing::Moved);
            }
            if wait == 0 {
                return Err(error.context(format!("GitHub would not merge pull request {number}")));
            }
            std::thread::sleep(Duration::from_secs(wait));
        }
        unreachable!("the last wait is 0")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_github_address_names_a_github_repository() {
        assert_eq!(
            GitHub::new("https://github.com/o/r.git").unwrap().name,
            "o/r"
        );
        assert!(GitHub::new("https://token@github.com/o/r").is_err());
        assert!(GitHub::new("/srv/r.git").is_err());
    }
}
