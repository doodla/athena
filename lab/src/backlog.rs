//! A stand-in for tasks-axi, the program that keeps firstmate's backlog and is not part of firstmate.
//!
//! It does what firstmate's scripts ask of it, on the same file `data/backlog.md` with the same three sections, and it
//! answers in the words those scripts read. That contract is taken from the scripts and from firstmate's own tests. So
//! a run with it shows what firstmate does to a backlog, and nothing about the real tasks-axi.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde_json::json;

/// A file in the user's home. It names a command that is to fail, as with a broken backlog.
pub const FAILS: &str = "backlog-fails";

const SECTIONS: [(&str, &str); 3] = [("in_flight", "## In flight"), ("queued", "## Queued"), ("done", "## Done")];
/// The notes in round brackets after a title, in the order they are written.
const NOTES: [&str; 8] = ["blocked-by", "repo", "kind", "hold", "hold-kind", "pr", "report", "note"];

const HELP: &str = "usage: tasks-axi add|start|done|reopen|hold|unhold|update|show|list|ready <id> ...\n\
                    tasks-axi hold <id> --reason <text> --kind captain [--until <date>]\n\
                    tasks-axi update <id> [--body-file <file>] [--archive-body]\ntasks-axi mv [<id>...]";

#[derive(Clone, Default, Debug, PartialEq)]
struct Row {
    state: String,
    id: String,
    title: String,
    notes: Vec<(String, String)>,
    body: Vec<String>,
}

impl Row {
    fn note(&self, name: &str) -> &str {
        self.notes.iter().find(|(n, _)| n == name).map_or("", |(_, value)| value)
    }

    fn set(&mut self, name: &str, value: &str) {
        self.notes.retain(|(n, _)| n != name);
        if !value.is_empty() {
            self.notes.push((name.into(), value.into()));
        }
    }
}

fn parse(text: &str) -> Vec<Row> {
    let (mut rows, mut state) = (Vec::<Row>::new(), "");
    for line in text.lines() {
        if let Some((name, _)) = SECTIONS.iter().find(|(_, title)| *title == line) {
            state = name;
        } else if let Some((id, rest)) = line.strip_prefix("- [").and_then(|l| l.get(3..)?.split_once(" - ")) {
            let mut row = Row { state: state.into(), id: id.into(), title: rest.into(), ..Row::default() };
            while let Some((title, name, value)) = last_note(&row.title) {
                row.notes.insert(0, (name, value));
                row.title = title;
            }
            rows.push(row);
        } else if let (Some(text), Some(row)) = (line.strip_prefix("  "), rows.last_mut()) {
            row.body.push(text.into());
        }
    }
    rows
}

fn last_note(text: &str) -> Option<(String, String, String)> {
    let (title, note) = text.strip_suffix(')')?.rsplit_once(" (")?;
    let (name, value) = note.split_once(": ").filter(|(name, _)| NOTES.contains(name))?;
    Some((title.into(), name.into(), value.into()))
}

fn print(rows: &[Row]) -> String {
    let mut out = String::new();
    for (state, title) in SECTIONS {
        out += &format!("{title}\n");
        for row in rows.iter().filter(|r| r.state == state) {
            out += &format!("- [{}] {} - {}", if state == "done" { "x" } else { " " }, row.id, row.title);
            for name in NOTES.iter().filter(|n| !row.note(n).is_empty()) {
                out += &format!(" ({name}: {})", row.note(name));
            }
            out.push('\n');
            row.body.iter().for_each(|line| out += &format!("  {line}\n"));
        }
        out.push('\n');
    }
    out
}

fn blocked(row: &Row, rows: &[Row]) -> bool {
    rows.iter().any(|other| other.id == row.note("blocked-by") && other.state != "done")
}

fn show(row: &Row, rows: &[Row]) -> String {
    let yes = |is: bool| if is { "yes" } else { "no" };
    let or = |text: &str| if text.is_empty() { "\"-\"".to_owned() } else { text.to_owned() };
    format!(
        "task:\n  id: {}\n  title: {}\n  state: {}\n  held: {}\n  blocked: {}\n  kind: {}\n  repo: {}\n  hold_kind: {}\n  hold_reason: {}\n  body: {}",
        row.id,
        row.title,
        row.state,
        yes(!row.note("hold").is_empty() && row.state != "done"),
        yes(blocked(row, rows)),
        or(row.note("kind")),
        or(row.note("repo")),
        or(row.note("hold-kind")),
        or(row.note("hold")),
        json!(row.body.join("\n"))
    )
}

pub fn run(args: &[&str]) -> Result<()> {
    if args == ["--version"] {
        println!("0.2.6");
        return Ok(());
    }
    if args.contains(&"--help") {
        println!("{HELP}");
        return Ok(());
    }
    let (verb, rest) = args.split_first().context("the lab's tasks-axi needs a command")?;
    let sign = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(FAILS);
    if std::fs::read_to_string(sign).is_ok_and(|v| v == *verb) {
        bail!("the lab made tasks-axi {verb} fail");
    }
    let option = |name: &str| rest.iter().position(|a| *a == name).and_then(|at| rest.get(at + 1)).copied();
    let file = option("--file").map(PathBuf::from).or_else(|| std::env::var_os("TASKS_AXI_FILE").map(PathBuf::from));
    let file = file.unwrap_or_else(|| "data/backlog.md".into());
    let mut rows = parse(&fs::read_to_string(&file)?);
    if matches!(*verb, "list" | "ready") {
        let wanted = option("--state").unwrap_or("");
        let found: Vec<&Row> = rows
            .iter()
            .filter(|r| match (*verb, wanted) {
                ("ready", _) => r.state == "queued" && r.note("hold").is_empty() && !blocked(r, &rows),
                (_, "held") => r.state != "done" && !r.note("hold").is_empty(),
                (_, state) => {
                    (state.is_empty() || r.state == state) && (!rest.contains(&"--blocked") || blocked(r, &rows))
                }
            })
            .collect();
        println!("{}[{}]{{id,state,title}}:", if *verb == "ready" { "ready" } else { "tasks" }, found.len());
        found.iter().for_each(|r| println!("  {},{},{}", r.id, r.state, r.title));
        return Ok(());
    }
    let id = *rest.first().context("which task?")?;
    let at = rows.iter().position(|r| r.id == id);
    if *verb == "add" {
        let mut row = Row { state: "queued".into(), id: id.into(), ..Row::default() };
        row.title = (*rest.get(1).context("no title")?).to_owned();
        for name in ["repo", "kind", "blocked-by"] {
            row.set(name, option(&format!("--{name}")).unwrap_or(""));
        }
        row.body = option("--body").unwrap_or("").lines().map(str::to_owned).collect();
        rows.push(row);
    } else {
        let Some(at) = at else {
            println!("error: no task {id}\ncode: NOT_FOUND");
            std::process::exit(1);
        };
        if *verb == "show" {
            println!("{}", show(&rows[at], &rows));
            return Ok(());
        }
        let row = &mut rows[at];
        for name in ["pr", "report", "note"] {
            if let Some(value) = option(&format!("--{name}")) {
                row.set(name, value);
            }
        }
        match *verb {
            "start" => row.state = "in_flight".into(),
            "done" => row.state = "done".into(),
            "reopen" => row.state = "queued".into(),
            "hold" => {
                row.set("hold", option("--reason").context("no reason")?);
                row.set("hold-kind", option("--kind").unwrap_or(""));
            }
            "unhold" => ["hold", "hold-kind"].iter().for_each(|name| row.set(name, "")),
            "update" => {
                if let Some(body) = option("--body-file") {
                    row.body = fs::read_to_string(body)?.lines().map(str::to_owned).collect();
                }
            }
            _ => bail!("the lab's tasks-axi knows no {verb}"),
        }
    }
    let new = file.with_extension("new");
    fs::write(&new, print(&rows))?;
    Ok(fs::rename(new, file)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backlog_reads_back_as_it_was_written() {
        let text = "## In flight\n\n## Queued\n- [ ] a - Paint (the shed) (repo: shed) (kind: ship) (hold: which colour?) (hold-kind: captain)\n  First.\n  \n  Third.\n- [ ] b - Dry it (blocked-by: a)\n\n## Done\n- [x] c - Buy paint (note: local main)\n\n";
        let rows = parse(text);
        assert_eq!(rows[0].title, "Paint (the shed)");
        assert_eq!(rows[0].note("hold"), "which colour?");
        assert!(blocked(&rows[1], &rows) && !blocked(&rows[0], &rows));
        assert!(show(&rows[0], &rows).contains("\n  state: queued\n  held: yes\n  blocked: no\n"));
        assert!(show(&rows[0], &rows).ends_with(r#"body: "First.\n\nThird.""#));
        assert_eq!(print(&rows), text);
    }
}
