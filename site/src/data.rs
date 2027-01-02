//! The studies and the journey, as their files hold them. What a study leaves out is empty here and not an error,
//! except for what every page needs.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde::de::DeserializeOwned;

pub struct Content {
    /// In the order in which the journey suggests to read them. Those it does not name come last.
    pub studies: Vec<Study>,
    pub journey: Journey,
}

pub struct Study {
    pub id: String,
    pub title: String,
    pub pin: Pin,
    pub intro: Intro,
    pub claims: Vec<Claim>,
    pub rationales: Vec<Rationale>,
    pub findings: Vec<Finding>,
    pub model: Model,
    pub lines: Lines,
    /// What the cited runs showed, by the path of the record and the name of the observation.
    pub observations: BTreeMap<(String, String), Observation>,
    /// README.md. A study may have none.
    pub write_up: Option<String>,
}

#[derive(Deserialize)]
pub struct Pin {
    pub study_id: String,
    pub system: String,
    pub repository_url: String,
    pub sha: String,
}

#[derive(Deserialize)]
pub struct Intro {
    pub title: Option<String>,
    pub question: Option<String>,
    pub what_is: Statement,
    #[serde(default)]
    pub what: Vec<Statement>,
    #[serde(default)]
    pub walkthrough: Vec<Statement>,
    #[serde(default)]
    pub limits: Vec<Statement>,
    #[serde(default)]
    pub summaries: Vec<Summary>,
    #[serde(default)]
    pub rationale_titles: Vec<Title>,
    #[serde(default)]
    pub glossary: Vec<Term>,
}

/// A sentence and the claims it rests on. Some studies write a bare sentence where there is no claim to name.
#[derive(Deserialize, Clone)]
#[serde(from = "Sentence")]
pub struct Statement {
    pub text: String,
    pub claims: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Sentence {
    Bare(String),
    Cited {
        text: String,
        #[serde(default)]
        claims: Vec<String>,
    },
}

impl From<Sentence> for Statement {
    fn from(sentence: Sentence) -> Self {
        match sentence {
            Sentence::Bare(text) => Statement {
                text,
                claims: vec![],
            },
            Sentence::Cited { text, claims } => Statement { text, claims },
        }
    }
}

/// Of a step of the model if `id` is one, and of the whole study otherwise.
#[derive(Deserialize)]
pub struct Summary {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub claims: Vec<String>,
}

#[derive(Deserialize)]
pub struct Title {
    pub id: String,
    pub title: String,
}

#[derive(Deserialize)]
pub struct Term {
    pub term: String,
    pub definition: String,
    #[serde(default)]
    pub claims: Vec<String>,
    /// Set for a word that a study uses about its own page, which this site words itself.
    pub about: Option<String>,
}

#[derive(Deserialize)]
pub struct Claim {
    pub id: String,
    pub mark: Mark,
    pub observed: Option<String>,
    pub text: String,
    #[serde(default)]
    pub sources: Vec<Source>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Read,
    Observed,
    Both,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Source {
    File {
        path: String,
        start_line: usize,
        end_line: usize,
        quote: String,
    },
    Run {
        path: String,
        observation: String,
    },
}

impl Claim {
    /// A rule that an agent is told to follow, where the study found no code that enforces it.
    pub fn asked(&self) -> bool {
        self.text.starts_with("[prose-only]")
    }

    /// The sentence without the tag in front of it.
    pub fn sentence(&self) -> &str {
        match self
            .text
            .strip_prefix('[')
            .and_then(|rest| rest.split_once("] "))
        {
            Some((_, sentence)) => sentence,
            None => &self.text,
        }
    }
}

#[derive(Deserialize)]
pub struct Rationale {
    pub id: String,
    pub title: Option<String>,
    pub decision: String,
    #[serde(default)]
    pub alternatives: Vec<String>,
    pub tradeoff: String,
    pub reversal_cost: String,
    pub provenance: String,
    pub authors_say: Option<String>,
    pub reason: Option<String>,
    #[serde(default)]
    pub claims: Vec<String>,
}

#[derive(Deserialize)]
pub struct Finding {
    pub id: String,
    pub kind: String,
    pub severity: String,
    pub impact: Option<String>,
    pub effort: Option<String>,
    #[serde(default)]
    pub subject: Vec<String>,
    pub detail: String,
    pub defence: Option<String>,
}

#[derive(Deserialize)]
pub struct Model {
    #[serde(default)]
    pub states: Vec<State>,
    #[serde(default)]
    pub transitions: Vec<Step>,
    #[serde(default)]
    pub touchpoints: Vec<Touchpoint>,
}

#[derive(Deserialize)]
pub struct State {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub claims: Vec<String>,
}

#[derive(Deserialize)]
pub struct Step {
    pub id: String,
    pub from: String,
    pub to: String,
    pub trigger: String,
    pub trigger_evaluated_by: Option<String>,
    pub guard: Option<String>,
    pub guard_evaluated_by: Option<String>,
    pub failure: Option<String>,
    pub retry: Option<Retry>,
    #[serde(default)]
    pub claims: Vec<String>,
}

#[derive(Deserialize)]
pub struct Retry {
    pub bound: Option<String>,
}

#[derive(Deserialize)]
pub struct Touchpoint {
    pub at: String,
    pub no_answer: String,
    #[serde(default)]
    pub claims: Vec<String>,
}

#[derive(Deserialize, Default)]
pub struct Lines {
    pub licence: Option<String>,
    pub files: BTreeMap<String, BTreeMap<usize, String>>,
}

#[derive(Deserialize, Clone)]
pub struct Observation {
    pub id: String,
    pub at: String,
    pub what: String,
    pub fits: bool,
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Deserialize)]
pub struct Journey {
    pub title: String,
    pub question: String,
    pub what_is: Vec<Cited>,
    pub scope: Cited,
    pub lanes: Vec<Lane>,
    pub steps: Vec<Stop>,
    pub remember: Vec<Cited>,
    pub next: Vec<String>,
}

/// A sentence and its claims, each as `<study>/<claim>`.
#[derive(Deserialize)]
pub struct Cited {
    pub text: String,
    pub cites: Vec<String>,
}

#[derive(Deserialize)]
pub struct Lane {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub person: bool,
    pub text: String,
    pub cites: Vec<String>,
}

#[derive(Deserialize)]
pub struct Stop {
    pub id: String,
    pub lane: String,
    pub title: String,
    pub say: Option<Say>,
    pub texts: Vec<Cited>,
    pub held: Option<Held>,
    #[serde(default)]
    pub otherwise: Vec<Otherwise>,
}

#[derive(Deserialize)]
pub struct Say {
    pub by: String,
    pub text: String,
    pub cites: Vec<String>,
}

/// What makes sure that a step goes as it should.
#[derive(Deserialize)]
pub struct Held {
    pub by: By,
    pub text: String,
    pub cites: Vec<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Code,
    Part,
    Words,
}

#[derive(Deserialize)]
pub struct Otherwise {
    pub when: String,
    pub text: String,
    pub cites: Vec<String>,
}

impl Content {
    pub fn load(studies: &Path, journey: &Path) -> Result<Content> {
        let journey: Journey = read(journey)?;
        let mut found = vec![];
        for entry in fs::read_dir(studies).with_context(|| studies.display().to_string())? {
            let dir = entry?.path();
            if dir.join("pin.json").is_file() {
                found.push(Study::load(&dir).with_context(|| dir.display().to_string())?);
            }
        }
        let place = |s: &Study| {
            journey
                .next
                .iter()
                .position(|id| *id == s.id)
                .unwrap_or(usize::MAX)
        };
        found.sort_by_key(|s| (place(s), s.id.clone()));
        for lane in journey.steps.iter().map(|s| &s.lane) {
            if !journey.lanes.iter().any(|l| l.id == *lane) {
                bail!("the journey has no lane {lane}");
            }
        }
        Ok(Content {
            studies: found,
            journey,
        })
    }

    pub fn study(&self, id: &str) -> Option<&Study> {
        self.studies.iter().find(|s| s.id == id)
    }

    /// The claim that `<study>/<claim>` names.
    pub fn claim(&self, cite: &str) -> Result<(&Study, &Claim)> {
        let (study, claim) = cite
            .split_once('/')
            .with_context(|| format!("{cite} is not <study>/<claim>"))?;
        let study = self
            .study(study)
            .with_context(|| format!("there is no study {study}"))?;
        let found = study.claims.iter().find(|c| c.id == claim);
        Ok((
            study,
            found.with_context(|| format!("there is no claim {cite}"))?,
        ))
    }
}

impl Study {
    fn load(dir: &Path) -> Result<Study> {
        let pin: Pin = read(&dir.join("pin.json"))?;
        let intro: Intro = read(&dir.join("intro.json"))?;
        let claims: Vec<Claim> = read(&dir.join("claims.json"))?;
        let page = dir.join("README.md");
        let write_up = page
            .is_file()
            .then(|| fs::read_to_string(&page))
            .transpose()?;
        let heading = write_up
            .iter()
            .flat_map(|t| t.lines())
            .find_map(|l| l.strip_prefix("# "));
        let title = intro
            .title
            .clone()
            .or(heading.map(str::to_owned))
            .unwrap_or_else(|| words(&pin.study_id));
        let mut observations = BTreeMap::new();
        for source in claims.iter().flat_map(|c| &c.sources) {
            let Source::Run { path, observation } = source else {
                continue;
            };
            let key = (path.clone(), observation.clone());
            if !observations.contains_key(&key) {
                let record: Record = read(&dir.join(path))?;
                let seen = record
                    .observations
                    .into_iter()
                    .map(|o| ((path.clone(), o.id.clone()), o));
                observations.extend(seen);
                if !observations.contains_key(&key) {
                    bail!("{path} has no observation {observation}");
                }
            }
        }
        let lines = dir.join("lines.json");
        Ok(Study {
            id: pin.study_id.clone(),
            title,
            rationales: read(&dir.join("rationales.json"))?,
            findings: read(&dir.join("findings.json"))?,
            model: read(&dir.join("model.json"))?,
            // Written by the checker. Until it has run, a claim shows its quotes alone.
            lines: if lines.is_file() {
                read(&lines)?
            } else {
                Lines::default()
            },
            pin,
            intro,
            claims,
            observations,
            write_up,
        })
    }

    /// The title of a design choice. Older studies keep it in the introduction.
    pub fn title_of<'a>(&'a self, rationale: &'a Rationale) -> &'a str {
        let listed = self
            .intro
            .rationale_titles
            .iter()
            .find(|t| t.id == rationale.id)
            .map(|t| t.title.as_str());
        rationale
            .title
            .as_deref()
            .or(listed)
            .unwrap_or(&rationale.decision)
    }
}

#[derive(Deserialize)]
struct Record {
    observations: Vec<Observation>,
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).with_context(|| path.display().to_string())?;
    serde_json::from_slice(&bytes).with_context(|| path.display().to_string())
}

/// An id as words: `close-pending` becomes `Close pending`.
pub fn words(id: &str) -> String {
    let text = id.replace('-', " ");
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}
