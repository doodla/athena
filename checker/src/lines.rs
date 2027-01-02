//! The lines of the source that a study cites, with a few around them.

use std::collections::BTreeMap;
use std::fs;

use anyhow::{Context, Result};
use serde::Serialize;

use crate::rules::file_sources;
use crate::study::{Study, str};

/// How many lines before and after a cited passage are kept.
const AROUND: usize = 3;

#[derive(Serialize)]
pub struct Lines {
    schema: &'static str,
    study_id: String,
    sha: String,
    /// The lines are copied from the source, so its licence comes with them.
    licence: Option<String>,
    /// The text of each line by its number, by the path of its file.
    files: BTreeMap<String, BTreeMap<usize, String>>,
}

pub fn cited(study: &Study) -> Result<Lines> {
    let mut files: BTreeMap<String, BTreeMap<usize, String>> = BTreeMap::new();
    for (_, source) in file_sources(study) {
        // What is wrong with a citation is for the rules to say.
        if study.cited_lines(source).is_err() {
            continue;
        }
        let path = str(&source["path"]);
        let bytes = fs::read(study.tree.join(path)).with_context(|| path.to_owned())?;
        let line = |key: &str| source[key].as_u64().unwrap_or(0) as usize;
        let (first, last) = (line("start_line").saturating_sub(AROUND).max(1), line("end_line") + AROUND);
        let text = String::from_utf8_lossy(&bytes);
        let lines = text.lines().enumerate().map(|(n, text)| (n + 1, text.to_owned()));
        files.entry(path.to_owned()).or_default().extend(lines.skip(first - 1).take(last + 1 - first));
    }
    let licence = fs::read_to_string(study.tree.join("LICENSE")).ok();
    Ok(Lines {
        schema: "study.lines/1",
        study_id: study.id().to_owned(),
        sha: str(&study.pin["sha"]).to_owned(),
        licence,
        files,
    })
}
