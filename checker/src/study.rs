//! A study as its files hold it, and the source it was read from.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

pub struct Study {
    pub pin: Value,
    pub claims: Value,
    pub rationales: Value,
    pub findings: Value,
    pub model: Value,
    pub intro: Value,
    /// Run records by their path from the study: its own, and those of other studies that it cites.
    pub runs: BTreeMap<String, Value>,
    /// README.md. One study has none.
    pub page: Option<String>,
    pub dir: PathBuf,
    pub tree: PathBuf,
}

impl Study {
    /// The source is the directory in `sources` with the name of the studied system.
    pub fn load(dir: &Path, sources: &Path) -> Result<Study> {
        let read = |name: &str| -> Result<Value> {
            let path = dir.join(name);
            let bytes = fs::read(&path).with_context(|| path.display().to_string())?;
            serde_json::from_slice(&bytes).with_context(|| path.display().to_string())
        };
        let claims = read("claims.json")?;
        let mut paths = vec![];
        for entry in fs::read_dir(dir.join("runs"))? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if name.ends_with(".json") {
                paths.push(format!("runs/{name}"));
            }
        }
        let cited = list(&claims).iter().flat_map(|c| list(&c["sources"])).filter(|s| s["kind"] == "run");
        paths.extend(cited.map(|s| str(&s["path"]).to_owned()).filter(|p| dir.join(p).is_file()));
        let page = dir.join("README.md");
        let pin = read("pin.json")?;
        Ok(Study {
            rationales: read("rationales.json")?,
            findings: read("findings.json")?,
            model: read("model.json")?,
            intro: read("intro.json")?,
            runs: paths.into_iter().map(|p| Ok((p.clone(), read(&p)?))).collect::<Result<_>>()?,
            page: page.exists().then(|| fs::read_to_string(page)).transpose()?,
            claims,
            dir: dir.to_owned(),
            tree: sources.join(str(&pin["system"])),
            pin,
        })
    }

    pub fn id(&self) -> &str {
        str(&self.pin["study_id"])
    }

    /// A finding waives a rule for its subjects when its kind is the rule's name and its waiver gives the reason.
    pub fn waives(&self, rule: &str, id: &str) -> bool {
        list(&self.findings)
            .iter()
            .any(|f| f["kind"] == rule && filled(&f["waiver"]) && strs(&f["subject"]).contains(&id))
    }

    /// The lines a file source cites, or what is wrong with the citation.
    pub fn cited_lines(&self, source: &Value) -> Result<String, String> {
        let path = Path::new(str(&source["path"]));
        if !path.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(format!("{} is not a path in the source", path.display()));
        }
        let bytes = fs::read(self.tree.join(path)).map_err(|e| format!("{}: {e}", path.display()))?;
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.lines().collect();
        let line = |key: &str| source[key].as_u64().unwrap_or(0) as usize;
        let (start, end) = (line("start_line"), line("end_line"));
        match lines.get(start.wrapping_sub(1)..end) {
            Some(cited) if !cited.is_empty() => Ok(cited.join("\n")),
            _ => Err(format!("{} has no lines {start} to {end}", path.display())),
        }
    }

    pub fn observation(&self, source: &Value) -> Option<&Value> {
        list(&self.runs.get(str(&source["path"]))?["observations"]).iter().find(|o| o["id"] == source["observation"])
    }
}

/// The elements of a list; none if there is no list.
pub fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

pub fn str(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

pub fn strs(value: &Value) -> Vec<&str> {
    list(value).iter().map(str).collect()
}

/// Says something: neither absent nor empty.
pub fn filled(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(items) => !items.is_empty() && items.iter().all(filled),
        _ => true,
    }
}
