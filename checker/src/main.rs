//! Checks studies by the rules in [`rules`] and writes each study's `validation.json`. Beside it goes `lines.json`, the
//! source lines that the study cites, so that they can be shown where the source is not at hand.
//!
//! `checker <sources> <study> ...`, where the directory `sources` holds each studied system under its name, at the commit
//! that `pin.json` names.

mod lines;
mod rules;
mod study;

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};
use serde::Serialize;

use study::Study;

#[derive(Serialize)]
struct Validation {
    schema: &'static str,
    study_id: String,
    results: Vec<Outcome>,
}

#[derive(Serialize)]
struct Outcome {
    rule: &'static str,
    pass: bool,
    offending: Vec<String>,
    waived: Vec<String>,
}

fn main() -> Result<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [sources, studies @ ..] = args.as_slice() else { bail!("usage: checker <sources> <study> ...") };
    if studies.is_empty() || !Path::new(sources).is_dir() {
        bail!("usage: checker <sources> <study> ... (the sources must be a directory)");
    }
    let mut all_pass = true;
    for dir in studies {
        let study = Study::load(Path::new(dir), Path::new(sources))?;
        let validation = validate(&study);
        fs::write(Path::new(dir).join("lines.json"), text(&lines::cited(&study)?)?)?;
        fs::write(Path::new(dir).join("validation.json"), text(&validation)?)?;
        let failed: Vec<_> = validation.results.iter().filter(|r| !r.pass).collect();
        eprintln!("{dir}: {} of {} rules pass", validation.results.len() - failed.len(), validation.results.len());
        for result in &failed {
            for offence in &result.offending {
                eprintln!("  {}: {offence}", result.rule);
            }
        }
        all_pass &= failed.is_empty();
    }
    Ok(if all_pass { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn validate(study: &Study) -> Validation {
    let results = rules::ALL.iter().map(|&(rule, find)| {
        let (waived, offending): (Vec<_>, Vec<_>) = find(study).into_iter().partition(|(id, _)| study.waives(rule, id));
        let say = |offences: Vec<(String, String)>| offences.into_iter().map(|(id, why)| format!("{id}: {why}"));
        Outcome { rule, pass: offending.is_empty(), offending: say(offending).collect(), waived: say(waived).collect() }
    });
    Validation { schema: "study.validation/1", study_id: study.id().to_owned(), results: results.collect() }
}

fn text(file: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(file)? + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// The rules that open the studied source. A machine without it, such as GitHub's, cannot repeat them.
    const NEED_SOURCE: [&str; 4] = ["bad-citation", "quote-mismatch", "stated-without-source", "unsupported-number"];

    /// Set STUDY_SOURCES to the directory of sources to repeat every rule.
    #[test]
    fn the_committed_validations_are_what_the_checker_writes() {
        let sources = std::env::var("STUDY_SOURCES").ok();
        let studies = Path::new(env!("CARGO_MANIFEST_DIR")).join("../studies");
        let mut seen = 0;
        for entry in fs::read_dir(studies).unwrap() {
            let dir = entry.unwrap().path();
            if !dir.is_dir() || dir.file_name().unwrap().to_string_lossy().starts_with('.') {
                continue;
            }
            seen += 1;
            let study = Study::load(&dir, Path::new(sources.as_deref().unwrap_or("/no sources here"))).unwrap();
            let now: Value = serde_json::from_str(&text(&validate(&study)).unwrap()).unwrap();
            let kept: Value = serde_json::from_slice(&fs::read(dir.join("validation.json")).unwrap()).unwrap();
            let results = |v: &Value| v["results"].as_array().unwrap().clone();
            assert_eq!(results(&now).len(), results(&kept).len(), "{}", dir.display());
            for (now, kept) in results(&now).iter().zip(&results(&kept)) {
                assert_eq!(now["rule"], kept["rule"], "{}", dir.display());
                if sources.is_some() || !NEED_SOURCE.contains(&now["rule"].as_str().unwrap()) {
                    assert_eq!(now, kept, "{}", dir.display());
                }
                assert_eq!(kept["pass"], true, "{}: {kept}", dir.display());
            }
        }
        assert!(seen > 0);
    }

    /// Without the source this still shows that the kept lines hold every quote.
    #[test]
    fn the_committed_lines_are_the_cited_ones() {
        let sources = std::env::var("STUDY_SOURCES").ok();
        let studies = Path::new(env!("CARGO_MANIFEST_DIR")).join("../studies");
        for entry in fs::read_dir(studies).unwrap() {
            let dir = entry.unwrap().path();
            if !dir.join("claims.json").is_file() {
                continue;
            }
            let study = Study::load(&dir, Path::new(sources.as_deref().unwrap_or("/no sources here"))).unwrap();
            let kept = fs::read_to_string(dir.join("lines.json")).unwrap();
            if sources.is_some() {
                assert!(kept == text(&lines::cited(&study).unwrap()).unwrap(), "{}: run the checker", dir.display());
            }
            let kept: Value = serde_json::from_str(&kept).unwrap();
            for (of, cited) in rules::file_sources(&study) {
                let line = |n: u64| kept["files"][study::str(&cited["path"])][n.to_string()].as_str();
                let (start, end) = (cited["start_line"].as_u64().unwrap(), cited["end_line"].as_u64().unwrap());
                let text: Option<Vec<&str>> = (start..=end).map(line).collect();
                let held = text.is_some_and(|t| t.join("\n").contains(study::str(&cited["quote"])));
                assert!(held, "{} {}: {cited}", dir.display(), of["id"]);
            }
        }
    }
}
