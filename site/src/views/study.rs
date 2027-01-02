//! The pages of one study, drawn from its data: what it found, and all its claims.

use anyhow::Result;
use dioxus::prelude::*;

use super::map;
use super::parts::{Page, badges, inline, share};
use crate::data::{Content, Finding, Rationale, Study};

pub fn page(content: &Content, study: &Study) -> Result<String> {
    let page = Page::of_study(content, study);
    let (intro, model) = (&study.intro, &study.model);
    // A summary that is not of a step is of the whole study.
    let short: Vec<_> = intro
        .summaries
        .iter()
        .filter(|s| !model.transitions.iter().any(|t| t.id == s.id))
        .collect();
    let weak: Vec<_> = study
        .findings
        .iter()
        .filter(|f| f.kind == "weak-point")
        .collect();
    let runs: Vec<_> = study
        .findings
        .iter()
        .filter(|f| f.kind != "weak-point")
        .collect();
    let terms: Vec<_> = intro
        .glossary
        .iter()
        .filter(|t| t.about.is_none())
        .collect();
    let (asked, all) = share(study);
    let commit = study.pin.sha.get(..7).unwrap_or(&study.pin.sha);
    let tree = format!(
        "{}/tree/{}",
        study.pin.repository_url.trim_end_matches(".git"),
        study.pin.sha
    );
    let body = rsx! {
        div { class: "opening",
            p { class: "who", "A study of {study.pin.system}" }
            h1 { "{study.title}" }
            if let Some(question) = &intro.question {
                p { class: "lead", "{question}" }
            }
            p { {page.statement(&intro.what_is)} }
            p { class: "scope",
                "It describes one version, commit "
                a { href: "{tree}", "{commit}" }
                ". Of its "
                a { href: "claims.html", "{all} claims" }
                ", {asked} are about what is only asked for in words."
            }
            nav { class: "within", "aria-label": "On this page",
                if !model.states.is_empty() { a { href: "#map", "The map" } }
                if !weak.is_empty() { a { href: "#weak", "Weak points" } }
                if !study.rationales.is_empty() { a { href: "#why", "Why it is built this way" } }
                if !intro.limits.is_empty() { a { href: "#limits", "Limits" } }
                if !terms.is_empty() { a { href: "#words", "Words" } }
                a { href: "claims.html", "All claims" }
                if study.write_up.is_some() { a { href: "write-up.html", "The full write-up" } }
            }
        }
        if !short.is_empty() || !intro.what.is_empty() {
            section { "aria-labelledby": "short",
                h2 { id: "short", "In short" }
                ul { class: "short",
                    for s in short { li { {inline(&s.text)} " " {page.cite(&s.claims)} } }
                    for s in &intro.what { li { {page.statement(s)} } }
                }
            }
        }
        if !intro.walkthrough.is_empty() {
            section { "aria-labelledby": "way",
                h2 { id: "way", "How it goes" }
                ol { class: "way",
                    for s in &intro.walkthrough { li { {page.statement(s)} } }
                }
            }
        }
        if !model.states.is_empty() { {map::draw(&page, study)} }
        if !weak.is_empty() {
            section { "aria-labelledby": "weak",
                h2 { id: "weak", "Weak points" }
                p { "Each with the strongest defence that the study could find." }
                for finding in weak { {weak_point(&page, finding)} }
            }
        }
        if !study.rationales.is_empty() {
            section { "aria-labelledby": "why",
                h2 { id: "why", "Why it is built this way" }
                p { "A reason is " strong { "stated" } " if the authors give it, " strong { "evidenced" } " if the source points to it, and " strong { "inferred" } " if it is the study’s own reading." }
                for rationale in &study.rationales { {choice(&page, study, rationale)} }
            }
        }
        if !runs.is_empty() {
            section { "aria-labelledby": "runs",
                h2 { id: "runs", "What was run, and what was not" }
                for finding in runs {
                    p { class: "finding", {inline(&finding.detail)} " " {page.cite(&claims_in(study, finding))} }
                }
            }
        }
        if !intro.limits.is_empty() {
            section { "aria-labelledby": "limits",
                h2 { id: "limits", "Limits" }
                ul { for s in &intro.limits { li { {page.statement(s)} } } }
            }
        }
        if !terms.is_empty() {
            section { "aria-labelledby": "words",
                h2 { id: "words", "Words used here" }
                dl { class: "words",
                    for term in terms {
                        div {
                            dt { "{term.term}" }
                            dd { {inline(&term.definition)} " " {page.cite(&term.claims)} }
                        }
                    }
                }
            }
        }
    };
    let about = intro.question.as_deref().unwrap_or(&intro.what_is.text);
    page.document(&study.title, about, body)
}

/// A finding's subjects may also be steps and states, which the map shows. Many claims at once would say nothing.
fn claims_in(study: &Study, finding: &Finding) -> Vec<String> {
    let claims = finding
        .subject
        .iter()
        .filter(|id| study.claims.iter().any(|c| c.id == **id));
    let claims: Vec<String> = claims.cloned().collect();
    if claims.len() > 8 { vec![] } else { claims }
}

fn weak_point(page: &Page, finding: &Finding) -> Element {
    // The first sentence says what is weak.
    let (first, rest) = match finding.detail.split_once(". ") {
        Some((first, rest)) => (format!("{first}."), rest),
        None => (finding.detail.clone(), ""),
    };
    rsx! {
        article { id: "{finding.id}", class: "weak",
            h3 { {inline(&first)} }
            p { class: "badges",
                span { class: "severity {finding.severity}", "{finding.severity}" }
                if let Some(impact) = &finding.impact { span { "impact {impact}" } }
                if let Some(effort) = &finding.effort { span { "effort to fix {effort}" } }
            }
            p { {inline(rest)} " " {page.cite(&finding.subject)} }
            if let Some(defence) = &finding.defence {
                p { class: "defence", strong { "In its defence. " } {inline(defence)} }
            }
        }
    }
}

fn choice(page: &Page, study: &Study, of: &Rationale) -> Element {
    rsx! {
        details { id: "{of.id}", class: "choice",
            summary { {inline(study.title_of(of))} " " span { class: "provenance", "{of.provenance}" } }
            p { {inline(&of.decision)} " " {page.cite(&of.claims)} }
            dl {
                if !of.alternatives.is_empty() {
                    dt { "Instead of" }
                    for other in &of.alternatives { dd { {inline(other)} } }
                }
                dt { "What it costs" }
                dd { {inline(&of.tradeoff)} }
                dt { "Changing it" }
                dd { {inline(&of.reversal_cost)} }
                if let Some(said) = &of.authors_say {
                    dt { "The authors say" }
                    dd { q { "{said}" } }
                }
                if let Some(reason) = &of.reason {
                    dt { "The reason, as the study reads it" }
                    dd { {inline(reason)} }
                }
            }
        }
    }
}

pub fn claims_page(content: &Content, study: &Study) -> Result<String> {
    let page = Page::of_study(content, study);
    let (asked, all) = share(study);
    let body = rsx! {
        div { class: "opening",
            p { class: "who", a { href: "index.html", "{study.title}" } }
            h1 { "All {all} claims" }
            p { "Each opens to the source lines or the run behind it." }
        }
        div { class: "filter",
            fieldset {
                legend { "Show" }
                label { input { r#type: "radio", name: "kind", id: "show-all", "checked": "checked" } "all {all}" }
                label { input { r#type: "radio", name: "kind", id: "show-words" } "{asked} asked for in words" }
                label { input { r#type: "radio", name: "kind", id: "show-code" } "{all - asked} in code or a document" }
            }
            ol { class: "claims",
                for claim in &study.claims {
                    li { class: if claim.asked() { "words" } else { "code" },
                        a { href: "{claim.id}.html", span { class: "id", "{claim.id}" } {inline(claim.sentence())} }
                        {badges(claim)}
                    }
                }
            }
        }
    };
    page.document(
        &format!("All claims: {}", study.title),
        "Every claim of the study, with its evidence.",
        body,
    )
}
