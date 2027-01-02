//! The site as a reader gets it: it holds together, and it follows the data.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use site::Files;

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn made() -> Files {
    site::build(&here("../studies"), &here("content/journey.json")).unwrap()
}

/// The values of an attribute in a page.
fn values<'a>(page: &'a str, attribute: &str) -> Vec<&'a str> {
    let start = format!(" {attribute}=\"");
    page.split(&start)
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect()
}

#[test]
fn every_link_and_every_evidence_mark_leads_somewhere() {
    let files = made();
    let ids: std::collections::BTreeMap<&str, BTreeSet<&str>> = files
        .iter()
        .map(|(path, page)| (path.as_str(), values(page, "id").into_iter().collect()))
        .collect();
    for (path, page) in files.iter().filter(|(p, _)| p.ends_with(".html")) {
        assert_eq!(
            values(page, "id").len(),
            ids[path.as_str()].len(),
            "{path} uses an id twice"
        );
        for target in values(page, "popovertarget") {
            assert!(
                ids[path.as_str()].contains(target),
                "{path}: no sheet {target}"
            );
        }
        for link in values(page, "href")
            .into_iter()
            .filter(|l| !l.contains("://") && !l.starts_with("data:"))
        {
            let (to, place) = link.split_once('#').unwrap_or((link, ""));
            let mut parts: Vec<&str> = path.split('/').collect();
            if !to.is_empty() {
                parts.pop();
                for part in to.split('/') {
                    if part == ".." {
                        parts.pop();
                    } else {
                        parts.push(part)
                    }
                }
            }
            let to = parts.join("/");
            let there = ids
                .get(to.as_str())
                .unwrap_or_else(|| panic!("{path}: {link} leads nowhere"));
            assert!(
                place.is_empty() || there.contains(place),
                "{path}: {link} names no place"
            );
        }
    }
}

#[test]
fn a_claim_shows_its_source_lines() {
    let files = made();
    for (path, page) in files
        .iter()
        .filter(|(p, _)| p.contains("/c") && !p.ends_with("claims.html"))
    {
        if page.contains("In the source") {
            assert!(
                page.contains("<li class=\"cited\"") && page.contains("<mark>"),
                "{path}"
            );
        } else {
            assert!(page.contains("Seen in a run"), "{path} shows no evidence");
        }
    }
}

/// A study of another system, with no more than the files that the checker asks for, is listed and gets its pages.
#[test]
fn a_new_study_appears_by_being_there() {
    let home = tempfile::tempdir().unwrap();
    let studies = home.path().join("studies");
    for entry in fs::read_dir(here("../studies")).unwrap() {
        copy(&entry.unwrap().path(), &studies);
    }
    let new = studies.join("other-system-naps");
    fs::create_dir_all(&new).unwrap();
    let from = studies.join("firstmate-verification");
    let pin = fs::read_to_string(from.join("pin.json")).unwrap();
    let pin = pin
        .replace("firstmate-verification", "other-system-naps")
        .replace("\"firstmate\"", "\"other system\"");
    fs::write(new.join("pin.json"), pin).unwrap();
    fs::write(
        new.join("intro.json"),
        r#"{"what_is": {"text": "It naps.", "claims": ["c1"]}}"#,
    )
    .unwrap();
    fs::write(
        new.join("model.json"),
        r#"{"states": [], "transitions": []}"#,
    )
    .unwrap();
    for empty in ["rationales.json", "findings.json"] {
        fs::write(new.join(empty), "[]").unwrap();
    }
    let claim = r#"[{"id": "c1", "mark": "read", "text": "[mechanism] It naps at noon.", "sources":
        [{"kind": "file", "path": "nap.sh", "start_line": 3, "end_line": 3, "quote": "sleep 3600"}]}]"#;
    fs::write(new.join("claims.json"), claim).unwrap();

    let files = site::build(&studies, &here("content/journey.json")).unwrap();
    assert!(
        files["index.html"]
            .contains("studies/other-system-naps/index.html\">Other system naps</a>")
    );
    assert!(files["studies/other-system-naps/index.html"].contains("It naps."));
    assert!(files["studies/other-system-naps/c1.html"].contains("<mark>sleep 3600</mark>"));
}

#[test]
fn a_journey_that_cites_a_missing_claim_makes_no_site() {
    let home = tempfile::tempdir().unwrap();
    let journey = home.path().join("journey.json");
    let text = fs::read_to_string(here("content/journey.json")).unwrap();
    fs::write(
        &journey,
        text.replacen(
            "firstmate-verification/c27",
            "firstmate-verification/c9999",
            1,
        ),
    )
    .unwrap();
    let wrong = site::build(&here("../studies"), &journey).unwrap_err();
    assert!(
        format!("{wrong:#}").contains("no claim firstmate-verification/c9999"),
        "{wrong:#}"
    );
}

fn copy(from: &Path, to: &Path) {
    let to = to.join(from.file_name().unwrap());
    if from.is_dir() {
        fs::create_dir_all(&to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            copy(&entry.unwrap().path(), &to);
        }
    } else {
        fs::copy(from, to).unwrap();
    }
}
