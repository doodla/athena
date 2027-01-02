//! The explainer site. It reads the studies and the journey as data and turns them into plain pages: no page knows a
//! study by name, so a new study appears by being there.
//!
//! [`data`] reads, [`views`] draws, and [`build`] decides which pages there are.

pub mod data;
pub mod serve;
mod views;

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};

use data::Content;
use views::{about, claim, home, study, writeup};

/// Every file of the site by its path, such as `studies/<id>/c12.html`.
pub type Files = BTreeMap<String, String>;

/// Makes the site from a directory of studies and a journey.
pub fn build(studies: &Path, journey: &Path) -> Result<Files> {
    let content = Content::load(studies, journey)?;
    let mut files = Files::new();
    files.insert(
        "style.css".into(),
        [
            include_str!("../style/tokens.css"),
            include_str!("../style/site.css"),
        ]
        .concat(),
    );
    files.insert("index.html".into(), home::page(&content)?);
    files.insert("about.html".into(), about::page(&content)?);
    for of in &content.studies {
        let mut add =
            |name: &str, page: String| files.insert(format!("studies/{}/{name}", of.id), page);
        add("index.html", study::page(&content, of)?);
        add("claims.html", study::claims_page(&content, of)?);
        if let Some(text) = &of.write_up {
            add("write-up.html", writeup::page(&content, of, text)?);
        }
        for (at, claim) in of.claims.iter().enumerate() {
            add(
                &format!("{}.html", claim.id),
                claim::page(&content, of, at)?,
            );
        }
    }
    Ok(files)
}

/// Writes the files below `to`, which may hold an earlier version of the site.
pub fn write(files: &Files, to: &Path) -> Result<()> {
    for (path, text) in files {
        let path = to.join(path);
        let dir = path.parent().context("a file has a directory")?;
        std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
        std::fs::write(&path, text).with_context(|| path.display().to_string())?;
    }
    Ok(())
}
