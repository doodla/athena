//! A reader's judgment on each sentence: what kind it is, and whether code holds the rule or only words ask for it.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};
use serde_json::{Value, json};

use crate::pages::Source;
use crate::refs::Tree;
use crate::{Surface, find, list, observation, str, strs};

const KINDS: [&str; 5] = ["rule", "fact", "pointer", "example", "frame"];
const HELD: [&str; 4] = ["enforced", "partly", "noticed", "asked"];
const STAKES: [&str; 3] = ["high", "medium", "low"];

/// The sentences of some surfaces, each once, and the marks they were given.
pub struct Marked {
    parts: Vec<Part>,
}

struct Part {
    id: String,
    title: String,
    /// Where each sentence stands first.
    sentences: Vec<(String, usize, String)>,
    marks: BTreeMap<String, Value>,
    /// Marks for sentences that are not there, or that have one already.
    spare: Vec<String>,
}

/// The words that a citation quotes stand in the lines it names.
pub fn stands(source: &Value, tree: &Tree) -> bool {
    let line = |key: &str| source[key].as_u64().unwrap_or(0) as usize;
    let lines: Vec<&str> = tree.text(str(&source["path"])).unwrap_or("").lines().collect();
    let cited = lines.get(line("start_line").wrapping_sub(1)..line("end_line")).map(|l| l.join("\n"));
    let quote = str(&source["quote"]);
    !quote.trim().is_empty() && cited.is_some_and(|c| c.contains(quote))
}

impl Part {
    fn observation(&self, marks: Vec<&Value>) -> Value {
        let count = |key: &str, value: &str| marks.iter().filter(|m| m[key] == value).count();
        let mut rows = vec![format!("sentences: {}", self.sentences.len())];
        rows.extend(KINDS.iter().map(|kind| format!("{kind}: {}", count("kind", kind))));
        rows.extend(HELD.iter().map(|held| format!("rules {held}: {}", count("held", held))));
        for stakes in STAKES {
            let of = marks.iter().filter(|m| m["stakes"] == stakes);
            let split = HELD.map(|held| format!("{} {held}", of.clone().filter(|m| m["held"] == held).count()));
            rows.push(format!("rules with {stakes} stakes: {}, {}", of.clone().count(), split.join(", ")));
        }
        let what =
            format!("A reader marked each sentence of {}: its kind, and for a rule whether code holds it.", self.title);
        observation(&format!("marks-{}", self.id), &what, rows)
    }
}

impl Marked {
    pub fn load(given: &Value, marks: &Value, surfaces: &[Surface]) -> Result<Marked> {
        let mut parts = vec![];
        for part in list(given) {
            let id = str(&part["id"]).to_owned();
            let (mut sentences, mut known) = (vec![], BTreeSet::new());
            for surface in strs(&part["surfaces"]) {
                for (path, sentence) in find(surfaces, surface)?.sentences() {
                    if known.insert(sentence.text.clone()) {
                        sentences.push((path.to_owned(), sentence.line, sentence.text));
                    }
                }
            }
            let (mut given, mut spare) = (BTreeMap::new(), vec![]);
            for mark in list(&marks[&id]) {
                let text = str(&mark["text"]).to_owned();
                if !known.contains(&text) || given.insert(text.clone(), mark.clone()).is_some() {
                    spare.push(text);
                }
            }
            parts.push(Part { id, title: str(&part["title"]).to_owned(), sentences, marks: given, spare });
        }
        if let Some(other) = marks.as_object().and_then(|m| m.keys().find(|k| !parts.iter().any(|p| p.id == **k))) {
            bail!("marks.json has marks for {other}, which surfaces.json does not list");
        }
        Ok(Marked { parts })
    }

    pub fn len(&self) -> usize {
        self.parts.iter().map(|p| p.marks.len()).sum()
    }

    /// What is wrong with the marks: a sentence without one, a mark without a sentence, a word that is not in use, a
    /// rule that code is said to hold with no code named, or a quote that is not where the mark says.
    pub fn faults(&self, tree: &Tree) -> Vec<String> {
        let mut faults = vec![];
        for part in &self.parts {
            let unmarked = part.sentences.iter().filter(|(.., text)| !part.marks.contains_key(text));
            faults.extend(unmarked.map(|(path, line, text)| format!("{path}:{line} has no mark: {text}")));
            faults.extend(part.spare.iter().map(|text| format!("{}: a mark without its sentence: {text}", part.id)));
            for (text, mark) in &part.marks {
                let rule = mark["kind"] == "rule";
                let code = ["enforced", "partly", "noticed"].contains(&str(&mark["held"]));
                let sound = KINDS.contains(&str(&mark["kind"]))
                    && if rule {
                        HELD.contains(&str(&mark["held"])) && STAKES.contains(&str(&mark["stakes"]))
                    } else {
                        mark["held"].is_null() && mark["stakes"].is_null()
                    }
                    && code != list(&mark["by"]).is_empty()
                    && !str(&mark["why"]).is_empty();
                if !sound || !list(&mark["by"]).iter().all(|source| stands(source, tree)) {
                    faults.push(format!("{}: the mark does not hold together: {text}: {mark}", part.id));
                }
            }
        }
        faults
    }

    pub fn observations(&self) -> Vec<Value> {
        let all = Part {
            id: "all".to_owned(),
            title: "these prompts together".to_owned(),
            sentences: self.parts.iter().flat_map(|p| p.sentences.clone()).collect(),
            marks: BTreeMap::new(),
            spare: vec![],
        };
        let each = self.parts.iter().map(|p| p.observation(p.marks.values().collect()));
        let marks = self.parts.iter().flat_map(|p| p.marks.values()).collect();
        each.chain([all.observation(marks), self.holders()]).collect()
    }

    /// Which files hold the rules. A rule counts once for each file that its mark names.
    fn holders(&self) -> Value {
        let mut files = BTreeMap::<&str, BTreeMap<&str, usize>>::new();
        for mark in self.parts.iter().flat_map(|p| p.marks.values()) {
            for path in list(&mark["by"]).iter().map(|s| str(&s["path"])).collect::<BTreeSet<_>>() {
                *files.entry(path).or_default().entry(str(&mark["held"])).or_default() += 1;
            }
        }
        let mut files: Vec<_> =
            files.into_iter().map(|(path, held)| (held.values().sum::<usize>(), path, held)).collect();
        files.sort_by_key(|(count, path, _)| (std::cmp::Reverse(*count), *path));
        let row = |(count, path, held): (usize, &str, BTreeMap<&str, usize>)| {
            let parts = HELD.iter().filter_map(|h| held.get(h).map(|n| format!("{n} {h}")));
            format!("{path}: {count} rules, {}", parts.collect::<Vec<_>>().join(", "))
        };
        observation(
            "holders-1",
            "The files were counted whose code holds a rule or notices its breach. A rule counts once for each file that its mark names.",
            [format!("files: {}", files.len())].into_iter().chain(files.into_iter().map(row)).collect(),
        )
    }

    /// The rules as a page: first those that only words hold although much depends on them.
    pub fn page(&self, source: &Source) -> String {
        let mut page = String::from(
            "# The rules, one by one\n\nEach rule in the prompts that are always loaded, and what holds it. Written by `promptmap` from \
             [marks.json](marks.json); the [study](README.md) says how the marks were made and how far to trust them.\n\n\
             - **enforced**: code refuses the breach or does the thing itself.\n- **partly**: code does so for a part of the rule, or only in some cases.\n\
             - **noticed**: an agent can break the rule, and code finds out later.\n- **asked**: only words. No code was found.\n",
        );
        for part in &self.parts {
            page += &format!("\n## {}\n", capital(&part.title));
            for stakes in STAKES {
                page += &format!("\n### Stakes: {stakes}\n\n| Rule | Held | Why |\n| --- | --- | --- |\n");
                for held in HELD.iter().rev() {
                    for (path, line, text) in &part.sentences {
                        let Some(mark) = part.marks.get(text).filter(|m| m["held"] == *held && m["stakes"] == stakes)
                        else {
                            continue;
                        };
                        let place = match path.strip_prefix("prompts/") {
                            Some(_) => format!("[{path}:{line}]({path}#L{line})"),
                            None => source.link(path, &json!(line), &json!(line)),
                        };
                        let by = source.links(&mark["by"]);
                        let text = text.replace('|', "\\|");
                        let why = str(&mark["why"]).replace('|', "\\|");
                        page += format!("| {text} ({place}) | {held} | {why} {by} |").as_str();
                        page += "\n";
                    }
                }
            }
        }
        page
    }
}

pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}
