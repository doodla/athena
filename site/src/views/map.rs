//! The model of a study as a map: its states from top to bottom, and the steps between them as curves. Drawn upright,
//! any number of states fits the width of a phone. Below it each state opens to the steps that leave it.

use std::collections::BTreeMap;
use std::fmt::Write;

use dioxus::prelude::*;

use super::parts::{Page, inline};
use crate::data::{Step, Study, words};

const WIDTH: usize = 340;
const ROW: usize = 46;
/// Where the states stand. Their names are on the left of it and the curves on the right.
const LINE: usize = 158;

struct Curve {
    from: usize,
    to: usize,
    steps: usize,
}

impl Curve {
    fn back(&self) -> bool {
        self.to < self.from
    }

    /// The curve, and the head of its arrow. Ways down start low on a state and end high on one, and ways back do the
    /// opposite, so that a pair of them stays apart.
    fn path(&self, reach: usize) -> (String, String) {
        let y = |row: usize| row * ROW + ROW / 2;
        let (start, end) = if self.back() {
            (y(self.from) - 5, y(self.to) + 5)
        } else {
            (y(self.from) + 5, y(self.to) - 5)
        };
        let x = LINE + 9;
        let side = x + reach;
        (
            format!("M{x} {start} C{side} {start} {side} {end} {} {end}", x + 5),
            format!("M{x} {end} l8 -4 v8 z"),
        )
    }
}

pub fn draw(page: &Page, study: &Study) -> Element {
    let model = &study.model;
    let row = |id: &str| model.states.iter().position(|s| s.id == id);
    let mut pairs: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for step in &model.transitions {
        if let (Some(from), Some(to)) = (row(&step.from), row(&step.to)) {
            *pairs.entry((from, to)).or_default() += 1;
        }
    }
    let curves: Vec<Curve> = pairs
        .iter()
        .filter(|((a, b), _)| a != b)
        .map(|(&(from, to), &steps)| Curve { from, to, steps })
        .collect();
    // The longest way reaches the edge, and the others share the room before it. A curve of this kind goes three
    // quarters of the way to its handles.
    let longest = curves
        .iter()
        .map(|c| c.from.abs_diff(c.to))
        .max()
        .unwrap_or(1);
    let room = (WIDTH - LINE - 16) * 4 / 3;
    let reach = |c: &Curve| {
        (room * c.from.abs_diff(c.to) / longest).max(44) - if c.back() { 12 } else { 0 }
    };
    // An open state lights up the ways that leave it.
    let mut light = String::new();
    for n in 0..model.states.len() {
        let _ = write!(
            light,
            ".map:has(#state-{n}[open]) .from-{n}{{stroke:var(--evidence);opacity:1}}"
        );
    }
    let height = model.states.len() * ROW;
    rsx! {
        section { class: "map", "aria-labelledby": "map",
            h2 { id: "map", "The map" }
            p { "These are the states that the study found, and the steps between them. Open a state to see where it leads. Its ways then light up on the map." }
            style { dangerous_inner_html: "{light}" }
            div { class: "chart",
                svg { view_box: "0 0 {WIDTH} {height}", role: "img", "aria-label": "A map of {model.states.len()} states. The list beside it says the same in words.",
                    for curve in &curves {
                        {
                            let (path, head) = curve.path(reach(curve));
                            let back = if curve.back() { " back" } else { "" };
                            rsx! {
                                g { class: "arc from-{curve.from}{back}", "data-steps": "{curve.steps}",
                                    path { d: "{path}" }
                                    path { class: "head", d: "{head}" }
                                }
                            }
                        }
                    }
                    for (n , state) in model.states.iter().enumerate() {
                        {
                            let y = n * ROW + ROW / 2;
                            let again = pairs.contains_key(&(n, n));
                            rsx! {
                                text { class: "state", x: "{LINE - 14}", y: "{y + 5}", "text-anchor": "end", "{words(&state.id)}" }
                                circle { class: "{kind(&state.kind)}", cx: "{LINE}", cy: "{y}", r: "7" }
                                if again { text { class: "again", x: "{LINE}", y: "{y + 4}", "text-anchor": "middle", "↻" } }
                            }
                        }
                    }
                }
                div { class: "states",
                    for (n , state) in model.states.iter().enumerate() {
                        {
                            let leaving: Vec<&Step> = model.transitions.iter().filter(|t| t.from == state.id).collect();
                            let silent = model.touchpoints.iter().filter(|t| t.at == state.id);
                            rsx! {
                                details { id: "state-{n}", "name": "states",
                                    summary { span { class: "dot {kind(&state.kind)}", "aria-hidden": "true" } "{words(&state.id)}" span { class: "count", "{says(&state.kind)}" } }
                                    p { class: "basis", "What the state rests on: " {page.cite(&state.claims)} }
                                    for point in silent {
                                        p { strong { "If the person does not answer: " } {inline(&point.no_answer)} " " {page.cite(&point.claims)} }
                                    }
                                    if leaving.is_empty() {
                                        p { "Nothing leads on from here." }
                                    }
                                    for step in leaving {
                                        {leads(page, study, step)}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn leads(page: &Page, study: &Study, step: &Step) -> Element {
    let told = study.intro.summaries.iter().find(|s| s.id == step.id);
    let guard = step
        .guard
        .as_deref()
        .filter(|g| !g.is_empty() && *g != "none");
    let to = if step.to == step.from {
        "Stays here".to_owned()
    } else {
        format!("To {}", words(&step.to))
    };
    rsx! {
        div { id: "{step.id}", class: "leads",
            p { class: "to", "{to}" span { class: "id", "{step.id}" } }
            if let Some(told) = told {
                p { {inline(&told.text)} }
            }
            dl {
                dt { "When" }
                dd { {inline(&step.trigger)} {by(step.trigger_evaluated_by.as_deref())} }
                if let Some(guard) = guard {
                    dt { "Only if" }
                    dd { {inline(guard)} {by(step.guard_evaluated_by.as_deref())} }
                }
                if let Some(failure) = &step.failure {
                    dt { "What went wrong" }
                    dd { {inline(failure)} }
                }
                if let Some(retry) = &step.retry {
                    dt { "Tries again" }
                    dd { {retry.bound.as_deref().unwrap_or("no limit was found")} }
                }
            }
            p { {page.cite(&step.claims)} }
        }
    }
}

/// Who judges a condition.
fn by(who: Option<&str>) -> Element {
    match who {
        Some("code") => rsx! { " " span { class: "held code", "judged by code" } },
        Some("agent") => rsx! { " " span { class: "held words", "judged by an agent" } },
        Some(who) => rsx! { " " span { class: "held words", "judged by {who}" } },
        None => rsx! {},
    }
}

fn kind(kind: &str) -> &'static str {
    match kind {
        "initial" => "start",
        "waiting" => "waits",
        kind if ends(kind) => "ends",
        _ => "goes",
    }
}

fn says(kind: &str) -> &str {
    match kind {
        "initial" => "where it starts",
        "active" => "under way",
        "waiting" => "waits",
        kind if ends(kind) => "an end",
        kind => kind,
    }
}

fn ends(kind: &str) -> bool {
    kind == "final" || kind.starts_with("terminal")
}
