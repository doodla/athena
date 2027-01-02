//! One claim, down to the source lines and the runs behind it.

use anyhow::Result;
use dioxus::prelude::*;

use super::parts::{Page, badges, day, inline, own_link, source_link, span};
use crate::data::{Content, Observation, Source, Study};

/// How many lines around a cited passage are shown.
const AROUND: usize = 3;

pub fn page(content: &Content, study: &Study, at: usize) -> Result<String> {
    let page = Page::of_study(content, study);
    let claim = &study.claims[at];
    let files = pieces(&claim.sources);
    let runs: Vec<(&str, &Observation)> = claim
        .sources
        .iter()
        .filter_map(|s| match s {
            Source::Run { path, observation } => study
                .observations
                .get(&(path.clone(), observation.clone()))
                .map(|o| (path.as_str(), o)),
            Source::File { .. } => None,
        })
        .collect();
    let used = used(content, study, &claim.id);
    let before = at.checked_sub(1).map(|n| &study.claims[n].id);
    let after = study.claims.get(at + 1).map(|c| &c.id);
    let commit = study.pin.sha.get(..7).unwrap_or(&study.pin.sha);
    let body = rsx! {
        div { class: "opening",
            p { class: "who", a { href: "index.html", "{study.title}" } " / claim {claim.id}" }
            h1 { class: "claim-title", {inline(claim.sentence())} }
            {badges(claim)}
        }
        if !files.is_empty() {
            section { "aria-labelledby": "source",
                h2 { id: "source", "In the source" }
                p { class: "scope", "From {study.pin.system} at commit {commit}. The marked words are what the claim rests on." }
                for (path , passages) in files { {excerpt(study, path, &passages)} }
            }
        }
        if !runs.is_empty() {
            section { "aria-labelledby": "run",
                h2 { id: "run", "Seen in a run" }
                for (path , seen) in runs { {observation(study, path, seen)} }
            }
        }
        if !used.is_empty() {
            section { "aria-labelledby": "used",
                h2 { id: "used", "Where it is used" }
                ul { for (link , text) in used { li { a { href: page.link(&link), {inline(&text)} } } } }
            }
        }
        nav { class: "turn-page", "aria-label": "Claims",
            if let Some(id) = before { a { href: "{id}.html", rel: "prev", "Claim {id}" } }
            a { href: "claims.html", "All claims" }
            if let Some(id) = after { a { href: "{id}.html", rel: "next", "Claim {id}" } }
        }
    };
    page.document(
        &format!("Claim {}: {}", claim.id, study.title),
        claim.sentence(),
        body,
    )
}

/// A passage that a claim cites: its first and last line, and the words.
type Passage<'a> = (usize, usize, &'a str);

/// The cited passages by file, in the order of the claim. Passages whose surroundings touch are shown as one piece.
fn pieces(sources: &[Source]) -> Vec<(&str, Vec<Passage<'_>>)> {
    let mut files: Vec<(&str, Vec<Passage>)> = vec![];
    for source in sources {
        let Source::File {
            path,
            start_line,
            end_line,
            quote,
        } = source
        else {
            continue;
        };
        let passage = (*start_line, *end_line, quote.as_str());
        match files.iter_mut().find(|(p, _)| p == path) {
            Some((_, passages)) => passages.push(passage),
            None => files.push((path, vec![passage])),
        }
    }
    let mut pieces: Vec<(&str, Vec<Passage>)> = vec![];
    for (path, mut passages) in files {
        passages.sort_unstable();
        for passage in passages {
            let last = pieces.last_mut().filter(|(p, _)| *p == path);
            let near = last.filter(|(_, ps)| ps.iter().any(|p| passage.0 <= p.1 + 2 * AROUND + 1));
            match near {
                Some((_, passages)) => passages.push(passage),
                None => pieces.push((path, vec![passage])),
            }
        }
    }
    pieces
}

fn excerpt(study: &Study, path: &str, passages: &[Passage]) -> Element {
    let start = passages.iter().map(|p| p.0).min().unwrap_or(1);
    let end = passages.iter().map(|p| p.1).max().unwrap_or(1);
    let cited = |n: &usize| passages.iter().any(|p| (p.0..=p.1).contains(n));
    let link = source_link(study, path, start, end);
    let lines: Vec<(usize, &str)> = study
        .lines
        .files
        .get(path)
        .map(|f| {
            f.range(start.saturating_sub(AROUND)..=end + AROUND)
                .map(|(n, t)| (*n, t.as_str()))
                .collect()
        })
        .unwrap_or_default();
    rsx! {
        figure { class: "excerpt",
            figcaption {
                span { class: "where", "{path}:{span(start, end)}" }
                a { href: "{link}", "Whole file on the web" }
            }
            if lines.is_empty() {
                for (_ , _ , quote) in passages { blockquote { mark { "{quote}" } } }
            } else {
                ol {
                    for (number , parts) in marked(&lines, passages) {
                        li { class: if cited(&number) { "cited" }, value: "{number}",
                            span { class: "number", "aria-hidden": "true", "{number}" }
                            code {
                                for (is_quote , part) in parts {
                                    if is_quote { mark { "{part}" } } else { "{part}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

type Parts<'a> = Vec<(bool, &'a str)>;

/// Each line in parts, with the quotes told apart. A quote may run over several lines, and quotes may overlap.
fn marked<'a>(lines: &[(usize, &'a str)], passages: &[Passage]) -> Vec<(usize, Parts<'a>)> {
    let mut ranges: Vec<Vec<(usize, usize)>> = vec![vec![]; lines.len()];
    for &(start, end, quote) in passages {
        let cited: Vec<usize> = (0..lines.len())
            .filter(|n| (start..=end).contains(&lines[*n].0))
            .collect();
        let text: Vec<&str> = cited.iter().map(|n| lines[*n].1).collect();
        let Some(from) = text.join("\n").find(quote) else {
            continue;
        };
        let mut offset = 0;
        for (at, text) in cited.into_iter().zip(text) {
            let first = from.saturating_sub(offset).min(text.len());
            let last = (from + quote.len()).saturating_sub(offset).min(text.len());
            ranges[at].push((first, last));
            offset += text.len() + 1;
        }
    }
    let line = |(&(number, text), mut ranges): (&(usize, &'a str), Vec<(usize, usize)>)| {
        ranges.sort_unstable();
        let (mut parts, mut done) = (vec![], 0);
        for (first, last) in ranges {
            let (first, last) = (first.max(done), last.max(done));
            parts.extend([(false, &text[done..first]), (true, &text[first..last])]);
            done = last;
        }
        parts.push((false, &text[done..]));
        parts.retain(|(_, part)| !part.is_empty());
        (number, parts)
    };
    lines.iter().zip(ranges).map(line).collect()
}

fn observation(study: &Study, path: &str, seen: &Observation) -> Element {
    rsx! {
        article { class: if seen.fits { "seen" } else { "seen differs" },
            p { {inline(&seen.what)} }
            if !seen.fits { p { class: "badges", span { class: "severity major", "not what the source says" } } }
            if !seen.evidence.is_empty() {
                pre { tabindex: "0", for line in &seen.evidence { "{line}\n" } }
            }
            p { class: "count",
                "{day(&seen.at)}, observation {seen.id} in "
                a { href: own_link(study, path), "the record of the run" }
            }
        }
    }
}

/// The places on this site that rest on a claim: a link from the top, and what to call it.
fn used(content: &Content, study: &Study, claim: &str) -> Vec<(String, String)> {
    let full = format!("{}/{claim}", study.id);
    let mut found = vec![];
    for step in &content.journey.steps {
        let mut cites = step.texts.iter().flat_map(|t| &t.cites);
        let held = step.held.iter().flat_map(|h| &h.cites);
        let other = step.otherwise.iter().flat_map(|o| &o.cites);
        let said = step.say.iter().flat_map(|s| &s.cites);
        if cites.any(|c| *c == full) || held.chain(other).chain(said).any(|c| *c == full) {
            found.push((
                format!("index.html#{}", step.id),
                format!("{}: {}", content.journey.title, step.title),
            ));
        }
    }
    let here = |id: &str| format!("studies/{}/index.html#{id}", study.id);
    for weak in study
        .findings
        .iter()
        .filter(|f| f.kind == "weak-point" && f.subject.iter().any(|c| c == claim))
    {
        let first = weak.detail.split(". ").next().unwrap_or_default();
        found.push((
            here(&weak.id),
            format!("Weak point: {}", first.trim_end_matches('.')),
        ));
    }
    for choice in study
        .rationales
        .iter()
        .filter(|r| r.claims.iter().any(|c| c == claim))
    {
        found.push((
            here(&choice.id),
            format!(
                "Design choice: {}",
                study.title_of(choice).trim_end_matches('.')
            ),
        ));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_is_marked_across_lines_and_only_in_the_cited_ones() {
        let lines = [(4, "ab"), (5, "xab"), (6, "cdé"), (7, "ab")];
        let got = marked(&lines, &[(5, 6, "ab\ncd"), (6, 6, "dé")]);
        assert_eq!(got[0].1, [(false, "ab")]);
        assert_eq!(got[1].1, [(false, "x"), (true, "ab")]);
        assert_eq!(got[2].1, [(true, "cd"), (true, "é")]);
        assert_eq!(got[3].1, [(false, "ab")]);
    }
}
