//! Writes the lists that the study gives as pages that a person can read.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::refs::Tree;
use crate::{list, marks, observation, str, strs};

/// Where the studied source can be read.
pub struct Source {
    address: String,
}

impl Source {
    pub fn new(pin: &Value) -> Source {
        let repository = str(&pin["repository_url"]).trim_end_matches(".git");
        Source { address: format!("{repository}/blob/{}", str(&pin["sha"])) }
    }

    /// A link to lines of a file.
    pub fn link(&self, path: &str, start: &Value, end: &Value) -> String {
        format!("[{path}:{start}]({}/{path}?plain=1#L{start}-L{end})", self.address)
    }

    pub fn links(&self, sources: &Value) -> String {
        let links = list(sources).iter().map(|s| self.link(str(&s["path"]), &s["start_line"], &s["end_line"]));
        links.collect::<Vec<_>>().join(", ")
    }
}

/// Every text that reaches a model, by group.
pub fn surfaces(given: &Value, source: &Source) -> String {
    let all = list(&given["surfaces"]);
    let mut page = String::from(
        "# Every text that reaches a model\n\nWritten by `promptmap` from [surfaces.json](surfaces.json). The [study](README.md) \
         says how the list was made.\n",
    );
    let mut groups: Vec<&str> = vec![];
    all.iter().map(|s| str(&s["group"])).for_each(|g| {
        if !groups.contains(&g) {
            groups.push(g);
        }
    });
    for group in groups {
        page += &format!(
            "\n## {}\n\n| Text | Who sees it | When and how | Where |\n| --- | --- | --- | --- |\n",
            marks::capital(group)
        );
        for surface in all.iter().filter(|s| s["group"] == group) {
            let cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");
            let harness = match strs(&surface["harness"]).join(", ") {
                tools if tools.is_empty() || tools == "all" => String::new(),
                tools => format!(" ({tools})"),
            };
            page += &format!(
                "| {} | {}{harness} | {} | {} |\n",
                worded(&cell(str(&surface["title"])), surface),
                strs(&surface["roles"]).join(", "),
                ["when", "how", "composed"].map(|key| stopped(&cell(str(&surface[key])))).join(" ").trim_end(),
                source.links(&surface["sources"])
            );
        }
    }
    page
}

/// The title, and links to the wording if the study has it.
fn worded(title: &str, surface: &Value) -> String {
    let links = ["rendered", "seen"].iter().flat_map(|key| strs(&surface[*key]).into_iter().map(move |n| (key, n)));
    let links = links
        .map(|(key, name)| format!("[{}](prompts/{name}.md)", if *key == "seen" { "an example" } else { "the text" }));
    [title.to_owned()].into_iter().chain(links).collect::<Vec<_>>().join(", ")
}

/// A text that ends as a sentence does.
fn stopped(text: &str) -> String {
    let end = if text.is_empty() || text.ends_with(['.', ':', '!', '?', '`']) { "" } else { "." };
    format!("{text}{end}")
}

const KINDS: [(&str, &str); 7] = [
    ("contradiction", "Two texts, or a text and the code, ask for opposite things"),
    ("untrue", "A text says something that the code does not do"),
    ("dead", "A text points at something that its reader does not have"),
    ("ambiguous", "A text leaves open what to do"),
    ("repeated", "The same thing stands in several places"),
    ("bloat", "A text is longer than its reader needs"),
    ("precedence", "What wins, where a text says so"),
];

/// What is wrong with the list of faults itself: an unknown word, or a quote that is not where the entry says.
pub fn unsound(faults: &Value, tree: &Tree) -> Vec<String> {
    let mut ids = BTreeSet::new();
    let sound = |f: &&Value| {
        KINDS.iter().any(|(kind, _)| f["kind"] == *kind)
            && ["major", "minor"].contains(&str(&f["severity"]))
            && !list(&f["sources"]).is_empty()
            && list(&f["sources"]).iter().all(|s| marks::stands(s, tree))
    };
    let bad = list(faults).iter().filter(|f| !ids.insert(str(&f["id"])) || !sound(f));
    bad.map(|f| format!("faults.json: the entry does not hold together: {f}")).collect()
}

pub fn count(faults: &Value) -> Value {
    let row = |name: &str, fits: &dyn Fn(&Value) -> bool| {
        let of = list(faults).iter().filter(|f| fits(f));
        let major = of.clone().filter(|f| f["severity"] == "major").count();
        format!("{name}: {}, {major} of them major", of.count())
    };
    let mut rows = vec![row("faults", &|f| f["kind"] != "precedence")];
    rows.extend(KINDS.iter().map(|(kind, _)| row(kind, &|f| f["kind"] == *kind)));
    observation(
        "faults-1",
        "Readers looked for faults in the texts, and other readers tried to refute each one. What was left was counted by kind.",
        rows,
    )
}

pub fn faults(faults: &Value, source: &Source) -> String {
    let mut page = String::from(
        "# Faults in the prompts, one by one\n\nWritten by `promptmap` from [faults.json](faults.json). The [study](README.md) says how \
         they were found and checked, and which matter most. **Major** means that a model which reads in good faith could do harm, \
         stop, or leave a decision unnoticed.\n",
    );
    for (kind, title) in KINDS {
        page += &format!("\n## {title}\n");
        let of = |severity: &'static str| {
            list(faults).iter().filter(move |f| f["kind"] == kind && f["severity"] == severity)
        };
        for fault in of("major").chain(of("minor")) {
            let (id, severity) = (str(&fault["id"]), str(&fault["severity"]));
            let weight = if kind == "precedence" { String::new() } else { format!(" *({severity})*") };
            page += &format!("\n<a id=\"{id}\"></a>**{id}** {}{weight}\n\n", str(&fault["title"]));
            for (key, label) in [("situation", "When"), ("defence", "In its defence"), ("settled_by", "Settled by")] {
                if !str(&fault[key]).is_empty() && kind != "precedence" {
                    page += &format!("- {label}: {}\n", str(&fault[key]));
                }
            }
            page += &format!(
                "- Seen by: {}\n- Where: {}\n",
                strs(&fault["roles"]).join(", "),
                source.links(&fault["sources"])
            );
        }
    }
    page
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_fault_is_shown_with_its_lines() {
        let source = Source::new(&json!({"repository_url": "https://example.org/a.git", "sha": "abc"}));
        let fault = json!([{"id": "f1", "kind": "dead", "severity": "major", "title": "A is gone.", "roles": ["worker"],
            "situation": "Always.", "settled_by": null, "sources": [{"path": "a.md", "start_line": 1, "end_line": 2, "quote": "x"}]}]);
        let page = faults(&fault, &source);
        assert!(page.contains("**f1** A is gone. *(major)*\n\n- When: Always.\n- Seen by: worker\n"), "{page}");
        assert!(page.contains("[a.md:1](https://example.org/a/blob/abc/a.md?plain=1#L1-L2)"), "{page}");
    }
}
