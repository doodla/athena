//! The rules. Each returns what breaks it, as an id and a reason.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::study::{Study, filled, list, str, strs};

type Offences = Vec<(String, String)>;
type Rule = fn(&Study) -> Offences;

/// In the order of `validation.json`. What each one asks is said at its function.
pub const ALL: [(&str, Rule); 21] = [
    ("uncited-claim", uncited_claim),
    ("wrong-sha", wrong_sha),
    ("bad-citation", bad_citation),
    ("quote-mismatch", quote_mismatch),
    ("stated-without-source", stated_without_source),
    ("inferred-shown-as-stated", inferred_shown_as_stated),
    ("incomplete-card", incomplete_card),
    ("unsupported-number", unsupported_number),
    ("uncited-element", uncited_element),
    ("unreachable-state", unreachable_state),
    ("dead-end", dead_end),
    ("dangling-target", dangling_target),
    ("missing-guard", missing_guard),
    ("undeclared-counter", undeclared_counter),
    ("unbounded-retry", unbounded_retry),
    ("unexercised-path", unexercised_path),
    ("divergence-unrecorded", divergence_unrecorded),
    ("missing-limit-or-list", missing_limit_or_list),
    ("unused-claim", unused_claim),
    ("broken-link", broken_link),
    ("page-differs", page_differs),
];

/// A claim marked `read` cites the source, one marked `observed` cites a run, and one marked `both` cites both.
fn uncited_claim(study: &Study) -> Offences {
    let mut found = vec![];
    for claim in list(&study.claims) {
        let kinds: BTreeSet<&str> = list(&claim["sources"]).iter().map(|s| str(&s["kind"])).collect();
        let wanted: &[&str] = match str(&claim["mark"]) {
            "read" => &["file"],
            "observed" => &["run"],
            "both" => &["file", "run"],
            _ => &[],
        };
        if wanted.is_empty() || !kinds.iter().eq(wanted) {
            found.push(offence(claim, format!("marked {}, cites {kinds:?}", claim["mark"])));
        }
    }
    found
}

/// Every citation of the source names the commit in `pin.json`, and so does each run record that names one.
fn wrong_sha(study: &Study) -> Offences {
    let (pinned, system) = (&study.pin["sha"], str(&study.pin["system"]));
    let cited = file_sources(study).filter(|(_, s)| &s["sha"] != pinned).map(|(c, s)| offence(c, s["sha"].to_string()));
    let ran = study.runs.iter().filter(|(_, r)| r.get(system).is_some_and(|sha| sha != pinned));
    cited.chain(ran.map(|(path, r)| (path.clone(), r[system].to_string()))).collect()
}

/// A cited file has the cited lines. A cited observation exists, with the cited time and result. In the study's own
/// records, an observation lists just the claims that cite it.
fn bad_citation(study: &Study) -> Offences {
    let mut found: Offences =
        file_sources(study).filter_map(|(c, s)| Some(offence(c, study.cited_lines(s).err()?))).collect();
    for claim in list(&study.claims) {
        for source in list(&claim["sources"]).iter().filter(|s| s["kind"] == "run") {
            let (path, name) = (str(&source["path"]), str(&source["observation"]));
            let wrong = match study.observation(source) {
                None => "does not exist",
                Some(o) if o["at"] != source["at"] || o["fits"] != source["fits"] => "has another time or result",
                Some(o) if path.starts_with("runs/") && !list(&o["claims"]).contains(&claim["id"]) => {
                    "does not list the claim"
                }
                Some(_) => continue,
            };
            found.push(offence(claim, format!("{name} in {path} {wrong}")));
        }
    }
    for (path, run) in study.runs.iter().filter(|(path, _)| path.starts_with("runs/")) {
        for seen in list(&run["observations"]) {
            for id in strs(&seen["claims"]) {
                let claim = list(&study.claims).iter().find(|c| c["id"] == id);
                let cites = |s: &Value| s["path"] == *path && s["observation"] == seen["id"];
                if !claim.is_some_and(|c| list(&c["sources"]).iter().any(cites)) {
                    found.push((id.to_owned(), format!("does not cite {} in {path}, which lists it", seen["id"])));
                }
            }
        }
    }
    found
}

/// Every quote stands in its cited lines, character for character.
fn quote_mismatch(study: &Study) -> Offences {
    let holds = |s: &Value| filled(&s["quote"]) && study.cited_lines(s).is_ok_and(|l| l.contains(str(&s["quote"])));
    file_sources(study)
        .filter(|(_, s)| !holds(s))
        .map(|(c, s)| offence(c, format!("{}:{} does not say {}", str(&s["path"]), s["start_line"], s["quote"])))
        .collect()
}

/// A design choice whose reason is called stated quotes the authors, and the words stand in the lines it cites. One
/// called evidenced cites some. Comment signs and line breaks inside the words do not count.
fn stated_without_source(study: &Study) -> Offences {
    let holds = |card: &Value| match str(&card["provenance"]) {
        "stated" => {
            let lines = list(&card["sources"]).iter().filter_map(|s| study.cited_lines(s).ok());
            let said = letters(str(&card["authors_say"]));
            !said.is_empty() && letters(&lines.collect::<String>()).contains(&said)
        }
        "evidenced" => filled(&card["sources"]),
        _ => true,
    };
    let cards = list(&study.rationales).iter().filter(|card| !holds(card));
    cards.map(|card| offence(card, "what it cites does not say it")).collect()
}

/// A reason that the study inferred is not given as the authors' words.
fn inferred_shown_as_stated(study: &Study) -> Offences {
    let cards = list(&study.rationales).iter().filter(|c| c["provenance"] == "inferred");
    cards.filter(|c| filled(&c["authors_say"])).map(|c| offence(c, "inferred, yet it quotes the authors")).collect()
}

/// A design choice has every part of its card, and its provenance is stated, evidenced or inferred. Its title may stand
/// in the introduction.
fn incomplete_card(study: &Study) -> Offences {
    let mut found = vec![];
    let titles = list(&study.intro["rationale_titles"]);
    for card in list(&study.rationales) {
        if !titles.iter().chain([card]).any(|t| t["id"] == card["id"] && filled(&t["title"])) {
            found.push(offence(card, "no title"));
        }
        for part in ["decision", "alternatives", "tradeoff", "reversal_cost", "claims"] {
            if !filled(&card[part]) {
                found.push(offence(card, format!("no {part}")));
            }
        }
        if !["stated", "evidenced", "inferred"].contains(&str(&card["provenance"])) {
            found.push(offence(card, format!("provenance {}", card["provenance"])));
        }
    }
    found
}

/// A number written in digits in a claim stands in its cited lines or runs. One in the model, the introduction or a
/// design choice stands there or in the text of the claims it names.
fn unsupported_number(study: &Study) -> Offences {
    let mut found = vec![];
    let mut known = BTreeMap::new();
    for claim in list(&study.claims) {
        let mut cited = String::new();
        for source in list(&claim["sources"]) {
            cited += &match str(&source["kind"]) {
                "file" => study.cited_lines(source).unwrap_or_default(),
                _ => {
                    let run = study.runs.get(str(&source["path"])).unwrap_or(&Value::Null);
                    let seen = study.observation(source).unwrap_or(&Value::Null);
                    [&run["claude_code"], &run["settings"], &seen["what"], &seen["evidence"]].map(words).join("\n")
                }
            };
            cited.push('\n');
        }
        let (said, mut support) = (numbers(str(&claim["text"])), numbers(&cited));
        found.extend(said.difference(&support).map(|n| offence(claim, format!("{n} is not in what it cites"))));
        support.extend(said);
        known.insert(str(&claim["id"]), support);
    }
    for element in elements(study) {
        let support: BTreeSet<_> =
            references(element).iter().filter_map(|id| known.get(id)).flatten().cloned().collect();
        let said = numbers(&words(element));
        found.extend(said.difference(&support).map(|n| offence(element, format!("{n} is not in its claims"))));
    }
    found
}

/// Every part of the model, and every text and definition of the introduction, names a claim. A definition of a word
/// that the study uses about itself (`"about": "page"`) needs none.
fn uncited_element(study: &Study) -> Offences {
    let model = &study.model;
    let mut parts: Vec<&Value> = vec![&model["unhandled"], &model["concurrency"]];
    for key in ["states", "transitions", "counters", "touchpoints"] {
        parts.extend(list(&model[key]));
    }
    parts.extend(list(&model["transitions"]).iter().map(|t| &t["retry"]).filter(|r| r.is_object()));
    parts.extend(list(&model["unhandled"]["failures"]));
    objects(&study.intro, &mut |o| {
        if (o.get("text").is_some() || o.get("definition").is_some()) && o["about"] != "page" {
            parts.push(o);
        }
    });
    parts.into_iter().filter(|p| !filled(&p["claims"])).map(|p| offence(p, "names no claim")).collect()
}

/// Every state can be reached from an initial one.
fn unreachable_state(study: &Study) -> Offences {
    let states = list(&study.model["states"]);
    let mut reached: BTreeSet<&str> = states.iter().filter(|s| s["kind"] == "initial").map(|s| str(&s["id"])).collect();
    // Each round that matters reaches one state more.
    for _ in states {
        let steps = list(&study.model["transitions"]).iter().filter(|t| reached.contains(str(&t["from"])));
        let next: Vec<&str> = steps.map(|t| str(&t["to"])).collect();
        reached.extend(next);
    }
    states.iter().filter(|s| !reached.contains(str(&s["id"]))).map(|s| offence(s, "no way leads to it")).collect()
}

/// A state that is not final leads to another one.
fn dead_end(study: &Study) -> Offences {
    let is_final = |s: &Value| str(&s["kind"]) == "final" || str(&s["kind"]).starts_with("terminal-");
    let leaves =
        |s: &Value| list(&study.model["transitions"]).iter().any(|t| t["from"] == s["id"] && t["to"] != s["id"]);
    let states = list(&study.model["states"]).iter();
    states.filter(|s| !is_final(s) && !leaves(s)).map(|s| offence(s, "not final, and no step leaves it")).collect()
}

/// Whatever names a claim, a state, a step or a design choice names one that exists, and no id is used twice.
fn dangling_target(study: &Study) -> Offences {
    let model = &study.model;
    let mut found = vec![];
    let mut ids = BTreeSet::new();
    let defined = [&study.claims, &study.rationales, &study.findings];
    let of_model = ["states", "transitions", "counters", "touchpoints"].map(|key| &model[key]);
    for item in defined.into_iter().chain(of_model).flat_map(list) {
        if !ids.insert(str(&item["id"])) {
            found.push(offence(item, "this id is used twice"));
        }
    }
    let among = |items: &Value| -> BTreeSet<String> { list(items).iter().map(|i| str(&i["id"]).to_owned()).collect() };
    let (claims, states, steps) = (among(&study.claims), among(&model["states"]), among(&model["transitions"]));
    let cards = among(&study.rationales);
    let mut names = |by: &Value, targets: Vec<&str>, known: &BTreeSet<String>| {
        let lost = targets.into_iter().filter(|t| !known.contains(*t));
        found.extend(lost.map(|t| offence(by, format!("names {t:?}, which does not exist"))));
    };
    for element in elements(study) {
        names(element, references(element), &claims);
    }
    for claim in list(&study.claims) {
        names(claim, strs(&claim["contradicts"]), &claims);
    }
    for step in list(&model["transitions"]) {
        names(step, vec![str(&step["from"]), str(&step["to"])], &states);
    }
    for counter in list(&model["counters"]) {
        names(counter, strs(&counter["changed_by"]), &steps);
    }
    for touchpoint in list(&model["touchpoints"]) {
        names(touchpoint, vec![str(&touchpoint["at"])], &states);
    }
    for title in list(&study.intro["rationale_titles"]) {
        names(title, vec![str(&title["id"])], &cards);
    }
    let any = claims.iter().chain(&states).chain(&steps).chain(&cards).cloned().collect();
    for finding in list(&study.findings) {
        names(finding, strs(&finding["subject"]), &any);
    }
    found
}

/// A step says what it depends on and who judges that, or that it depends on nothing. Of two steps that leave one
/// state on one trigger, both depend on something.
fn missing_guard(study: &Study) -> Offences {
    let steps = list(&study.model["transitions"]);
    let guarded = |t: &Value| filled(&t["guard"]) && t["guard"] != "none";
    let mut found = vec![];
    for step in steps {
        if step.get("guard").is_none() {
            found.push(offence(step, "says nothing of a guard"));
        } else if guarded(step) && !filled(&step["guard_evaluated_by"]) {
            found.push(offence(step, "does not say who judges the guard"));
        }
        let twin = |t: &&Value| t["id"] != step["id"] && t["from"] == step["from"] && t["trigger"] == step["trigger"];
        if let Some(other) = steps.iter().find(twin).filter(|_| !guarded(step)) {
            found.push(offence(step, format!("no guard tells it from {}", str(&other["id"]))));
        }
    }
    found
}

/// A counter that a step depends on is declared, with its start and the steps that change it.
fn undeclared_counter(study: &Study) -> Offences {
    let counters = list(&study.model["counters"]);
    let mut found: Offences = counters
        .iter()
        .filter(|c| !c["start"].is_number() || !filled(&c["changed_by"]))
        .map(|c| offence(c, "has no start, or no step changes it"))
        .collect();
    for step in list(&study.model["transitions"]) {
        let lost = strs(&step["guard_counters"]).into_iter().filter(|name| !counters.iter().any(|c| c["id"] == *name));
        found.extend(lost.map(|name| offence(step, format!("counter {name} is not declared"))));
    }
    found
}

/// A step that tries again says how often at most, or names the claims that say there is no such bound.
fn unbounded_retry(study: &Study) -> Offences {
    list(&study.model["transitions"])
        .iter()
        .filter(|t| {
            !t["retry"].is_null() && !filled(&t["retry"]["bound"]) && !filled(&t["retry"]["bound_absent_claims"])
        })
        .map(|t| offence(t, "tries again with no bound, and no claim says so"))
        .collect()
}

/// A step rests on at least one claim that was seen in a run, or a finding about the limits of the runs or the model
/// names it. This does not show that the whole step was seen.
fn unexercised_path(study: &Study) -> Offences {
    let seen = |id: &str| list(&study.claims).iter().any(|c| c["id"] == id && c["mark"] != "read");
    let steps = list(&study.model["transitions"]).iter();
    steps
        .filter(|t| !strs(&t["claims"]).into_iter().any(seen))
        .filter(|t| !has_finding(study, &["partly-run", "model-limit"], str(&t["id"])))
        .map(|t| offence(t, "only read, and no finding says so"))
        .collect()
}

/// A claim is marked `differs` just when a run that it cites did not fit, and then a finding records it.
fn divergence_unrecorded(study: &Study) -> Offences {
    let mut found = vec![];
    for claim in list(&study.claims) {
        let differs = claim["observed"] == "differs";
        if differs != list(&claim["sources"]).iter().any(|s| s["fits"] == false) {
            found.push(offence(claim, "its mark and its runs disagree on whether a run differed"));
        }
        if differs && !has_finding(study, &["run-differs"], str(&claim["id"])) {
            found.push(offence(claim, "a run differed, and no finding says so"));
        }
    }
    found
}

/// The study lists its limits and the failures that nothing handles. Its concurrency lists what is shared and what
/// serializes it, and gives a limit, which may be null for none.
fn missing_limit_or_list(study: &Study) -> Offences {
    let (model, concurrency) = (&study.model, &study.model["concurrency"]);
    let checks = [
        ("limits", filled(&study.intro["limits"])),
        ("unhandled.failures", model["unhandled"]["failures"].is_array()),
        ("concurrency.shared_resources", filled(&concurrency["shared_resources"])),
        ("concurrency.serialized_by", concurrency["serialized_by"].is_array()),
        ("concurrency.limit", concurrency.get("limit").is_some()),
    ];
    checks.into_iter().filter(|(_, ok)| !ok).map(|(id, _)| (id.to_owned(), "missing".to_owned())).collect()
}

/// Every claim is used: by the page above its list of claims, or by another part of the study.
fn unused_claim(study: &Study) -> Offences {
    let mut used: BTreeSet<&str> = elements(study).into_iter().flat_map(references).collect();
    used.extend(list(&study.findings).iter().flat_map(|f| strs(&f["subject"])));
    let text = study.page.as_deref().unwrap_or("").split("\n## Claims\n").next().unwrap_or("");
    let claims = list(&study.claims).iter();
    claims
        .filter(|c| !used.contains(str(&c["id"])) && !text.contains(&format!("](#{})", str(&c["id"]))))
        .map(|c| offence(c, "nothing uses it"))
        .collect()
}

/// Every link of the page to a place in it, or to a file of this repository, leads somewhere.
fn broken_link(study: &Study) -> Offences {
    let Some(page) = &study.page else { return vec![] };
    let mut places = BTreeSet::new();
    for line in page.lines() {
        if let Some(heading) = line.strip_prefix('#') {
            let heading = heading.trim_start_matches('#').trim().to_lowercase().replace(' ', "-");
            places.insert(heading.chars().filter(|c| c.is_alphanumeric() || "-_".contains(*c)).collect::<String>());
        }
        places.extend(line.split("<a id=\"").skip(1).filter_map(|rest| Some(rest.split_once('"')?.0.to_owned())));
    }
    let mut found = vec![];
    for (number, line) in page.lines().enumerate() {
        for link in without_code(line).split("](").skip(1).filter_map(|rest| Some(rest.split_once(')')?.0)) {
            let leads = match link.strip_prefix('#') {
                Some(place) => places.contains(place),
                None => link.contains("://") || study.dir.join(link.split('#').next().unwrap_or("")).exists(),
            };
            if !leads {
                found.push((format!("README.md:{}", number + 1), format!("{link} leads nowhere")));
            }
        }
    }
    found
}

/// The page's list of claims has each claim with the text, the sources and the quotes that `claims.json` gives it.
/// Texts are compared by their letters and digits, because the page adds links and leaves out comment signs.
fn page_differs(study: &Study) -> Offences {
    let Some(page) = &study.page else { return vec![] };
    let listed = page.split_once("\n## Claims\n").map_or("", |(_, rest)| rest);
    let mut blocks: BTreeMap<&str, &str> =
        listed.split("<a id=\"").skip(1).filter_map(|block| block.split_once('"')).collect();
    let (address, sha) = (str(&study.pin["repository_url"]).trim_end_matches(".git"), str(&study.pin["sha"]));
    let mut found = vec![];
    for claim in list(&study.claims) {
        let Some(block) = blocks.remove(str(&claim["id"])) else {
            found.push(offence(claim, "is not on the page"));
            continue;
        };
        // The text starts with a word in brackets that the page writes out.
        let text = str(&claim["text"]);
        let mut texts = vec![text.split_once("] ").map_or(text, |(_, text)| text)];
        let mut links = vec![];
        for source in list(&claim["sources"]) {
            let path = str(&source["path"]);
            if source["kind"] == "file" {
                let (start, end) = (&source["start_line"], &source["end_line"]);
                links.push(format!("]({address}/blob/{sha}/{path}?plain=1#L{start}-L{end})"));
                texts.push(str(&source["quote"]));
            } else {
                links.push(format!("[{}]({path})", str(&source["observation"])));
            }
        }
        let said = letters(block);
        let lost = texts.iter().filter(|text| !said.contains(&letters(text))).map(|text| text.to_string());
        let lost = lost.chain(links.iter().filter(|link| !block.contains(*link)).cloned());
        found.extend(lost.map(|text| offence(claim, format!("the page lacks {text:?}"))));
        let items = block.matches("\n- ").count();
        if items != links.len() {
            found.push(offence(claim, format!("{items} sources on the page and {} in claims.json", links.len())));
        }
    }
    found.extend(blocks.keys().map(|id| (id.to_string(), "is on the page and not in claims.json".to_owned())));
    found
}

fn offence(of: &Value, why: impl Into<String>) -> (String, String) {
    let name = ["id", "term", "name", "text"].into_iter().map(|key| str(&of[key])).find(|name| !name.is_empty());
    (name.unwrap_or("(no id)").to_owned(), why.into())
}

/// The citations of the source, each with the claim or the design choice that makes it.
pub fn file_sources(study: &Study) -> impl Iterator<Item = (&Value, &Value)> {
    let citing = list(&study.claims).iter().chain(list(&study.rationales));
    citing.flat_map(|c| list(&c["sources"]).iter().map(move |s| (c, s))).filter(|(_, s)| s["kind"] == "file")
}

fn has_finding(study: &Study, kinds: &[&str], id: &str) -> bool {
    list(&study.findings).iter().any(|f| kinds.contains(&str(&f["kind"])) && strs(&f["subject"]).contains(&id))
}

/// Everything outside `claims.json` that names claims.
fn elements(study: &Study) -> Vec<&Value> {
    let mut all = vec![];
    for part in [&study.model, &study.intro, &study.rationales] {
        objects(part, &mut |o| {
            if o.get("claims").is_some() {
                all.push(o);
            }
        });
    }
    all
}

/// Shows `see` every object in `value`, at any depth.
fn objects<'a>(value: &'a Value, see: &mut impl FnMut(&'a Value)) {
    match value {
        Value::Object(fields) => {
            see(value);
            fields.values().for_each(|v| objects(v, see));
        }
        Value::Array(items) => items.iter().for_each(|v| objects(v, see)),
        _ => {}
    }
}

/// The claims that an element and its parts name.
fn references(element: &Value) -> Vec<&str> {
    let mut all = vec![];
    objects(element, &mut |o| all.extend(["claims", "bound_absent_claims"].into_iter().flat_map(|k| strs(&o[k]))));
    all
}

/// What a value says in words, without the fields that hold ids or quotations.
fn words(value: &Value) -> String {
    const NOT_WORDS: [&str; 9] = [
        "id",
        "schema",
        "claims",
        "bound_absent_claims",
        "guard_counters",
        "changed_by",
        "at",
        "sources",
        "authors_say",
    ];
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(words).collect::<Vec<_>>().join("\n"),
        Value::Object(fields) => {
            let said = fields.iter().filter(|(key, _)| !NOT_WORDS.contains(&key.as_str()));
            said.map(|(_, v)| words(v)).collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    }
}

/// The numbers in a text, without what stands between thousands, a comma or, in code, `_`: 7, 13.7, 16000, 2.1.358.
/// 7.0 is 7. Digits inside a word, as in `t12`, are part of a name.
fn numbers(text: &str) -> BTreeSet<String> {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from.min(bytes.len())..].iter().take_while(|b| b.is_ascii_digit()).count();
    let mut found = BTreeSet::new();
    let mut at = 0;
    while at < bytes.len() {
        let length = digits(at);
        if length == 0 {
            at += 1;
            continue;
        }
        let in_word = at > 0 && (bytes[at - 1].is_ascii_alphabetic() || bytes[at - 1] == b'_');
        let mut number = text[at..at + length].to_owned();
        at += length;
        while at < bytes.len() {
            let more = digits(at + 1);
            match bytes[at] {
                b',' | b'_' if more == 3 => {}
                b'.' if more > 0 => number.push('.'),
                _ => break,
            }
            number += &text[at + 1..at + 1 + more];
            at += 1 + more;
        }
        if !in_word {
            let whole = number.strip_suffix(".0").filter(|n| !n.contains('.')).map(str::to_owned);
            found.insert(whole.unwrap_or(number));
        }
    }
    found
}

/// A line of Markdown without what stands between backticks.
fn without_code(line: &str) -> String {
    let mut kept = String::new();
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        kept += &rest[..start];
        let fence = rest[start..].chars().take_while(|c| *c == '`').count();
        let inside = &rest[start + fence..];
        match inside.find(&rest[start..start + fence]) {
            Some(end) => rest = &inside[end + fence..],
            None => rest = inside,
        }
    }
    kept + rest
}

/// Only the letters and digits of a text, without the targets of its links to claims.
fn letters(text: &str) -> String {
    let mut parts = text.split("](#");
    let mut kept = parts.next().unwrap_or("").to_owned();
    for part in parts {
        kept += part.split_once(')').map_or(part, |(_, after)| after);
    }
    kept.retain(char::is_alphanumeric);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::path::Path;

    /// A small study that breaks no rule, and the source it was read from.
    fn sound() -> Study {
        static WRITE: std::sync::Once = std::sync::Once::new();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/checker-tests");
        let (dir, sources) = (root.join("study"), root.join("sources"));
        WRITE.call_once(|| write(&dir, &sources.join("waiter")));
        Study::load(&dir, &sources).unwrap()
    }

    fn write(dir: &Path, tree: &Path) {
        fs::create_dir_all(dir.join("runs")).unwrap();
        fs::create_dir_all(tree).unwrap();
        fs::write(tree.join("wait.sh"), "# Waits at most\n# 16000 ms, because more is rude.\nsleep 16\n").unwrap();
        let file = json!({"kind": "file", "path": "wait.sh", "start_line": 1, "end_line": 2, "sha": "abc",
            "quote": "16000 ms, because more is rude."});
        let run = json!({"kind": "run", "path": "runs/one.json", "observation": "wait-1", "at": "noon", "fits": true});
        let files = json!({
            "pin.json": {"study_id": "waiting", "system": "waiter", "repository_url": "https://example.org/wait.git", "sha": "abc"},
            "claims.json": [
                {"id": "c1", "mark": "both", "observed": "part", "contradicts": [], "text": "[mechanism] It waits 16,000 ms.",
                    "sources": [file, run]},
                {"id": "c2", "mark": "read", "contradicts": [], "text": "[mechanism] Longer is rude: claim c1.",
                    "sources": [file]},
            ],
            "rationales.json": [{"id": "ra1", "title": "Short", "decision": "Wait briefly.", "alternatives": ["Wait long."],
                "tradeoff": "Some are missed.", "reversal_cost": "Low", "provenance": "stated",
                "authors_say": "Waits at most 16000 ms", "claims": ["c1"], "sources": [file]}],
            "findings.json": [{"id": "f1", "kind": "partly-run", "subject": ["t2"], "waiver": null}],
            "model.json": {
                "states": [{"id": "idle", "kind": "initial", "claims": ["c1"]}, {"id": "waiting", "kind": "waiting", "claims": ["c1"]},
                    {"id": "over", "kind": "final", "claims": ["c1"]}],
                "counters": [{"id": "tries", "start": 0, "changed_by": ["t1"], "claims": ["c1"]}],
                "transitions": [
                    {"id": "t1", "from": "idle", "to": "waiting", "trigger": "a call", "guard": "few tries", "guard_evaluated_by": "code",
                        "guard_counters": ["tries"], "retry": {"bound": "16000 ms", "claims": ["c1"]}, "claims": ["c1"]},
                    {"id": "t2", "from": "waiting", "to": "over", "trigger": "time passes", "guard": null, "guard_counters": [],
                        "retry": null, "claims": ["c2"]},
                ],
                "touchpoints": [{"id": "h1", "at": "waiting", "claims": ["c1"]}],
                "unhandled": {"failures": [], "claims": ["c1"]},
                "concurrency": {"shared_resources": ["the clock"], "serialized_by": [], "limit": null, "claims": ["c1"]},
            },
            "intro.json": {"limits": ["Little was run."], "glossary": [{"term": "wait", "definition": "Do nothing.", "claims": ["c1"]}]},
            "runs/one.json": {"waiter": "abc", "observations": [{"id": "wait-1", "at": "noon", "fits": true, "claims": ["c1"],
                "what": "It waited.", "evidence": []}]},
        });
        for (name, content) in files.as_object().unwrap() {
            fs::write(dir.join(name), content.to_string()).unwrap();
        }
        let link =
            "[wait.sh:1-2](https://example.org/wait/blob/abc/wait.sh?plain=1#L1-L2) `16000 ms, because more is rude.`";
        let page = format!(
            "# Waiting\n\nIt waits [[c1]](#c1), see [the list](#claims).\n\n## Claims\n\n\
             <a id=\"c1\"></a>**c1** (code). It waits 16,000 ms.\n\n- {link}\n- [wait-1](runs/one.json): It waited.\n\n\
             <a id=\"c2\"></a>**c2** (code). Longer is rude: claim [[c1]](#c1).\n\n- {link}\n"
        );
        fs::write(dir.join("README.md"), page).unwrap();
    }

    fn broken(study: &Study) -> Vec<&'static str> {
        ALL.iter().filter(|(_, find)| !find(study).is_empty()).map(|(rule, _)| *rule).collect()
    }

    fn on_page(study: &mut Study, from: &str, to: &str) {
        let page = study.page.take().unwrap();
        assert!(page.contains(from));
        study.page = Some(page.replace(from, to));
    }

    #[test]
    fn a_sound_study_breaks_no_rule() {
        assert_eq!(broken(&sound()), [""; 0]);
    }

    #[test]
    fn each_rule_finds_its_own_fault() {
        type Fault = fn(&mut Study);
        let faults: [(&str, Fault); 31] = [
            ("uncited-claim", |s| s.claims[1]["mark"] = json!("guessed")),
            ("wrong-sha", |s| s.rationales[0]["sources"][0]["sha"] = json!("abd")),
            ("wrong-sha", |s| s.runs.get_mut("runs/one.json").unwrap()["waiter"] = json!("abd")),
            ("bad-citation", |s| s.claims[0]["sources"][1]["at"] = json!("midnight")),
            ("bad-citation", |s| {
                s.runs.get_mut("runs/one.json").unwrap()["observations"][0]["claims"] = json!(["c1", "c2"]);
            }),
            ("quote-mismatch", |s| s.rationales[0]["sources"][0]["quote"] = json!("16000 ms, because less is rude.")),
            ("stated-without-source", |s| s.rationales[0]["authors_say"] = json!("It is rude to wait")),
            ("inferred-shown-as-stated", |s| s.rationales[0]["provenance"] = json!("inferred")),
            ("incomplete-card", |s| s.rationales[0]["tradeoff"] = json!("")),
            ("incomplete-card", |s| s.rationales[0]["title"] = json!(null)),
            ("unsupported-number", |s| s.intro["glossary"][0]["definition"] = json!("Do nothing for 16 s.")),
            ("unsupported-number", |s| s.rationales[0]["tradeoff"] = json!("5 are missed.")),
            ("uncited-element", |s| s.model["states"][2]["claims"] = json!([])),
            ("uncited-element", |s| s.intro["glossary"][0]["claims"] = json!(null)),
            ("unreachable-state", |s| s.model["states"][0]["kind"] = json!("active")),
            ("dead-end", |s| s.model["states"][2]["kind"] = json!("active")),
            ("dangling-target", |s| s.model["touchpoints"][0]["at"] = json!("nowhere")),
            ("dangling-target", |s| s.findings[0]["subject"] = json!(["t2", "t3"])),
            ("dangling-target", |s| s.model["touchpoints"][0]["id"] = json!("t1")),
            ("missing-guard", |s| s.model["transitions"][0]["guard_evaluated_by"] = json!(null)),
            ("missing-guard", |s| {
                let mut twin = s.model["transitions"][1].clone();
                (twin["id"], twin["claims"]) = (json!("t3"), json!(["c1"]));
                s.model["transitions"].as_array_mut().unwrap().push(twin);
            }),
            ("undeclared-counter", |s| s.model["counters"] = json!([])),
            ("unbounded-retry", |s| s.model["transitions"][1]["retry"] = json!({"claims": ["c2"]})),
            ("unexercised-path", |s| s.findings = json!([])),
            ("divergence-unrecorded", |s| s.claims[0]["observed"] = json!("differs")),
            ("missing-limit-or-list", |s| s.intro["limits"] = json!([])),
            ("unused-claim", |s| s.model["transitions"][1]["claims"] = json!(["c1"])),
            ("broken-link", |s| on_page(s, "(#claims)", "(#claim)")),
            ("broken-link", |s| on_page(s, "(#claims)", "(../nowhere.md)")),
            ("page-differs", |s| on_page(s, "It waits 16,000 ms.", "It waits 15,000 ms.")),
            ("page-differs", |s| on_page(s, "- [wait-1]", "- [wait-2]")),
        ];
        for (rule, fault) in faults {
            let mut study = sound();
            fault(&mut study);
            assert_eq!(broken(&study), [rule]);
        }
        let covered: BTreeSet<&str> = faults.iter().map(|(rule, _)| *rule).collect();
        assert_eq!(covered, ALL.iter().map(|(rule, _)| *rule).collect());
    }

    #[test]
    fn a_citation_outside_the_source_or_its_lines_is_bad() {
        for (key, value) in [("path", json!("../study/pin.json")), ("path", json!("no.sh")), ("end_line", json!(4))] {
            let mut study = sound();
            study.claims[1]["sources"][0][key] = value;
            assert!(broken(&study).contains(&"bad-citation"));
        }
    }

    #[test]
    fn a_number_is_read_whole() {
        let found = numbers("t12 waits 16,000 ms, 64_000 ms, then 1,12p; 2.1.358, 13.7KB, lines 4-7, 2.0, 7.05.");
        assert_eq!(
            found,
            ["1", "12", "13.7", "16000", "64000", "2.1.358", "4", "7", "2", "7.05"].map(String::from).into()
        );
    }
}
