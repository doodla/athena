//! The first page: one piece of work from request to done, as a line that passes from hand to hand.

use anyhow::Result;
use dioxus::prelude::*;

use super::parts::{Page, held, inline, share};
use crate::data::{By, Cited, Content, Journey, Otherwise, Stop, Study};

/// The height of the curve by which the line changes lanes, in the units of its drawing.
const TURN: usize = 48;

pub fn page(content: &Content) -> Result<String> {
    let page = Page::at_top(content);
    let journey = &content.journey;
    let count = |by| {
        journey
            .steps
            .iter()
            .filter(|s| s.held.as_ref().is_some_and(|h| h.by == by))
            .count()
    };
    let (code, part, asked) = (count(By::Code), count(By::Part), count(By::Words));
    let body = rsx! {
        div { class: "opening",
            h1 { "{journey.title}" }
            p { class: "lead", "{journey.question}" }
            for text in &journey.what_is {
                p { {cited(&page, text)} }
            }
        }
        section { class: "cast", "aria-labelledby": "cast",
            h2 { id: "cast", "Who takes part" }
            dl {
                for (at , lane) in journey.lanes.iter().enumerate() {
                    div { class: if lane.person { "person" },
                        dt {
                            span { class: "lanes", "aria-hidden": "true",
                                for n in 0..journey.lanes.len() {
                                    i { class: if n == at { "here" } }
                                }
                            }
                            "{lane.name}"
                        }
                        dd { {inline(&lane.text)} " " {page.cite(&lane.cites)} }
                    }
                }
            }
        }
        section { class: "journey", "aria-labelledby": "journey",
            h2 { id: "journey", "One change, step by step" }
            p { "The line shows who has the work. It is solid where a script can refuse to go on, and broken where an instruction is all there is." }
            ul { class: "key",
                li { {held(By::Code)} " {code} steps" }
                li { {held(By::Part)} " {part} steps" }
                li { {held(By::Words)} " {asked} steps" }
            }
            p { class: "scope", {cited(&page, &journey.scope)} }
            div { class: "heads", "aria-hidden": "true",
                for lane in &journey.lanes {
                    span { class: if lane.person { "person" }, "{lane.name}" }
                }
            }
            ol { class: "steps",
                for (at , step) in journey.steps.iter().enumerate() {
                    {stop(&page, journey, at, step)}
                }
            }
        }
        section { class: "remember", "aria-labelledby": "remember",
            h2 { id: "remember", "What to remember" }
            ul {
                for text in &journey.remember {
                    li { {cited(&page, text)} }
                }
            }
        }
        section { "aria-labelledby": "studies",
            h2 { id: "studies", "Go further" }
            p { "Each study answers one question and can be read alone. The order is a suggestion." }
            ol { class: "studies",
                for study in &content.studies {
                    {card(&page, study)}
                }
            }
        }
    };
    page.document(&journey.title, &journey.question, body)
}

fn cited(page: &Page, of: &Cited) -> Element {
    rsx! { {inline(&of.text)} " " {page.cite(&of.cites)} }
}

fn stop(page: &Page, journey: &Journey, at: usize, step: &Stop) -> Element {
    let middle = |lane: &str| {
        let place = journey.lanes.iter().position(|l| l.id == lane).unwrap_or(0);
        (2 * place + 1) * 100 / (2 * journey.lanes.len())
    };
    let here = middle(&step.lane);
    let before = at.checked_sub(1).map(|n| &journey.steps[n]);
    let last = at + 1 == journey.steps.len();
    let (name, person) = journey
        .lanes
        .iter()
        .find(|l| l.id == step.lane)
        .map_or(("", false), |l| (l.name.as_str(), l.person));
    rsx! {
        li { id: "{step.id}", class: "step",
            div { class: "track", "aria-hidden": "true",
                if let Some(before) = before {
                    svg { class: "turn {line(before)}", view_box: "0 0 100 {TURN}", preserve_aspect_ratio: "none",
                        path { d: "M{middle(&before.lane)} 0 C{middle(&before.lane)} {TURN * 2 / 3} {here} {TURN / 3} {here} {TURN}", "vector-effect": "non-scaling-stroke" }
                    }
                }
                if !last {
                    span { class: "stem {line(step)}", style: "left:{here}%" }
                }
                span { class: if last { "node end" } else { "node" }, style: "left:{here}%" }
            }
            div { class: "told",
                p { class: "who", "{name}" }
                h3 { "{step.title}" }
                if let Some(say) = &step.say {
                    figure { class: if person { "say person" } else { "say" },
                        blockquote { "{say.text}" }
                        figcaption { "{say.by}, in firstmate’s own example " {page.cite(&say.cites)} }
                    }
                }
                for text in &step.texts {
                    p { {cited(page, text)} }
                }
                if let Some(by) = &step.held {
                    div { class: "holds",
                        {held(by.by)}
                        p { {inline(&by.text)} " " {page.cite(&by.cites)} }
                    }
                }
                for other in &step.otherwise {
                    {detour(page, other)}
                }
            }
        }
    }
}

/// The way the line is drawn after a step.
fn line(step: &Stop) -> &'static str {
    match step.held.as_ref().map(|h| h.by) {
        Some(By::Code) => "code",
        Some(By::Part) => "part",
        Some(By::Words) | None => "words",
    }
}

fn detour(page: &Page, other: &Otherwise) -> Element {
    rsx! {
        details { class: "detour",
            summary { "{other.when}" }
            p { {inline(&other.text)} " " {page.cite(&other.cites)} }
        }
    }
}

fn card(page: &Page, study: &Study) -> Element {
    let (asked, all) = share(study);
    rsx! {
        li {
            a { href: page.link(&format!("studies/{}/index.html", study.id)), "{study.title}" }
            if let Some(question) = &study.intro.question {
                p { "{question}" }
            }
            p { class: "count", "{all} claims, {asked} of them about what is only asked for in words" }
        }
    }
}
