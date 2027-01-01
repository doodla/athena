//! `owner.toml` (the user's walls, outside the repository) and `small.toml` (how the system works, inside it).

use crate::home::Home;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum HostKind {
    Github,
    Local,
}

/// An unknown key is refused: a misspelt `never_publish` must not quietly protect nothing.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Owner {
    pub repo: String,
    pub branch: String,
    pub notebook_branch: String,
    pub host: HostKind,
    #[serde(default)]
    pub local_check: Vec<String>,
    pub daily_usd: f64,
    pub day_starts_in: String,
    #[serde(default)]
    pub never_publish: Vec<String>,
    #[serde(default = "claude")]
    pub agent_program: String,
    pub gitleaks: Option<String>,
    #[serde(default)]
    pub footer: String,
    #[serde(default)]
    pub commit_trailers: Vec<String>,
}

fn claude() -> String {
    "claude".into()
}

impl Owner {
    pub fn load(home: &Home) -> Result<Owner> {
        let path = home.owner();
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!(
                "cannot read {}; write it first, as shown under \"Files in home\" in DESIGN.md",
                path.display()
            )
        })?;
        let owner: Owner =
            toml::from_str(&text).with_context(|| format!("{} is not right", path.display()))?;
        owner.time_zone()?;
        if owner.branch == owner.notebook_branch {
            bail!(
                "branch and notebook_branch in {} must differ",
                path.display()
            );
        }
        Ok(owner)
    }

    pub fn time_zone(&self) -> Result<jiff::tz::TimeZone> {
        jiff::tz::TimeZone::get(&self.day_starts_in).with_context(|| {
            format!(
                "day_starts_in = {:?} in owner.toml is not a time zone",
                self.day_starts_in
            )
        })
    }

    /// The secret scanner. Only a local host that does not name one may do without it.
    pub fn scanner(&self) -> Result<Option<PathBuf>> {
        let name = self.gitleaks.as_deref().unwrap_or("gitleaks");
        match find_program(name) {
            None if self.host == HostKind::Github || self.gitleaks.is_some() => bail!(
                "the secret scanner {name:?} was not found; install gitleaks or set `gitleaks` in owner.toml. \
                 Nothing is published without it"
            ),
            found => Ok(found),
        }
    }
}

fn find_program(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|path| path.is_file());
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

/// Unknown keys are accepted here, so that the last good engine can still read settings written for a newer one.
#[derive(Clone, Debug, Deserialize)]
pub struct Settings {
    #[serde(default = "three")]
    pub rounds: u32,
    pub worker: RoleSettings,
    pub reviewer: RoleSettings,
    pub investigator: RoleSettings,
    pub notebook: RoleSettings,
    #[serde(default)]
    pub sandbox: SandboxSettings,
    #[serde(default, rename = "source")]
    pub sources: Vec<Source>,
}

fn three() -> u32 {
    3
}

#[derive(Clone, Debug, Deserialize)]
pub struct RoleSettings {
    pub model: String,
    pub effort: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SandboxSettings {
    #[serde(default)]
    pub allow_domains: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Source {
    pub name: String,
    pub url: String,
    pub rev: String,
}

impl Settings {
    pub fn parse(text: &str) -> Result<Settings> {
        let settings: Settings = toml::from_str(text).context("small.toml is not right")?;
        if settings.worker.model == settings.reviewer.model {
            bail!(
                "small.toml gives the worker and the reviewer the same model ({}); they must differ",
                settings.worker.model
            );
        }
        for source in &settings.sources {
            if source.name.is_empty()
                || source.name.starts_with('.')
                || Path::new(&source.name).components().count() != 1
            {
                bail!(
                    "small.toml: {:?} cannot be the name of a source",
                    source.name
                );
            }
        }
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(worker: &str, reviewer: &str) -> String {
        format!(
            "[worker]\nmodel='{worker}'\neffort='low'\n[reviewer]\nmodel='{reviewer}'\neffort='low'\n\
             [investigator]\nmodel='c'\neffort='low'\n[notebook]\nmodel='d'\neffort='low'\n"
        )
    }

    #[test]
    fn the_same_model_may_not_review_its_own_work() {
        assert_eq!(Settings::parse(&settings("a", "b")).unwrap().rounds, 3);
        let error = Settings::parse(&settings("a", "a")).unwrap_err();
        assert!(error.to_string().contains("must differ"), "{error}");
    }

    #[test]
    fn the_settings_in_this_repository_are_right() {
        Settings::parse(include_str!("../../small.toml")).unwrap();
    }

    #[test]
    fn a_misspelt_wall_is_refused() {
        let good = "repo='r'\nbranch='b'\nnotebook_branch='n'\nhost='local'\ndaily_usd=1.0\nday_starts_in='UTC'\n";
        toml::from_str::<Owner>(good).unwrap();
        assert!(toml::from_str::<Owner>(&format!("{good}never_publsh=['x']\n")).is_err());
    }
}
