//! How to read the site: what a claim is, what the marks mean, and where it all comes from.

use std::collections::BTreeMap;

use anyhow::Result;
use dioxus::prelude::*;

use super::parts::{Flare, Page, held, share};
use crate::data::{By, Content};

pub fn page(content: &Content) -> Result<String> {
    let page = Page::at_top(content);
    let claims: usize = content.studies.iter().map(|s| share(s).1).sum();
    let licences: BTreeMap<&str, &str> = content
        .studies
        .iter()
        .filter_map(|s| {
            s.lines
                .licence
                .as_deref()
                .map(|text| (s.pin.system.as_str(), text))
        })
        .collect();
    let body = rsx! {
        div { class: "opening",
            h1 { "How to read this" }
            p { class: "lead", "Every statement about a studied system rests on a claim, and every claim on source lines or on a run. You can check any of them." }
        }
        section {
            h2 { "Follow a statement down" }
            ol { class: "way",
                li { "The magenta mark " span { class: "cite", Flare {} "2 claims" } " stands after a statement. It opens the claims the statement rests on, with the words quoted from the source." }
                li { "From there, a claim has a page of its own. It shows the lines in the file, with a few lines around them, and what was seen when the system was run." }
                li { "From the lines, a link leads to the whole file at the studied commit." }
            }
        }
        section {
            h2 { "Code or words" }
            p { "Much of an agent system is text that asks a model to behave. So the site keeps two things apart." }
            dl { class: "words",
                div { dt { {held(By::Code)} } dd { "In a step of the journey: a script refuses to go on if the condition is not met." } }
                div { dt { {held(By::Words)} } dd { "An agent is told to do it, and the study found no code that makes sure. A good model will mostly do it. Nothing stops one that does not." } }
                div { dt { span { class: "held code", "In code or a document" } } dd { "On a claim: it says how something works, by the source or a document. That is not always a guard." } }
            }
        }
        section {
            h2 { "Read or seen" }
            p { "Most claims were read in the source. Some were also seen when the system was run in a throwaway place, often with stand-ins for the programs around it. Each claim says which. Seen in part means that the run showed some of what the claim says." }
        }
        section {
            h2 { "Who made this" }
            p { "AI agents wrote the studies and this site, at the request of a person. Other agents opened the cited lines and tried to prove the claims wrong, and a program checks that every quote stands where it is said to. The site holds {claims} claims in {content.studies.len()} studies. Some will still be wrong. That is why the lines are there." }
        }
        if !licences.is_empty() {
            section {
                h2 { "Licence of the quoted lines" }
                p { "The source lines are copied from the studied systems, under their own licences." }
                for (system , text) in licences {
                    details { summary { "{system}" } pre { tabindex: "0", "{text}" } }
                }
            }
        }
    };
    page.document(
        "How to read this",
        "What a claim is, and how to follow it to the source.",
        body,
    )
}
