//! Measures the prompts of a studied system and writes down what it finds.
//!
//! `promptmap <source tree> <study>` reads four things that the study gives: `surfaces.json`, every text that reaches a
//! model and who sees it; `prompts/`, the texts that the system's own scripts wrote; `marks.json`, a reader's judgment on
//! each sentence of the prompts that are always loaded; and `faults.json`, what readers found wrong. It checks them
//! against the source, and writes `runs/analysis.json` with the numbers and the lists as pages. Nothing here knows the studied
//! system, beyond the kinds of names that [`refs`] looks for.

mod marks;
mod pages;
mod refs;
mod text;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use regex::Regex;
use serde_json::{Value, json};

use refs::Tree;
use text::{Sentence, likeness, sentences, triples, words};

/// A text that reaches a model.
struct Surface {
    id: String,
    group: String,
    /// Its parts by the path of each; none if the study only describes it.
    texts: Vec<(String, String)>,
}

fn main() -> Result<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [tree, study] = args.as_slice() else { bail!("usage: promptmap <source tree> <study>") };
    if !Path::new(tree).is_dir() {
        bail!("{tree} is not a directory");
    }
    let (tree, study) = (Tree::load(Path::new(tree))?, Path::new(study));
    let given = read(&study.join("surfaces.json"))?;
    let surfaces = list(&given["surfaces"]).iter().map(|s| load(s, &tree, study)).collect::<Result<Vec<_>>>()?;
    let found = read(&study.join("faults.json"))?;
    let marked = marks::Marked::load(&given["marked"], &read(&study.join("marks.json"))?, &surfaces)?;

    let mut faults = citations(&given, &tree);
    faults.extend(marked.faults(&tree));
    faults.extend(pages::unsound(&found, &tree));
    let (inventory, unlisted) = inventory(&given, &surfaces, &tree);
    faults.extend(unlisted);

    let mut seen = vec![inventory, sizes(&surfaces), loads(&given, &surfaces)?, style(&surfaces)];
    seen.extend([longest(&surfaces), references(&surfaces, &tree), repeats(&given, &surfaces)?]);
    seen.extend(marked.observations());
    seen.push(pages::count(&found));
    write_record(study, seen)?;
    let source = pages::Source::new(&read(&study.join("pin.json"))?);
    fs::write(study.join("SURFACES.md"), pages::surfaces(&given, &source))?;
    fs::write(study.join("RULES.md"), marked.page(&source))?;
    fs::write(study.join("FAULTS.md"), pages::faults(&found, &source))?;
    for fault in &faults {
        eprintln!("{fault}");
    }
    eprintln!("{} surfaces, {} marks, {} faults", surfaces.len(), marked.len(), faults.len());
    Ok(if faults.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// Takes the text of a surface from where `surfaces.json` says: files of the source (the last part of a path may be `*`),
/// a prompt that a script wrote, or the lines at the top of each skill, which an AI tool lists.
fn load(given: &Value, tree: &Tree, study: &Path) -> Result<Surface> {
    let mut texts = vec![];
    for pattern in strs(&given["files"]) {
        let (start, end) = pattern.split_once('*').unwrap_or((pattern, ""));
        let fits = |p: &&String| {
            *p == pattern
                || pattern.contains('*') && p.starts_with(start) && p.ends_with(end) && p.len() >= pattern.len()
        };
        let found: Vec<_> = tree.paths().filter(fits).collect();
        if found.is_empty() {
            bail!("{pattern} is no file of the source");
        }
        texts.extend(found.into_iter().map(|p| (p.clone(), tree.text(p).unwrap_or("").to_owned())));
    }
    for name in strs(&given["rendered"]) {
        let path = study.join(format!("prompts/{name}.md"));
        texts.push((
            format!("prompts/{name}.md"),
            fs::read_to_string(&path).with_context(|| path.display().to_string())?,
        ));
    }
    if given["skill_list"] == true {
        for skill in tree.skills() {
            let text = tree.text(&format!(".agents/skills/{skill}/SKILL.md")).unwrap_or("");
            texts.push((format!("the description of {skill}"), format!("- {skill}: {}\n", description(text))));
        }
    }
    let text = |key: &str| str(&given[key]).to_owned();
    Ok(Surface { id: text("id"), group: text("group"), texts })
}

/// The description at the top of a skill, as one line.
fn description(skill: &str) -> String {
    let top = skill.strip_prefix("---\n").and_then(|s| s.split_once("\n---")).map_or("", |(top, _)| top);
    let after = top.split_once("description:").map_or("", |(_, rest)| rest);
    let own = after.lines().enumerate().take_while(|(n, line)| *n == 0 || line.starts_with(' ')).map(|(_, l)| l.trim());
    own.filter(|l| !l.is_empty() && *l != ">-").collect::<Vec<_>>().join(" ")
}

impl Surface {
    fn bytes(&self) -> usize {
        self.texts.iter().map(|(_, t)| t.len()).sum()
    }

    fn words(&self) -> usize {
        self.texts.iter().map(|(_, t)| t.split_whitespace().count()).sum()
    }

    fn sentences(&self) -> Vec<(&str, Sentence)> {
        self.texts.iter().flat_map(|(p, t)| sentences(t).into_iter().map(move |s| (p.as_str(), s))).collect()
    }
}

/// Each quote of `surfaces.json` stands in the lines it names.
fn citations(given: &Value, tree: &Tree) -> Vec<String> {
    let mut faults = vec![];
    for surface in list(&given["surfaces"]) {
        for source in list(&surface["sources"]) {
            if !marks::stands(source, tree) {
                faults.push(format!("surface {}: the quote is not at {}", surface["id"], source));
            }
        }
    }
    faults
}

fn observation(id: &str, what: &str, evidence: Vec<String>) -> Value {
    json!({"id": id, "what": what, "evidence": evidence, "fits": true})
}

/// Which surfaces there are, and what the search for others found. A file that carries text to a model and that neither
/// a surface nor `passed_over` names is a fault.
fn inventory(given: &Value, surfaces: &[Surface], tree: &Tree) -> (Value, Vec<String>) {
    let mut named: BTreeSet<&str> = surfaces.iter().flat_map(|s| s.texts.iter().map(|(p, _)| p.as_str())).collect();
    for surface in list(&given["surfaces"]) {
        named.extend(list(&surface["sources"]).iter().map(|s| str(&s["path"])));
        named.extend(strs(&surface["made_by"]));
    }
    let passed: BTreeSet<&str> = list(&given["passed_over"]).iter().map(|p| str(&p["path"])).collect();
    let (mut evidence, mut faults) = (vec![format!("surfaces: {}", surfaces.len())], vec![]);
    let worded =
        list(&given["surfaces"]).iter().zip(surfaces).filter(|(g, s)| !s.texts.is_empty() || g["seen"] != Value::Null);
    let measured = surfaces.iter().filter(|s| !s.texts.is_empty()).count();
    evidence.push(format!("with their whole text, and measured: {measured}"));
    evidence.push(format!("with an example from a run: {}", worded.count() - measured));
    let mut groups = BTreeMap::<&str, usize>::new();
    surfaces.iter().for_each(|s| *groups.entry(&s.group).or_default() += 1);
    evidence.extend(groups.iter().map(|(group, count)| format!("{group}: {count}")));
    for search in list(&given["searches"]) {
        let pattern = Regex::new(str(&search["pattern"])).expect("a pattern in surfaces.json");
        let within = strs(&search["within"]);
        let paths = tree.paths().filter(|p| within.iter().any(|w| p.starts_with(w)));
        let hits: Vec<_> = paths.filter(|p| pattern.is_match(tree.text(p).unwrap_or(""))).collect();
        let (known, other): (Vec<&String>, Vec<&String>) = hits.iter().partition(|p| named.contains(p.as_str()));
        let (explained, lost): (Vec<&String>, Vec<&String>) = other.iter().partition(|p| passed.contains(p.as_str()));
        evidence.push(format!(
            "searched for {}: {} files, {} of them named by a surface, {} passed over for a reason, {} unexplained",
            str(&search["what"]),
            hits.len(),
            known.len(),
            explained.len(),
            lost.len()
        ));
        faults.extend(lost.iter().map(|p| format!("{p} ({}) is in no surface", str(&search["what"]))));
    }
    (
        observation(
            "inventory-1",
            "The surfaces were counted, and the source was searched for files that carry text to a model and are in none of them.",
            evidence,
        ),
        faults,
    )
}

fn sizes(surfaces: &[Surface]) -> Value {
    let rows = surfaces.iter().filter(|s| !s.texts.is_empty()).map(|s| {
        let sentences = s.sentences().len();
        format!("{}: {} bytes, {} words, {sentences} sentences, {} texts", s.id, s.bytes(), s.words(), s.texts.len())
    });
    observation("sizes-1", "The texts were measured.", rows.collect())
}

/// What each role is sent in every request, and what may be added.
fn loads(given: &Value, surfaces: &[Surface]) -> Result<Value> {
    let mut rows = vec![];
    for role in list(&given["roles"]) {
        for (key, title) in [("always", "always"), ("start", "at the start"), ("later", "when something calls for it")]
        {
            let all = strs(&role[key]).into_iter().map(|id| find(surfaces, id)).collect::<Result<Vec<_>>>()?;
            if !all.is_empty() {
                let (bytes, words) =
                    (all.iter().map(|s| s.bytes()).sum::<usize>(), all.iter().map(|s| s.words()).sum::<usize>());
                let names: Vec<_> = all.iter().map(|s| s.id.as_str()).collect();
                rows.push(format!(
                    "{}, {title}: {bytes} bytes, {words} words ({})",
                    str(&role["name"]),
                    names.join(", ")
                ));
            }
        }
    }
    Ok(observation(
        "loads-1",
        "The sizes were added up for each role. Texts that are only described have no size here.",
        rows,
    ))
}

/// Signs of how a rule is put. One sentence can have several.
const SIGNS: [(&str, &str); 8] = [
    ("forbid", r"(?i)\b(never|do not|don't|must not|may not|cannot|forbidden)\b"),
    ("demand in plain words (must, always, required, exactly)", r"(?i)\b(must|always|requires?d?|exactly)\b"),
    ("give a condition", r"(?i)\b(when|whenever|if|unless|until|before|after|once|while|where)\b"),
    ("limit with only", r"(?i)\bonly\b"),
    ("name an owner", r"(?i)\b(owns?|owned|owners?)\b"),
    (
        "say what wins",
        r"(?i)\b(overrides?|supersedes?|superseded|precedence|outranks?|wins?|instead of this|takes? priority|authoritative)\b",
    ),
    (
        "give a reason (because, since, so)",
        r"(?i)\b(because|since)\b|, so\b|\bso (that|the|an?|its?|no|this|these|each)\b",
    ),
    (
        "leave it to judgment",
        r"(?i)\b(judgment|when useful|if useful|when in doubt|proportionally|prefer|where possible|as needed|genuinely|materially)\b",
    ),
];

fn style(surfaces: &[Surface]) -> Value {
    let signs: Vec<_> = SIGNS.iter().map(|(name, pattern)| (name, Regex::new(pattern).expect("a pattern"))).collect();
    let mut rows = vec![];
    for surface in surfaces.iter().filter(|s| !s.texts.is_empty()) {
        let all = surface.sentences();
        let counts = signs
            .iter()
            .map(|(name, sign)| format!("{} {name}", all.iter().filter(|(_, s)| sign.is_match(&s.text)).count()));
        rows.push(format!("{}, {} sentences: {}", surface.id, all.len(), counts.collect::<Vec<_>>().join("; ")));
    }
    observation(
        "style-1",
        "The sentences were counted by words that show how a rule is put. One sentence can count several times.",
        rows,
    )
}

fn longest(surfaces: &[Surface]) -> Value {
    let mut rows = vec![];
    for surface in surfaces.iter().filter(|s| !s.texts.is_empty()) {
        let mut all: Vec<_> =
            surface.sentences().into_iter().map(|(p, s)| (words(&s.text).len(), p.to_owned(), s)).collect();
        all.sort_by_key(|(length, ..)| std::cmp::Reverse(*length));
        let over = |limit| all.iter().filter(|(length, ..)| *length > limit).count();
        let middle = all.get(all.len() / 2).map_or(0, |(length, ..)| *length);
        let top: Vec<_> =
            all.iter().take(3).map(|(length, path, s)| format!("{length} words at {path}:{}", s.line)).collect();
        rows.push(format!("{}: half have {middle} words or more; {} of {} have more than 40, {} more than 60, {} more than 100; longest: {}", surface.id, over(40), all.len(), over(60), over(100), top.join(", ")));
    }
    observation("length-1", "The words of each sentence were counted.", rows)
}

fn references(surfaces: &[Surface], tree: &Tree) -> Value {
    let (mut named, mut lost) = (BTreeMap::<&str, usize>::new(), BTreeMap::<String, BTreeSet<String>>::new());
    for (path, text) in
        surfaces.iter().flat_map(|s| &s.texts).map(|(path, text)| (path, text)).collect::<BTreeMap<_, _>>()
    {
        let (counts, gone) = refs::check(tree, path, text);
        counts.iter().for_each(|(kind, count)| *named.entry(kind).or_default() += count);
        for name in gone {
            lost.entry(format!("{} {}", name.kind, name.name)).or_default().insert(path.clone());
        }
    }
    let mut rows: Vec<_> = named.iter().map(|(kind, count)| format!("names of the kind {kind}: {count}")).collect();
    rows.push(format!("not found: {}", lost.len()));
    rows.extend(lost.iter().map(|(name, paths)| {
        format!("not found: {name}, in {}", paths.iter().map(String::as_str).collect::<Vec<_>>().join(", "))
    }));
    observation(
        "references-1",
        "Everything that the texts name and that could be in the source was looked up. A name counts once for each text.",
        rows,
    )
}

/// Sentences that say nearly the same, among all that one role may see.
fn repeats(given: &Value, surfaces: &[Surface]) -> Result<Value> {
    /// Shorter sentences are alike by chance.
    const LEAST: usize = 6;
    let (mut rows, mut pairs) = (vec![], BTreeMap::new());
    for role in list(&given["roles"]) {
        let ids = ["always", "start", "later"].iter().flat_map(|key| strs(&role[*key]));
        let all = ids.map(|id| find(surfaces, id)).collect::<Result<Vec<_>>>()?;
        let mut units: Vec<_> = vec![];
        for (path, sentence) in all.iter().flat_map(|s| s.sentences()) {
            let set = triples(&sentence.text);
            if set.len() >= LEAST {
                units.push((path, sentence, set));
            }
        }
        let mut holders = HashMap::<&str, Vec<usize>>::new();
        for (at, (_, _, set)) in units.iter().enumerate() {
            set.iter().for_each(|t| holders.entry(t).or_default().push(at));
        }
        let (mut same, mut near) = (0, 0);
        for (at, (path, sentence, set)) in units.iter().enumerate() {
            let others: BTreeSet<usize> =
                set.iter().flat_map(|t| &holders[t.as_str()]).copied().filter(|o| *o > at).collect();
            for (other_path, other, other_set) in others.into_iter().map(|o| &units[o]) {
                let like = likeness(set, other_set);
                if like >= 0.5 {
                    *(if like == 1.0 { &mut same } else { &mut near }) += 1;
                    pairs.insert(format!("{path}:{} and {other_path}:{}", sentence.line, other.line), like);
                }
            }
        }
        rows.push(format!(
            "{}: {} sentences compared, {same} pairs the same, {near} pairs nearly the same",
            str(&role["name"]),
            units.len(),
        ));
    }
    let mut pairs: Vec<_> = pairs.into_iter().collect();
    pairs.sort_by(|a, b| b.1.total_cmp(&a.1));
    rows.extend(pairs.into_iter().map(|(pair, like)| format!("{:.0}%: {pair}", like * 100.0)));
    Ok(observation(
        "repeats-1",
        "Among all texts that one role may see, sentences were compared by the runs of three words that they share. Nearly the same means half or more of them.",
        rows,
    ))
}

/// Writes the observations. Each keeps its time as long as it says the same, and lists the claims that cite it.
fn write_record(study: &Path, mut seen: Vec<Value>) -> Result<()> {
    let path = study.join("runs/analysis.json");
    let before = read(&path).unwrap_or_default();
    let claims = read(&study.join("claims.json")).unwrap_or_default();
    let now = jiff::Timestamp::now().strftime("%FT%TZ").to_string();
    for one in &mut seen {
        let old =
            list(&before["observations"]).iter().find(|o| o["id"] == one["id"] && o["evidence"] == one["evidence"]);
        one["at"] = old.map_or_else(|| json!(now), |o| o["at"].clone());
        let cites = |c: &&Value| {
            list(&c["sources"]).iter().any(|s| s["path"] == "runs/analysis.json" && s["observation"] == one["id"])
        };
        one["claims"] = list(&claims).iter().filter(cites).map(|c| c["id"].clone()).collect();
    }
    let record = json!({
        "schema": "study.run/1", "firstmate": read(&study.join("pin.json"))?["sha"],
        "settings": ["No model ran. The texts were measured by the program promptmap of this repository.", "The marks are a reader's judgment. The program only checks that each sentence has one and that the quoted code is where the mark says."],
        "observations": seen,
    });
    Ok(fs::write(path, serde_json::to_string_pretty(&record)? + "\n")?)
}

fn find<'a>(surfaces: &'a [Surface], id: &str) -> Result<&'a Surface> {
    surfaces.iter().find(|s| s.id == id).with_context(|| format!("no surface {id}"))
}

fn read(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).with_context(|| path.display().to_string())?;
    serde_json::from_slice(&bytes).with_context(|| path.display().to_string())
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn str(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn strs(value: &Value) -> Vec<&str> {
    list(value).iter().map(str).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_is_read_from_the_top_of_a_skill() {
        let folded = "---\nname: a\ndescription: >-\n  Use when\n  asked.\nother: x\n---\n# a\n";
        assert_eq!(description(folded), "Use when asked.");
        assert_eq!(description("---\nname: a\ndescription: Use it.\n---\n"), "Use it.");
    }
}
