//! The living critique ledger (OLY-B-S6-01): `docs/critique-ledger.toml` holds critiques, improvements and open
//! questions as `[[entry]]` tables, and this module parses it strictly and checks the standard.
//!
//! The parser rejects unknown keys, kinds and statuses, blank fields, duplicate ids and an `entry` that is not an
//! array of tables. The standard ([`check_standard`]) needs every kind present and at least one entry about
//! Athena itself, so Athena is critiqued like the others. A pure function over text; not wired into any command.

use std::collections::BTreeSet;
use toml_edit::{DocumentMut, Item};

/// The kinds an entry may have.
pub const KINDS: [&str; 3] = ["critique", "improvement", "open_question"];
/// The statuses an entry may have.
pub const STATUSES: [&str; 3] = ["open", "addressed", "dropped"];
/// The subject that marks an entry about Athena itself.
pub const ATHENA_SUBJECT: &str = "athena";
const FIELDS: [&str; 6] = ["id", "kind", "subject", "status", "text", "source"];

/// One ledger entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub kind: String,
    pub subject: String,
    pub status: String,
    pub text: String,
    pub source: String,
}

/// Why a ledger was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LedgerError {
    #[error("the ledger is not valid TOML: {0}")]
    Toml(String),
    #[error("`entry` must be an array of tables")]
    EntryNotArray,
    #[error("the ledger has no entries")]
    Empty,
    #[error("entry {index}: unknown key `{key}`")]
    UnknownKey { index: usize, key: String },
    #[error("entry {index}: `{field}` is missing or not a string")]
    MissingField { index: usize, field: &'static str },
    #[error("entry {index}: `{field}` is blank")]
    Blank { index: usize, field: &'static str },
    #[error("entry {index}: unknown kind `{kind}`")]
    BadKind { index: usize, kind: String },
    #[error("entry {index}: unknown status `{status}`")]
    BadStatus { index: usize, status: String },
    #[error("duplicate id `{0}`")]
    DuplicateId(String),
}

/// A problem with the ledger as a whole, not with one entry.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum StandardError {
    #[error("no entry of kind `{0}`")]
    MissingKind(&'static str),
    #[error("no entry has subject `athena`: Athena is not critiqued")]
    NoAthenaEntry,
}

/// Parses and validates the ledger text.
pub fn parse(text: &str) -> Result<Vec<Entry>, LedgerError> {
    let doc: DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| LedgerError::Toml(e.to_string()))?;
    let Some(item) = doc.get("entry") else {
        return Err(LedgerError::Empty);
    };
    let tables = item
        .as_array_of_tables()
        .ok_or(LedgerError::EntryNotArray)?;
    let mut entries = Vec::new();
    let mut ids = BTreeSet::new();
    for (index, table) in tables.iter().enumerate() {
        for (key, _) in table.iter() {
            if !FIELDS.contains(&key) {
                return Err(LedgerError::UnknownKey {
                    index,
                    key: key.to_string(),
                });
            }
        }
        let get = |field: &'static str| -> Result<String, LedgerError> {
            let value = match table.get(field) {
                Some(Item::Value(v)) => v.as_str(),
                _ => None,
            }
            .ok_or(LedgerError::MissingField { index, field })?;
            if value.trim().is_empty() {
                return Err(LedgerError::Blank { index, field });
            }
            Ok(value.to_string())
        };
        let entry = Entry {
            id: get("id")?,
            kind: get("kind")?,
            subject: get("subject")?,
            status: get("status")?,
            text: get("text")?,
            source: get("source")?,
        };
        if !KINDS.contains(&entry.kind.as_str()) {
            return Err(LedgerError::BadKind {
                index,
                kind: entry.kind,
            });
        }
        if !STATUSES.contains(&entry.status.as_str()) {
            return Err(LedgerError::BadStatus {
                index,
                status: entry.status,
            });
        }
        if !ids.insert(entry.id.clone()) {
            return Err(LedgerError::DuplicateId(entry.id));
        }
        entries.push(entry);
    }
    if entries.is_empty() {
        return Err(LedgerError::Empty);
    }
    Ok(entries)
}

/// The standard: every kind is present and at least one entry is about Athena.
pub fn check_standard(entries: &[Entry]) -> Result<(), StandardError> {
    for kind in KINDS {
        if !entries.iter().any(|e| e.kind == kind) {
            return Err(StandardError::MissingKind(kind));
        }
    }
    if !entries.iter().any(|e| e.subject == ATHENA_SUBJECT) {
        return Err(StandardError::NoAthenaEntry);
    }
    Ok(())
}
