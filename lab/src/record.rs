//! What a scene saw, in the form the study cites.

use std::sync::Mutex;

use serde_json::{Value, json};

pub struct Record {
    scene: &'static str,
    /// Paths and numbers that differ between runs and say nothing.
    root: String,
    seen: Mutex<Vec<Value>>,
}

impl Record {
    pub fn new(scene: &'static str, root: &std::path::Path) -> Self {
        Self { scene, root: root.to_string_lossy().into_owned(), seen: Mutex::default() }
    }

    /// One observation: the claims it bears on, whether it fits them, what happened, and the evidence for it.
    pub fn saw(&self, claims: &str, fits: bool, what: &str, evidence: &str) {
        let evidence: Vec<String> = evidence.replace(&self.root, "<lab>").trim().lines().map(str::to_owned).collect();
        let mut seen = self.seen.lock().unwrap();
        let id = format!("{}-{}", self.scene, seen.len() + 1);
        eprintln!("{} {id} [{claims}] {what}", if fits { "  as read " } else { "DIFFERENT " });
        if !fits {
            eprintln!("{}", evidence.join("\n"));
        }
        seen.push(json!({
            "id": id, "at": jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string(),
            "claims": claims.split(' ').filter(|c| !c.is_empty()).collect::<Vec<_>>(),
            "fits": fits, "what": what, "evidence": evidence,
        }));
    }

    pub fn done(self) -> Vec<Value> {
        self.seen.into_inner().unwrap()
    }
}

/// The lines of `text` that hold any of `parts`, each at most once.
pub fn lines(text: &str, parts: &[&str]) -> String {
    let mut found: Vec<&str> = vec![];
    for line in text.lines().filter(|l| parts.iter().any(|p| l.contains(p))) {
        if !found.contains(&line) {
            found.push(line);
        }
    }
    found.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_observation_names_no_path_of_the_machine() {
        let record = Record::new("restart", std::path::Path::new("/tmp/lab-1/restart"));
        record.saw("c1 c2", true, "It started.", "saved to /tmp/lab-1/restart/home/state\n");
        let seen = record.done();
        assert_eq!(seen[0]["id"], "restart-1");
        assert_eq!(seen[0]["claims"], json!(["c1", "c2"]));
        assert_eq!(seen[0]["evidence"], json!(["saved to <lab>/home/state"]));
    }

    #[test]
    fn lines_are_quoted_once_and_in_order() {
        assert_eq!(lines("b one\na two\nb one\nc three", &["one", "three"]), "b one\nc three");
    }
}
