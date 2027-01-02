//! Finds what a prompt points at and looks whether it is there.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use regex::Regex;

/// The studied source, with what prompts can point at.
pub struct Tree {
    pub root: PathBuf,
    /// Every file by its path from the root.
    files: BTreeMap<String, String>,
    skills: BTreeSet<String>,
}

/// Something that a prompt names and that is not in the source.
#[derive(Debug, PartialEq)]
pub struct Lost {
    pub kind: &'static str,
    pub name: String,
}

impl Tree {
    pub fn load(root: &Path) -> Result<Tree> {
        let mut files = BTreeMap::new();
        walk(root, root, &mut files)?;
        let skill = |path: &String| path.strip_prefix(".agents/skills/")?.strip_suffix("/SKILL.md").map(str::to_owned);
        let skills = files.keys().filter_map(skill).collect();
        Ok(Tree { root: root.to_owned(), files, skills })
    }

    pub fn text(&self, path: &str) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }

    pub fn paths(&self) -> impl Iterator<Item = &String> {
        self.files.keys()
    }

    pub fn skills(&self) -> &BTreeSet<String> {
        &self.skills
    }

    fn has(&self, path: &str) -> bool {
        let path = path.trim_end_matches('/');
        self.files.contains_key(path) || self.root.join(path).exists()
    }

    /// Whether something other than a document names it.
    fn in_code(&self, word: &str) -> bool {
        self.files.iter().any(|(path, text)| !path.ends_with(".md") && text.contains(word))
    }

    /// Whether a script, or one that it names, knows an option.
    fn knows(&self, script: &str, option: &str) -> bool {
        let Some(text) = self.text(script) else { return false };
        let other = Regex::new(r"fm-[a-z0-9-]+\.(?:sh|mjs|py)").expect("a pattern");
        text.contains(option)
            || other
                .find_iter(text)
                .any(|m| self.text(&format!("bin/{}", m.as_str())).is_some_and(|t| t.contains(option)))
    }

    /// The headings of a document as the ends of links to them.
    fn anchors(&self, path: &str) -> BTreeSet<String> {
        let headings = self.text(path).unwrap_or("").lines().filter(|l| l.starts_with('#'));
        let anchor = |line: &str| -> String {
            let title = line.trim_start_matches('#').trim().to_lowercase().replace(' ', "-");
            title.chars().filter(|c| c.is_alphanumeric() || "-_".contains(*c)).collect()
        };
        headings.map(anchor).collect()
    }
}

fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<String, String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let kind = fs::symlink_metadata(&path)?;
        if kind.is_dir() && !path.ends_with(".git") {
            walk(root, &path, files)?;
        } else if kind.is_file() {
            let name = path.strip_prefix(root)?.to_string_lossy().into_owned();
            files.insert(name, String::from_utf8_lossy(&fs::read(&path)?).into_owned());
        }
    }
    Ok(())
}

/// What the text at `path` names, by kind: how many names, and those that lead nowhere. The path matters for links, which
/// start from it. Names with a blank to fill in, such as `<id>`, are passed over.
pub fn check(tree: &Tree, path: &str, text: &str) -> (BTreeMap<&'static str, usize>, Vec<Lost>) {
    let mut named: BTreeMap<&'static str, BTreeSet<(String, bool)>> = BTreeMap::new();
    let mut name = |kind, name: &str, there: bool| {
        named.entry(kind).or_default().insert((name.to_owned(), there));
    };
    let find = |pattern: &str| Regex::new(pattern).expect("a pattern");

    let folders =
        r"(?:\.agents|\.claude|\.codex|\.cursor|\.github|\.grok|\.omp|\.opencode|\.pi|bin|docs|skills|tests)/";
    for found in find(&format!(r"(?:^|[^\w./~>-])(?:/fm/)?({folders}[\w./*-]*[\w*])")).captures_iter(text) {
        let whole = found.get(1).expect("a path");
        let open = text[whole.end()..].starts_with(['<', '{', '$']);
        if !open && !whole.as_str().contains('*') {
            name("file", whole.as_str(), tree.has(whole.as_str()));
        }
    }
    for found in find(r"\]\(([^)\s]+)\)").captures_iter(text) {
        let target = &found[1];
        if target.contains("://") {
            continue;
        }
        let (file, anchor) = target.split_once('#').unwrap_or((target, ""));
        let file = if file.is_empty() { path.to_owned() } else { beside(path, file) };
        let there = tree.has(&file) && (anchor.is_empty() || tree.anchors(&file).contains(anchor));
        name("link", target, there);
    }
    for found in find(r"`((?:\.\./)+[\w./-]+)`").captures_iter(text) {
        // From the file itself, or from the folder of its skill.
        let skill: String = path.split_inclusive('/').take(3).collect();
        let there = tree.has(&beside(path, &found[1])) || tree.has(&beside(&skill, &found[1]));
        name("path from here", &found[1], there);
    }
    for sentence in crate::text::sentences(text).iter().map(|s| &s.text) {
        if path == "AGENTS.md" || sentence.contains("AGENTS.md") {
            for found in find(r"\b[Ss]ection (\d+)").captures_iter(sentence) {
                let heading = format!("\n## {}. ", &found[1]);
                name("section of AGENTS.md", &found[1], tree.text("AGENTS.md").unwrap_or("").contains(&heading));
            }
        }
        for found in find(r"\b[Ll]oad (?:the )?`/?([a-z][a-z-]+)`|`/?([a-z][a-z-]+)` skill\b").captures_iter(sentence) {
            let skill = found.get(1).or(found.get(2)).expect("a skill").as_str();
            name("skill", skill, tree.skills.contains(skill));
        }
    }
    for found in find(r#"`?(docs/[\w./-]+\.md)`?(?:\]\([^)]*\))? "([^"]+)""#).captures_iter(text) {
        let mut titles = tree.text(&found[1]).unwrap_or("").lines().filter(|l| l.starts_with('#'));
        let wanted = found[2].trim_end_matches(['.', ',']);
        // A heading may go on with the name of a file: `## Calm preference (config/calm)`.
        let there = titles.any(|l| {
            l.trim_start_matches('#').trim().strip_prefix(wanted).is_some_and(|r| r.is_empty() || r.starts_with(" ("))
        });
        name("heading", &format!("{} \"{}\"", &found[1], &found[2]), there);
    }
    for span in find(r"`([^`\n]+)`").captures_iter(text) {
        let Some(script) = find(r"bin/fm-[a-z0-9-]+\.(?:sh|py|mjs)").find(&span[1]) else { continue };
        for option in find(r"(?:^|[\s\[|])(--[a-z][a-z-]+)").captures_iter(&span[1][script.end()..]) {
            let whole = format!("{} {}", script.as_str(), &option[1]);
            name("option", &whole, tree.knows(script.as_str(), &option[1]));
        }
    }
    for (kind, pattern) in [
        ("function", r"\bfm_[a-z0-9_]+\b"),
        ("variable", r"\bFM_[A-Z0-9_]+[A-Z0-9]\b"),
        ("setting", r"\bconfig/[a-z][a-z0-9-]+(?:\.[a-z]+)?"),
    ] {
        for found in find(pattern).find_iter(text) {
            let open = text[found.end()..].starts_with(['<', '{', '*', '_']);
            if !open {
                let bare = found.as_str().strip_prefix("config/");
                let described =
                    || bare.is_some() && tree.text("docs/configuration.md").is_some_and(|t| t.contains(found.as_str()));
                name(kind, found.as_str(), tree.in_code(found.as_str()) || described());
            }
        }
    }

    let count = named.iter().map(|(kind, names)| (*kind, names.len())).collect();
    let lost = named.into_iter().flat_map(|(kind, names)| {
        names.into_iter().filter(|(_, there)| !there).map(move |(name, _)| Lost { kind, name })
    });
    (count, lost.collect())
}

/// A path that is given from the folder of another one.
fn beside(path: &str, target: &str) -> String {
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            ".." => drop(parts.pop()),
            "." => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_gone_is_found() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/promptmap-tests/tree");
        for (path, text) in [
            ("AGENTS.md", "# A\n\n## 1. First\n"),
            ("bin/fm-go.sh", "case $1 in --fast) fm_go ;; esac; echo $FM_GO config/go; . fm-more.sh\n"),
            ("bin/fm-more.sh", "--slow\n"),
            ("docs/a.md", "# Title one (config/go)\n"),
            (".agents/skills/rest/SKILL.md", "Rest.\n"),
        ] {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let tree = Tree::load(&root).unwrap();
        let sound = "See section 1, `bin/fm-go.sh <id> --fast --slow`, `docs/a.md` \"Title one\", [a](docs/a.md#title-one-configgo). \
                     Load `rest`. `fm_go` reads `FM_GO` and `config/go`; `bin/<name>.sh` is open, `../docs/a.md`.";
        let (named, lost) = check(&tree, "AGENTS.md", sound);
        assert_eq!(lost, []);
        assert_eq!(named.len(), 10);
        let broken = "See section 2, `bin/fm-gone.sh`, `bin/fm-go.sh --far`, `docs/a.md` \"Title two\", [a](docs/a.md#two). \
                      Load `work`. `fm_gone` reads `FM_GONE` and `config/gone`, `../docs/b.md`.";
        let (named, lost) = check(&tree, "AGENTS.md", broken);
        assert_eq!(lost.len(), 10);
        assert_eq!(lost.iter().map(|l| l.kind).collect::<BTreeSet<_>>(), named.into_keys().collect());
    }
}
