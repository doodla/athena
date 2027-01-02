//! Cuts a prompt into sentences and counts what stands in them.

use std::collections::BTreeSet;

/// One sentence or list item of a prompt, with the line on which it starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Sentence {
    pub line: usize,
    pub text: String,
}

/// The sentences of a Markdown text. Left out are headings, fenced blocks, comments, and the lines between `---` at the
/// top, which an AI tool reads as settings. A line that the one before it leaves unfinished belongs to it.
pub fn sentences(text: &str) -> Vec<Sentence> {
    let mut paragraphs: Vec<Sentence> = vec![];
    let (mut open, mut fenced, mut settings, mut comment) = (false, false, text.starts_with("---\n"), false);
    for (number, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if settings {
            settings = number == 0 || line != "---";
            continue;
        }
        if line.starts_with("```") || line.starts_with("~~~") {
            (fenced, open) = (!fenced, false);
            continue;
        }
        comment |= line.starts_with("<!--");
        if fenced || comment || line.is_empty() || line.starts_with('#') || line.chars().all(|c| "=-|: ".contains(c)) {
            comment &= !line.contains("-->");
            open = false;
            continue;
        }
        let (item, content) = without_marker(line);
        if !item && open {
            let last = paragraphs.last_mut().expect("an open paragraph");
            last.text += " ";
            last.text += content;
        } else {
            paragraphs.push(Sentence { line: number + 1, text: content.to_owned() });
        }
        open = !content.ends_with(['.', ':', '!', '?', '|']) && !content.ends_with(".**") && !content.ends_with(".)");
    }
    paragraphs.into_iter().flat_map(split).collect()
}

/// A line without the sign of a list, and whether it had one.
fn without_marker(line: &str) -> (bool, &str) {
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return (true, rest.trim_start());
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    match line[digits..].strip_prefix(". ") {
        Some(rest) if (1..3).contains(&digits) => (true, rest.trim_start()),
        _ => (line.starts_with('|'), line),
    }
}

/// Cuts after a full stop, a question mark or an exclamation mark that a new beginning follows. Nothing between
/// backticks is cut.
fn split(paragraph: Sentence) -> Vec<Sentence> {
    let text = &paragraph.text;
    let (mut found, mut from, mut code) = (vec![], 0, false);
    for (at, c) in text.char_indices() {
        code ^= c == '`';
        let rest = &text[at + c.len_utf8()..];
        let begins = || rest.trim_start().starts_with(|c: char| c.is_uppercase() || "`*\"".contains(c));
        let short = ["e.g.", "i.e.", "etc.", "vs."].iter().any(|s| text[..at + c.len_utf8()].ends_with(s));
        let closes = rest.starts_with(' ') || rest.starts_with("** ");
        if !code && ".!?".contains(c) && closes && begins() && !short {
            let end = at + c.len_utf8() + if rest.starts_with("** ") { 2 } else { 0 };
            found.push(&text[from..end]);
            from = end;
        }
    }
    found.push(&text[from..]);
    let parts = found.into_iter().map(str::trim).filter(|t| t.chars().any(char::is_alphabetic));
    parts.map(|t| Sentence { line: paragraph.line, text: t.to_owned() }).collect()
}

/// The words of a text in small letters, without signs.
pub fn words(text: &str) -> Vec<String> {
    let parts = text.split(|c: char| !c.is_alphanumeric() && !"-_'/.".contains(c));
    let clean = parts.map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase());
    clean.filter(|w| !w.is_empty()).collect()
}

/// Each run of three words, by which two sentences are compared.
pub fn triples(text: &str) -> BTreeSet<String> {
    words(text).windows(3).map(|w| w.join(" ")).collect()
}

/// How much two sets share: 1 when they are the same, 0 when they have nothing in common.
pub fn likeness(one: &BTreeSet<String>, two: &BTreeSet<String>) -> f64 {
    let both = one.intersection(two).count();
    let all = one.len() + two.len() - both;
    if all == 0 { 0.0 } else { both as f64 / all as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(text: &str) -> Vec<(usize, String)> {
        sentences(text).into_iter().map(|s| (s.line, s.text)).collect()
    }

    #[test]
    fn a_text_is_cut_into_its_sentences() {
        let text = "---\nname: x\n---\n\n# Rules\nNever push. Run `a. B` first, e.g. Now.\n\n1. Report so\n   that it is read.\n\
                    - **Bold.** Then more\n```\nnot this\n```\n<!-- nor\nthis -->\nLast: one\n| a | b |\n|---|---|\n";
        let wanted = [
            (6, "Never push."),
            (6, "Run `a. B` first, e.g. Now."),
            (8, "Report so that it is read."),
            (10, "**Bold.**"),
            (10, "Then more"),
            (16, "Last: one"),
            (17, "| a | b |"),
        ];
        assert_eq!(cut(text), wanted.map(|(line, text)| (line, text.to_owned())));
    }

    #[test]
    fn likeness_counts_shared_runs_of_words() {
        let one = triples("Never push to the main branch.");
        assert_eq!(likeness(&one, &triples("never push, to the **main** branch")), 1.0);
        assert_eq!(likeness(&one, &triples("Push to the main branch")), 0.75);
        assert_eq!(likeness(&one, &triples("Ask first.")), 0.0);
    }
}
