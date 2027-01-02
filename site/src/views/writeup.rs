//! The long form of a study, from its README.md. The list of claims at its end is left out, because each claim has a
//! page here, and the drawing of its states is the map on the page of the study.

use std::collections::HashMap;

use anyhow::Result;
use dioxus::prelude::*;
use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};

use super::parts::{Page, escape, own_link};
use crate::data::{Content, Study};

pub fn page(content: &Content, study: &Study, text: &str) -> Result<String> {
    let page = Page::of_study(content, study);
    let text = text.split("\n## Claims").next().unwrap_or(text);
    let (text, parts) = render(&page, study, text);
    let body = rsx! {
        p { class: "who", a { href: "index.html", "{study.title}" } " / the full write-up" }
        nav { class: "within", "aria-label": "On this page",
            for (id , title) in parts { a { href: "#{id}", "{title}" } }
        }
        div { class: "write-up", dangerous_inner_html: "{text}" }
    };
    let about = study.intro.question.as_deref().unwrap_or(&study.title);
    page.document(&format!("{}: the full write-up", study.title), about, body)
}

/// The page, and its parts by id and title.
fn render(page: &Page, study: &Study, text: &str) -> (String, Vec<(String, String)>) {
    let all: Vec<Event> =
        Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH).collect();
    let mut events = all.iter().cloned().peekable();
    let (mut out, mut parts, mut slugs) = (vec![], vec![], HashMap::new());
    let (mut heads, mut column, mut in_head): (Vec<String>, usize, bool) = (vec![], 0, false);
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Link { ref dest_url, .. }) if claim(study, dest_url).is_some() => {
                let mut claims = vec![];
                claims.extend(claim(study, dest_url));
                skip(&mut events, &TagEnd::Link);
                // Marks that follow one another become one.
                loop {
                    let mut ahead = events.clone();
                    if matches!(ahead.peek(), Some(Event::Text(t)) if t.trim().is_empty()) {
                        ahead.next();
                    }
                    let Some(Event::Start(Tag::Link { dest_url, .. })) = ahead.next() else {
                        break;
                    };
                    let Some(next) = claim(study, &dest_url) else {
                        break;
                    };
                    claims.push(next);
                    skip(&mut ahead, &TagEnd::Link);
                    events = ahead;
                }
                out.push(raw(dioxus_ssr::render_element(page.cite(&claims))));
            }
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                let dest_url = target(page, study, &dest_url).into();
                out.push(Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    id,
                }));
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(kind))) if &*kind == "mermaid" => {
                skip(&mut events, &TagEnd::CodeBlock);
                out.push(raw(
                    "<p><a href=\"index.html#map\">The states as a map</a></p>".into(),
                ));
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let title = words_until(events.clone(), |e| matches!(e, TagEnd::Heading(_)));
                let id = slug(&title, &mut slugs);
                if level == pulldown_cmark::HeadingLevel::H2 {
                    parts.push((id.clone(), title));
                }
                out.push(raw(format!("<{level} id=\"{id}\">")));
            }
            Event::Start(Tag::Table(_)) => {
                heads.clear();
                out.push(raw("<table>".into()));
            }
            Event::Start(Tag::TableHead) => {
                in_head = true;
                out.push(raw("<thead><tr>".into()));
            }
            Event::End(TagEnd::TableHead) => {
                in_head = false;
                out.push(raw("</tr></thead><tbody>".into()));
            }
            Event::Start(Tag::TableRow) => {
                column = 0;
                out.push(raw("<tr>".into()));
            }
            Event::End(TagEnd::Table) => out.push(raw("</tbody></table>".into())),
            // On a phone a row becomes a card, and each cell in it names its column.
            Event::Start(Tag::TableCell) if in_head => {
                heads.push(words_until(events.clone(), |e| *e == TagEnd::TableCell));
                out.push(raw("<th scope=\"col\">".into()));
            }
            Event::End(TagEnd::TableCell) if in_head => out.push(raw("</th>".into())),
            Event::Start(Tag::TableCell) => {
                let empty = matches!(events.peek(), Some(Event::End(TagEnd::TableCell)));
                let head = escape(heads.get(column).map_or("", String::as_str));
                column += 1;
                let class = if empty { " class=\"empty\"" } else { "" };
                out.push(raw(format!("<td data-head=\"{head}\"{class}>")));
            }
            event => out.push(event),
        }
    }
    let mut text = String::new();
    html::push_html(&mut text, out.into_iter());
    (text, parts)
}

/// The claim that a link to a place in the list of claims names.
fn claim(study: &Study, link: &str) -> Option<String> {
    let id = link.strip_prefix('#')?;
    study
        .claims
        .iter()
        .any(|c| c.id == id)
        .then(|| id.to_owned())
}

/// Where a link of the README leads from here: another study has its pages, and other files are read on the web.
fn target(page: &Page, study: &Study, link: &str) -> String {
    if link.starts_with('#') || link.contains("://") {
        return link.to_owned();
    }
    let (path, place) = link
        .split_once('#')
        .map_or((link, None), |(p, a)| (p, Some(a)));
    match path
        .strip_prefix("../")
        .map(|p| p.trim_end_matches('/'))
        .and_then(|id| page.content.study(id))
    {
        Some(other) => {
            let file = match place {
                Some(id) if other.claims.iter().any(|c| c.id == id) => format!("{id}.html"),
                Some(place) if other.write_up.is_some() => format!("write-up.html#{place}"),
                _ => "index.html".to_owned(),
            };
            page.link(&format!("studies/{}/{file}", other.id))
        }
        None => own_link(study, link),
    }
}

fn raw(text: String) -> Event<'static> {
    Event::InlineHtml(CowStr::from(text))
}

fn skip<'a>(events: &mut impl Iterator<Item = Event<'a>>, end: &TagEnd) {
    for event in events {
        if matches!(&event, Event::End(tag) if tag == end) {
            return;
        }
    }
}

fn words_until<'a>(
    events: impl Iterator<Item = Event<'a>>,
    end: impl Fn(&TagEnd) -> bool,
) -> String {
    let inside = events.take_while(|e| !matches!(e, Event::End(tag) if end(tag)));
    inside
        .filter_map(|e| match e {
            Event::Text(t) | Event::Code(t) => Some(t.into_string()),
            _ => None,
        })
        .collect()
}

/// The id that GitHub gives a heading, so that links within the page hold in both places.
fn slug(title: &str, seen: &mut HashMap<String, usize>) -> String {
    let kept = title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
        .collect::<String>();
    let id = kept.trim().replace(' ', "-");
    let before = seen.entry(id.clone()).or_default();
    *before += 1;
    if *before == 1 {
        id
    } else {
        format!("{id}-{}", *before - 1)
    }
}
