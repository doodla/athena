//! What the pages share: the frame, the evidence marks and the sheets that open from them.

use std::cell::RefCell;
use std::collections::BTreeMap;

use anyhow::Result;
use dioxus::prelude::*;

use crate::data::{By, Claim, Content, Mark, Source, Statement, Study};

/// Where this repository can be read, for files that the site does not show itself.
const REPOSITORY: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/blob/small-core");

/// A page while it is being drawn.
pub struct Page<'a> {
    pub content: &'a Content,
    /// The study that a claim id alone belongs to.
    study: Option<&'a Study>,
    /// The way from this page to the top of the site.
    top: &'static str,
    /// The sheets that this page needs: the claims of each, by the sheet's id.
    sheets: RefCell<BTreeMap<String, Vec<String>>>,
    /// What went wrong while drawing. Views cannot return it.
    wrong: RefCell<Vec<String>>,
}

impl<'a> Page<'a> {
    pub fn at_top(content: &'a Content) -> Self {
        Page {
            content,
            study: None,
            top: "",
            sheets: RefCell::default(),
            wrong: RefCell::default(),
        }
    }

    pub fn of_study(content: &'a Content, study: &'a Study) -> Self {
        Page {
            study: Some(study),
            top: "../../",
            ..Page::at_top(content)
        }
    }

    pub fn link(&self, path: &str) -> String {
        format!("{}{path}", self.top)
    }

    /// The evidence mark for these claims. It opens a sheet with them, in place, without a script.
    pub fn cite(&self, claims: &[String]) -> Element {
        if claims.is_empty() {
            return rsx! {};
        }
        let full: Vec<String> = claims.iter().map(|c| self.full(c)).collect();
        for cite in &full {
            if let Err(e) = self.content.claim(cite) {
                self.wrong.borrow_mut().push(format!("{e:#}"));
            }
        }
        let id = sheet_id(&full);
        // On a page about one study the ids help a reader who compares. Elsewhere they would say nothing.
        let label = match (self.study, full.len()) {
            (Some(_), _) => claims.join(" "),
            (None, 1) => "1 claim".to_owned(),
            (None, n) => format!("{n} claims"),
        };
        self.sheets.borrow_mut().insert(id.clone(), full);
        rsx! {
            button {
                class: "cite",
                r#type: "button",
                "popovertarget": "{id}",
                "aria-label": "Evidence: {label}",
                Flare {}
                "{label}"
            }
        }
    }

    pub fn statement(&self, of: &Statement) -> Element {
        rsx! { {inline(&of.text)} " " {self.cite(&of.claims)} }
    }

    fn full(&self, claim: &str) -> String {
        match self.study {
            Some(study) if !claim.contains('/') => format!("{}/{claim}", study.id),
            _ => claim.to_owned(),
        }
    }

    fn sheet(&self, id: &str, claims: &[String]) -> Element {
        let claims = claims.iter().filter_map(|c| self.content.claim(c).ok());
        rsx! {
            div { id: "{id}", class: "sheet", "popover": "auto", role: "dialog", "aria-label": "Evidence",
                div { class: "sheet-head",
                    span { class: "sheet-title", Flare {} "What this rests on" }
                    button { class: "close", r#type: "button", "popovertarget": "{id}", "popovertargetaction": "hide", "Close" }
                }
                for (study , claim) in claims {
                    section { class: "sheet-claim",
                        p { class: "claim-text", {inline(claim.sentence())} }
                        {badges(claim)}
                        {self.short_sources(study, claim)}
                        a { class: "onward", href: self.link(&format!("studies/{}/{}.html", study.id, claim.id)),
                            {if claim.sources.iter().any(|s| matches!(s, Source::File { .. })) { "See the source lines" } else { "See the run" }}
                        }
                    }
                }
            }
        }
    }

    fn short_sources(&self, study: &Study, claim: &Claim) -> Element {
        rsx! {
            ul { class: "quotes",
                for source in &claim.sources {
                    match source {
                        Source::File { path, start_line, end_line, quote } => rsx! {
                            li {
                                span { class: "where", "{path}:{span(*start_line, *end_line)}" }
                                q { "{quote}" }
                            }
                        },
                        Source::Run { path, observation } => match study.observations.get(&(path.clone(), observation.clone())) {
                            Some(seen) => rsx! {
                                li {
                                    span { class: "where", "Seen in a run, {day(&seen.at)}" }
                                    {inline(&seen.what)}
                                }
                            },
                            None => rsx! {},
                        },
                    }
                }
            }
        }
    }

    /// The whole document.
    pub fn document(self, title: &str, about: &str, body: Element) -> Result<String> {
        let body = dioxus_ssr::render_element(rsx! {
            a { class: "skip", href: "#main", "Skip to the text" }
            header { class: "bar",
                nav { "aria-label": "Site",
                    a { class: "home", href: self.link("index.html"), "Request to done" }
                    a { href: self.link("index.html#studies"), "Studies" }
                    a { href: self.link("about.html"), "How to read this" }
                }
            }
            main { id: "main", {body} }
        });
        let sheets = self.sheets.borrow();
        let sheets = dioxus_ssr::render_element(rsx! {
            for (id , claims) in sheets.iter() {
                {self.sheet(id, claims)}
            }
        });
        let foot = dioxus_ssr::render_element(rsx! {
            footer {
                p { "Everything here is about one version of each system and can be followed to its source lines. "
                    a { href: self.link("about.html"), "How to read this" }
                }
            }
        });
        let wrong = self.wrong.borrow();
        anyhow::ensure!(wrong.is_empty(), "{title}: {}", wrong.join("; "));
        let (title, about) = (escape(title), escape(about));
        let style = self.link("style.css");
        Ok(format!(
            "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <meta name=\"color-scheme\" content=\"light dark\">\n<title>{title}</title>\n\
             <meta name=\"description\" content=\"{about}\">\n<link rel=\"icon\" href=\"data:,\">\n\
             <link rel=\"stylesheet\" href=\"{style}\">\n</head>\n<body>\n{body}{foot}{sheets}\n</body>\n</html>\n"
        ))
    }
}

/// The mark of evidence, drawn like the magenta flare by which a sea chart shows a light.
#[component]
pub fn Flare() -> Element {
    rsx! {
        svg { class: "flare", view_box: "0 0 12 12", "aria-hidden": "true",
            path { d: "M1.2 10.8 C1.6 6.2 5 2 9.4 1.2 C11.4 2.4 11.2 4.6 9.6 5.6 C6.6 7.2 3.4 8.6 1.2 10.8 Z" }
        }
    }
}

/// What kind of statement a claim is, and how the study knows it.
pub fn badges(claim: &Claim) -> Element {
    let kind = if claim.asked() {
        rsx! { span { class: "held words", "Asked for in words" } }
    } else {
        rsx! { span { class: "held code", "In code or a document" } }
    };
    rsx! { p { class: "badges", {kind} span { class: "known", "{known(claim)}" } } }
}

fn known(claim: &Claim) -> &'static str {
    match (claim.mark, claim.observed.as_deref()) {
        (Mark::Read, _) => "Read in the source, not seen in a run",
        (_, Some("differs")) => "Read in the source; a run showed something else",
        (Mark::Both, Some("part")) => "Read in the source, and partly seen in a run",
        (Mark::Both, _) => "Read in the source, and seen in a run",
        (Mark::Observed, Some("part")) => "Partly seen in a run",
        (Mark::Observed, _) => "Seen in a run",
    }
}

pub fn held(by: By) -> Element {
    let (class, text) = match by {
        By::Code => ("held code", "Held by code"),
        By::Part => ("held part", "Partly held by code"),
        By::Words => ("held words", "Asked for in words"),
    };
    rsx! { span { class: "{class}", "{text}" } }
}

/// Text in which backticks mark code.
pub fn inline(text: &str) -> Element {
    let parts: Vec<(bool, &str)> = text
        .split('`')
        .enumerate()
        .map(|(n, part)| (n % 2 == 1, part))
        .collect();
    rsx! {
        for (code , part) in parts {
            if code { code { "{part}" } } else { "{part}" }
        }
    }
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn span(start: usize, end: usize) -> String {
    if start == end {
        start.to_string()
    } else {
        format!("{start}-{end}")
    }
}

/// The day of a time such as 2027-01-01T18:37:16Z.
pub fn day(at: &str) -> &str {
    at.split('T').next().unwrap_or(at)
}

/// A file of the studied system at the studied commit.
pub fn source_link(study: &Study, path: &str, start: usize, end: usize) -> String {
    let repository = study.pin.repository_url.trim_end_matches(".git");
    format!(
        "{repository}/blob/{}/{path}?plain=1#L{start}-L{end}",
        study.pin.sha
    )
}

/// A file of this repository, named from the directory of a study.
pub fn own_link(study: &Study, path: &str) -> String {
    let (path, place) = path
        .split_once('#')
        .map_or((path, String::new()), |(p, a)| (p, format!("#{a}")));
    let mut parts = vec!["studies", study.id.as_str()];
    for part in path.split('/') {
        match part {
            ".." => drop(parts.pop()),
            "" | "." => {}
            part => parts.push(part),
        }
    }
    format!("{REPOSITORY}/{}{place}", parts.join("/"))
}

fn sheet_id(claims: &[String]) -> String {
    format!("e-{}", claims.join("-").replace('/', "-"))
}

/// How many of the claims are only asked for in words, and how many there are.
pub fn share(study: &Study) -> (usize, usize) {
    (
        study.claims.iter().filter(|c| c.asked()).count(),
        study.claims.len(),
    )
}
