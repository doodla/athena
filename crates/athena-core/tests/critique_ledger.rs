//! OLY-B-S6-01: a living, machine-readable critique ledger. The mechanism is
//! `crates/athena-core/src/critique_ledger.rs` and `docs/critique-ledger.toml`; this test shows it.

use athena_core::critique_ledger::{LedgerError, StandardError, check_standard, parse};
use athena_core::hestia::{measure_problem, parse_spec, spec_gaps};
use std::path::Path;

const TEST_COMMAND: &str = "cargo test -p athena-core --test critique_ledger";
const REQUIREMENT: &str = "OLY-B-S6-01";

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("file reads")
}

fn entry(id: &str, kind: &str, subject: &str) -> String {
    format!(
        "[[entry]]\nid = \"{id}\"\nkind = \"{kind}\"\nsubject = \"{subject}\"\nstatus = \"open\"\ntext = \"t\"\nsource = \"s\"\n"
    )
}

fn full() -> String {
    [
        entry("a", "critique", "athena"),
        entry("b", "improvement", "x"),
        entry("c", "open_question", "x"),
    ]
    .join("\n")
}

#[test]
fn the_real_ledger_parses_and_meets_the_standard() {
    let entries = parse(&read("../../docs/critique-ledger.toml")).expect("ledger parses");
    check_standard(&entries).expect("ledger meets the standard");
}

#[test]
fn a_non_array_entry_is_refused_without_an_index() {
    for text in ["entry = 1\n", "[entry]\nid = \"a\"\n"] {
        let err = parse(text).unwrap_err();
        assert_eq!(err, LedgerError::EntryNotArray, "{text}");
        assert!(!err.to_string().contains("entry 0"), "{err}");
    }
}

#[test]
fn a_valid_ledger_parses() {
    assert_eq!(parse(&full()).unwrap().len(), 3);
}

#[test]
fn a_duplicate_id_is_refused() {
    let text = format!("{}\n{}", full(), entry("a", "critique", "x"));
    assert_eq!(parse(&text), Err(LedgerError::DuplicateId("a".into())));
}

#[test]
fn a_bad_kind_status_or_key_is_refused() {
    assert!(matches!(
        parse(&entry("a", "rant", "x")),
        Err(LedgerError::BadKind { .. })
    ));
    let bad_status = entry("a", "critique", "x").replace("\"open\"", "\"maybe\"");
    assert!(matches!(
        parse(&bad_status),
        Err(LedgerError::BadStatus { .. })
    ));
    let extra = format!("{}severity = \"high\"\n", entry("a", "critique", "x"));
    assert!(matches!(parse(&extra), Err(LedgerError::UnknownKey { .. })));
}

#[test]
fn blank_text_and_empty_input_are_refused() {
    let blank = entry("a", "critique", "x").replace("text = \"t\"", "text = \"  \"");
    assert!(matches!(parse(&blank), Err(LedgerError::Blank { .. })));
    assert_eq!(parse(""), Err(LedgerError::Empty));
    assert!(matches!(parse("entry = ["), Err(LedgerError::Toml(_))));
}

#[test]
fn the_standard_needs_an_athena_entry_and_every_kind() {
    let no_athena = parse(
        &[
            entry("a", "critique", "x"),
            entry("b", "improvement", "x"),
            entry("c", "open_question", "x"),
        ]
        .join("\n"),
    )
    .unwrap();
    assert_eq!(
        check_standard(&no_athena),
        Err(StandardError::NoAthenaEntry)
    );
    let no_question = parse(
        &[
            entry("a", "critique", "athena"),
            entry("b", "improvement", "x"),
        ]
        .join("\n"),
    )
    .unwrap();
    assert_eq!(
        check_standard(&no_question),
        Err(StandardError::MissingKind("open_question"))
    );
}

#[test]
fn spec_entry_has_a_real_mechanism() {
    let requirements = parse_spec(&read("../../docs/spec.toml")).expect("docs/spec.toml parses");
    let r = requirements
        .iter()
        .find(|r| r.id == REQUIREMENT)
        .expect("docs/spec.toml has OLY-B-S6-01");
    assert_ne!(r.mechanism, "none");
    assert!(
        r.mechanism
            .contains("crates/athena-core/src/critique_ledger.rs")
    );
    assert!(r.mechanism.contains("docs/critique-ledger.toml"));
    assert_eq!(r.owner, "Athena");
    assert_eq!(measure_problem(&r.measure), None, "{}", r.measure);
    assert!(r.measure.contains(TEST_COMMAND), "{}", r.measure);
    assert!(r.measure.trim_end().ends_with("status: not shown"));
    assert!(!spec_gaps(&requirements).iter().any(|g| g.id == REQUIREMENT));
}
