//! Evidence, survey, history-fixture, environment and design checks on a reading.

use super::*;

/// Phrases that make the producer's own account the evidence for a criterion. Each is a whole-word
/// phrase, lowercase, with a straight apostrophe.
pub(super) const REPORT_NOUNS: [&str; 5] = ["report", "summary", "claims", "statement", "account"];
pub(super) const PRODUCER_VERBS: [&str; 12] = [
    "states",
    "confirms",
    "says",
    "lists",
    "reports",
    "claims",
    "attests",
    "declares",
    "notes",
    "describes",
    "asserts",
    "writes",
];
pub(super) const REPORT_VERBS: [&str; 13] = [
    "lists",
    "states",
    "confirms",
    "says",
    "shows",
    "names",
    "records",
    "claims",
    "mentions",
    "notes",
    "describes",
    "cites",
    "includes",
];

/// Whether `text` contains `phrase` as whole words.
pub(super) fn has_phrase(text: &str, phrase: &str) -> bool {
    text.match_indices(phrase).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + phrase.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// The phrase that makes a criterion rest on the producer's own account, if it has one. Matching is on
/// lowercase text with curly apostrophes made straight and runs of white space made single spaces.
pub(super) fn producer_evidence_phrase(criterion: &str) -> Option<String> {
    let text = criterion
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}'], "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut phrases: Vec<String> = Vec::new();
    for noun in REPORT_NOUNS {
        phrases.push(format!("producer's {noun}"));
        phrases.push(format!("producers' {noun}"));
        phrases.push(format!("producer {noun}"));
        phrases.push(format!("{noun} from the producer"));
        phrases.push(format!("{noun} of the producer"));
        phrases.push(format!("{noun} by the producer"));
    }
    for verb in PRODUCER_VERBS {
        phrases.push(format!("the producer {verb}"));
        phrases.push(format!("producer {verb}"));
    }
    for verb in REPORT_VERBS {
        phrases.push(format!("the report {verb}"));
    }
    phrases.push("according to the producer".into());
    phrases.push("reported by the producer".into());
    phrases.into_iter().find(|p| has_phrase(&text, p))
}

/// Refuses a reading whose acceptance criterion rests on the producer's own report, summary, claims or
/// statement as its evidence.
///
/// Root cause this check removes: criteria were written without a defined list of what the verifier can
/// observe (the candidate diff, the repository snapshot, the recorded check output, and the commands it is
/// allowed to run), and nothing compared the evidence a criterion requires with that list. A criterion such
/// as "the producer's report lists the caller-check Grep" can only be satisfied by something the verifier
/// never sees, so it was accepted and then could not be judged. Jobs 20261027-004517-gk9e,
/// 20261027-011733-vrsk, 20261027-012938-yckz, 20261026-232402-6qme and 20261026-232423-hvyb each failed that
/// way. The list is now the reader's brief ("What the verifier can run") and this check enforces it where
/// criteria are first fixed, for every reading with a capability, first attempt or retry.
///
/// The error names each refused criterion by number and text and says to restate it as a command or Grep the
/// verifier can run, or a file in the snapshot.
pub fn check_criteria_evidence(reading: &Reading) -> Result<()> {
    if reading.capability.is_none() {
        return Ok(());
    }
    let refused: Vec<String> = reading
        .acceptance_criteria
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            producer_evidence_phrase(&c.text)
                .map(|phrase| format!("criterion {} ({:?}) cites {phrase:?}", i + 1, c.text))
        })
        .collect();
    if refused.is_empty() {
        return Ok(());
    }
    bail!(
        "the reading was refused because {}; the verifier sees the candidate diff, the repository snapshot and \
         the recorded check output, never the producer's report, summary, claims or statement, so a criterion \
         that rests on them cannot be judged; restate each as a command or Grep the verifier can run, or a \
         file in the snapshot",
        refused.join("; and ")
    )
}

/// The assumptions of a reading, trimmed, whatever their wording. `Code survey:` is the usual label, but the
/// label is not required: [`check_code_survey`] reads an assumption by what it names, not by how it starts.
pub(super) fn survey_assumptions(reading: &Reading) -> Vec<&str> {
    reading.assumptions.iter().map(|a| a.trim()).collect()
}

/// Whether `text` names a path under `crates/`: `crates/` followed by a letter or digit.
pub(super) fn names_crates_path(text: &str) -> bool {
    text.match_indices("crates/").any(|(at, marker)| {
        text[at + marker.len()..]
            .chars()
            .next()
            .is_some_and(char::is_alphanumeric)
    })
}

/// Whether the deliverable adds or changes a record or data file under `crates/`: it is created there with a
/// data extension (not a `Cargo.toml`) or under a `records` or `data` directory, or it is a `records.rs`.
/// Only the deliverable list is read, never a criterion, so a criterion that says `records/` is not changed
/// triggers nothing.
pub(super) fn is_record_or_data_deliverable(d: &Deliverable) -> bool {
    if !d.path.starts_with("crates/") {
        return false;
    }
    let mut parts = d.path.split('/');
    let file = parts.next_back().unwrap_or("");
    if file == "records.rs" {
        return true;
    }
    if d.action != DeliverableAction::Create || file == "Cargo.toml" {
        return false;
    }
    let data_extension = file.rsplit_once('.').is_some_and(|(_, ext)| {
        ["json", "jsonl", "ndjson", "toml", "yaml", "yml", "csv"].contains(&ext)
    });
    data_extension
        || d.path
            .split('/')
            .any(|part| part == "records" || part == "data")
}

/// Whether a survey names evidence that a new record or data file is accepted: `check_record_file`,
/// `AnyRecord`, or a round-trip test (an identifier with `round_trip` or `roundtrip`, or a path with
/// `round-trip`). A bare word such as "allow-list" or "round-trip" in prose is not evidence.
pub(super) fn names_record_evidence(survey: &str) -> bool {
    survey
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '/')))
        .any(|token| {
            let lower = token.to_lowercase();
            token == "check_record_file"
                || token == "AnyRecord"
                || lower.contains("round_trip")
                || lower.contains("roundtrip")
                || (lower.contains("round-trip") && token.contains('/'))
        })
}

/// Refuses a reading that changes code or tests with a behavior criterion and carries no code survey: an
/// assumption that names a `crates/` path. The usual wording is `Code survey: crates/...`, but the label is not
/// required and a missing label is never a reason to refuse. A reading that also adds a record or data
/// file under `crates/` (or changes a `records.rs`) must have a survey that names `check_record_file`,
/// `AnyRecord`, or a round-trip test.
///
/// Root cause this check removes: the reading stage designs storage, override and test seams from a general
/// idea of the feature, without surveying what the records validation accepts or where resolution and probing
/// happen in the code. Jobs 20261028-055601-hg0n and 20261028-082151-67fa each began from a reading that
/// fixed its seams that way, and introspections 20261028-055651-dhh0 and 20261028-082240-77as traced both to
/// the missing survey. Reader briefs now ask for the survey (`CODE_SURVEY_GUIDE` in athena-context), and this
/// check enforces it where readings are accepted. It costs no model call, and it reads the assumptions and
/// the deliverable list, never the repository.
///
/// It applies when the reading has a capability and no question, its class of work is `code` or `tests`, and
/// at least one criterion is a behavior criterion. A docs reading, a decline, a question and a reading with
/// only content criteria need no survey.
///
/// Decision D195 relaxed this check: it used to refuse a reading whose survey did not start with the
/// `Code survey:` label, which refused work for wording and not for a missing survey. It now refuses fewer
/// readings, and every reading it accepted before it still accepts. The job that relaxed it declared 0% of
/// newly refused readings, which the replay of accepted readings (`replay`) measures at verification. What
/// stays refused is the content gap: no assumption names a `crates/` path, or a new record file has no
/// named evidence.
///
/// The error names the missing survey or the missing evidence and tells the reader what to write.
pub fn check_code_survey(reading: &Reading) -> Result<()> {
    if !changes_code_with_behavior_criterion(reading) {
        return Ok(());
    }
    let surveys: Vec<&str> = survey_assumptions(reading)
        .into_iter()
        .filter(|s| names_crates_path(s))
        .collect();
    if surveys.is_empty() {
        bail!(
            "the reading was refused because it changes {} with a behavior criterion but no assumption names a \
             crates/ path, so the criteria look designed from a general idea of the feature and not from the \
             code. Read the code, then add an assumption (usually `Code survey:`, but any wording counts) that \
             names the crates/ paths you read: the entry point and the order of resolution and probing, what \
             the records validation allow-list accepts, and how the property is measured directly",
            reading.class_of_work
        );
    }
    let new_records: Vec<&str> = reading
        .deliverables
        .iter()
        .filter(|d| is_record_or_data_deliverable(d))
        .map(|d| d.path.as_str())
        .collect();
    if !new_records.is_empty() && !surveys.iter().any(|s| names_record_evidence(s)) {
        bail!(
            "the reading was refused because it adds or changes a record or data file ({}) but no assumption \
             that names a crates/ path (the `Code survey:` line) names what accepts it; name `check_record_file`, `AnyRecord` or a round-trip test \
             by its function name or path, as read in the records validation, not the word allow-list alone",
            new_records.join(", ")
        );
    }
    Ok(())
}

/// Whether the reading is a change reading the code checks apply to: it has a capability and no question, its
/// class of work is `code` or `tests`, and at least one criterion is a behavior criterion. One definition for
/// [`check_code_survey`] and [`check_history_fixture`], so the two gates cannot drift.
pub(super) fn changes_code_with_behavior_criterion(reading: &Reading) -> bool {
    reading.capability.is_some()
        && reading.question.is_none()
        && matches!(reading.class_of_work.as_str(), "code" | "tests")
        && reading
            .acceptance_criteria
            .iter()
            .any(|c| c.kind == CriterionKind::Behavior)
}

/// Phrases and function names that mark a criterion as a rule on how commits are classified, or on what the
/// history or attribution check accepts. Matched with [`has_phrase`] on lowercase text, so a hyphen or an
/// underscore next to a phrase counts as a word boundary (`trailer-x` and `trailer_x` match, `trailing` does
/// not). No file path is in the list and neither is the bare word `landing`: a change to the landing queue, to
/// the timing of a landing or to the CI wait names neither a commit shape nor a classification.
pub(super) const HISTORY_RULE_PHRASES: [&str; 15] = [
    "commit shape",
    "commit shapes",
    "commit-shape",
    "pr_commits",
    "classify_commit",
    "classify_pre_merge",
    "history check",
    "attribution check",
    "records-only commit",
    "records only commit",
    "trailer",
    "trailers",
    "--history",
    "--attribution",
    "--pr-head",
];

/// The shapes a criterion must name together to count as a realistic-branch fixture, each with the spellings
/// accepted. A criterion names the shape when it holds any one spelling as whole words.
pub(super) const HISTORY_FIXTURE_SHAPES: [&[&str]; 5] = [
    &["realistic"],
    &["fixture", "fixtures"],
    &["intervention commit", "intervention commits"],
    &[
        "records-only commit",
        "records-only commits",
        "records only commit",
        "records only commits",
    ],
    &["job landing", "job landings", "job's landing"],
];

/// Lowercase text with curly apostrophes made straight and runs of white space made single spaces.
pub(super) fn straight_lowercase(text: &str) -> String {
    text.to_lowercase()
        .replace(['\u{2019}', '\u{2018}'], "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Refuses a code or tests reading with a behavior criterion that states a rule on commit classification, the
/// history check or the attribution check, unless a behavior criterion also names a realistic-branch fixture
/// that holds an intervention commit, a records-only commit and the job landing.
///
/// Root cause this check removes: landing, history and attribution rules are derived from the happy-path
/// commit shape, the job's own commits, and not from every shape the real branch holds. The only guard was
/// prose in the planner and critic prompts, so a reading could fix criteria that never required a branch with
/// more than the job's commits. Jobs 20261024-153908-1rve, 20261024-154552-e65v and 20261025-012657-hac3 each
/// began that way: a classification or trailer rule was demonstrated on job commits only, and the missing
/// shapes (an intervention commit, a records-only commit, the retry-after-block landing) surfaced as
/// findings in verification or after landing. Introspections 20261024-154443-51wt, 20261024-161503-q0pp and
/// 20261025-012736-2q6w traced all three to it. The fix is not another change to `pr_commits` or to the trailer
/// cutover, which are the instances: those would leave the next landing rule free to be tested on job commits
/// only. It sits where readings are accepted, the one seam every reading passes, so the property is enforced
/// by mechanism and not by prose.
///
/// It reads the [`Reading`] only: no model call, no repository, no records and no network. It applies under
/// the gate of [`check_code_survey`] (a capability, no question, class `code` or `tests`, a behavior
/// criterion). It then looks for a trigger in the text of any criterion: one of the [`HISTORY_RULE_PHRASES`]
/// (`commit shape`, `pr_commits`, `classify_commit`, `history check`, `trailer`, `--history` and the like),
/// matched as whole words on lowercase text with `has_phrase`. File paths do not trigger it, so a job on
/// `land.rs` about the queue or the CI baseline is not refused, and neither is a survey assumption that only
/// names a function the change reads. The reading is accepted when one behavior criterion names `realistic`,
/// `fixture`, an `intervention commit`, a `records-only commit` and the `job landing`, in any of the
/// spellings of [`HISTORY_FIXTURE_SHAPES`].
///
/// Limits: the match is lexical, with no reading of negation, so a criterion that says a trailer is not
/// written still triggers it. The check enforces those three shapes. The retry-after-block landing and any
/// other shape the branch produces is not enforced; the planner's commit-shape table and the critic remain
/// the guard for them, and the refusal text asks the reader to name them. There is no reader rule line for
/// this check: this reading decided not to grow reader-facing text, and the rule list lives in `briefs.rs`,
/// which it does not change. The reader gets the refusal text, with an example criterion, on its immediate
/// second read.
///
/// This check refuses more readings; the higher refusal rate is intended. A replay of accepted readings
/// (`replay`) holds a job that newly refuses more than 10% unless the job's criteria declare a share. Declared
/// here: expected 4% of newly refused readings. That is an estimate, not measured: about 8 of the last 200
/// commits changed classification, history or attribution behavior, and the replay at verification measures
/// the real share.
///
/// The error names the matched phrase and tells the reader what to add.
pub fn check_history_fixture(reading: &Reading) -> Result<()> {
    if !changes_code_with_behavior_criterion(reading) {
        return Ok(());
    }
    let texts: Vec<(CriterionKind, String)> = reading
        .acceptance_criteria
        .iter()
        .map(|c| (c.kind, straight_lowercase(&c.text)))
        .collect();
    let Some(matched) = texts.iter().find_map(|(_, text)| {
        HISTORY_RULE_PHRASES
            .iter()
            .find(|phrase| has_phrase(text, phrase))
    }) else {
        return Ok(());
    };
    let names_fixture = texts.iter().any(|(kind, text)| {
        *kind == CriterionKind::Behavior
            && HISTORY_FIXTURE_SHAPES
                .iter()
                .all(|spellings| spellings.iter().any(|s| has_phrase(text, s)))
    });
    if names_fixture {
        return Ok(());
    }
    bail!(
        "the reading was refused because a criterion states a rule on commit classification, the history \
         check or the attribution check (it names \"{matched}\") but no behavior criterion names a \
         realistic-branch fixture; a rule tested only on the job's own commits misses the other commit shapes \
         the real branch holds. Add a behavior criterion that runs a test on a realistic-branch fixture with \
         at least one intervention commit, one records-only commit and the job landing, for example: \"Run \
         `cargo test -p <crate> <filter>`: on a realistic-branch fixture with an intervention commit, a \
         records-only commit and the job landing, the rule classifies each as intended\". Also name every \
         other shape the branch produces that the rule touches, such as a retry-after-block landing"
    )
}

/// Phrases that name a measure Athena computes from its own records. Matched with [`has_phrase`] on lowercase
/// text in which a hyphen or an underscore reads as a space, so `landing-time` and `check_durations` match.
/// Bare `time spent` and bare `throughput` are not in the list: they are ordinary words (`time spent waiting
/// for CI`, drain throughput), so the measure is named by `unlanded time spent`, `time spent per job` or the
/// records phrases of `throughput` below.
pub(super) const RECORDS_MEASURE_PHRASES: &[&str] = &[
    "keep rule",
    "planning cost",
    "planning costs",
    "refusal rate",
    "refusal rates",
    "refusal count",
    "refusal counts",
    "refusal share",
    "check duration",
    "check durations",
    "landing time",
    "landing times",
    "landed time",
    "wasted work",
    "unlanded time spent",
    "time spent per job",
    "throughput section",
    "throughput review",
    "throughput figure",
    "throughput figures",
    "throughput measure",
    "throughput measures",
    "throughput status",
];

/// The identifier of a measure in `status/throughput.rs`. Matched on text in which only a hyphen reads as a
/// space, so the underscore keeps it apart from the English phrase `time spent`.
pub(super) const RECORDS_MEASURE_IDENTIFIERS: &[&str] = &["time_spent"];

/// Modules that compute the figures `status` prints from the records: throughput and wasted work in the
/// first, planning cost and the keep rule in the second. `records/throughput.rs` in `athena-data` is not
/// here: it holds record types and computes nothing.
pub(super) const RECORDS_MEASURE_PATHS: &[&str] = &[
    "crates/athena-core/src/status/throughput.rs",
    "crates/athena-core/src/status/planning.rs",
];

/// What a criterion must name to run a records measure against the real records.
pub(super) const REAL_RECORDS_PHRASES: &[&str] = &["real records"];

/// Sources of an expected range that do not depend on the code under change. `status --snapshot` is not one:
/// it prints the figure the change computes. `git log` is also a located source for [`check_environment_reach`],
/// which then asks for an `Environment:` assumption; `history.json` and the others are not.
pub(super) const INDEPENDENT_SOURCE_PHRASES: &[&str] = &[
    "git log",
    "history.json",
    "commit times",
    "recorded check durations",
    "recorded durations",
    "landing record timestamps",
];

/// What a criterion must name so the real output is compared with something other than itself.
pub(super) const EXPECTED_RANGE_PHRASES: &[&str] = &["expected range"];

/// The sentence a refusal-rule criterion carries by design (`CODE_SURVEY_GUIDE` asks for it). It is removed
/// before the measure phrases are searched, so declaring a higher refusal rate triggers nothing.
const RECORDS_MEASURE_DECLARATION: &str = "higher refusal rate is intended";

/// The two lowercase forms of `text` that [`check_records_measure`] searches: hyphens and underscores read as
/// spaces (for the phrase list, with the declared-intended sentence removed), and only hyphens read as spaces
/// (for the identifiers).
fn records_measure_forms(text: &str) -> (String, String) {
    fn squash(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    let base = straight_lowercase(text);
    let words = squash(&base.replace(['-', '_'], " ")).replace(RECORDS_MEASURE_DECLARATION, " ");
    (words, squash(&base.replace('-', " ")))
}

/// What names a records-computed measure in the reading, if anything: a phrase or identifier in the summary or
/// a criterion (a criterion that declares `newly refused` readings is not searched), or a created or modified
/// deliverable that computes the figures.
fn records_measure_trigger(reading: &Reading) -> Option<String> {
    let mut texts: Vec<&str> = vec![reading.summary.as_str()];
    texts.extend(
        reading
            .acceptance_criteria
            .iter()
            .filter(|c| !straight_lowercase(&c.text).contains("newly refused"))
            .map(|c| c.text.as_str()),
    );
    for text in texts {
        let (words, identifiers) = records_measure_forms(text);
        if let Some(phrase) = RECORDS_MEASURE_PHRASES
            .iter()
            .find(|phrase| has_phrase(&words, phrase))
        {
            return Some(format!("it names \"{phrase}\""));
        }
        if let Some(identifier) = RECORDS_MEASURE_IDENTIFIERS
            .iter()
            .find(|identifier| has_phrase(&identifiers, identifier))
        {
            return Some(format!("it names \"{identifier}\""));
        }
    }
    reading
        .deliverables
        .iter()
        .find(|d| {
            d.action != DeliverableAction::Delete
                && RECORDS_MEASURE_PATHS.contains(&d.path.as_str())
        })
        .map(|d| {
            format!(
                "it changes {}, which computes the figures status prints",
                d.path
            )
        })
}

/// Refuses a code or tests reading that changes a measure computed from Athena's records unless a behavior
/// criterion runs it against the real records and takes the expected range from an independent source.
///
/// Root cause this check removes: measures and reports computed from the records (throughput, the keep rule,
/// planning cost, refusal rates, check durations, landing time) were verified on fixture records alone, and
/// the fixtures held the shapes the author expected, so a wrong figure showed only on the real records. On
/// 2026-10-29 the landing time shown by `status` was 0.1 minutes, then, after the first fix, 273.8 minutes,
/// both against real landings of a few minutes. Nothing required a criterion that runs the measure on the
/// repository's real records and compares the output with a range from a source the change does not compute,
/// so both fixes passed their fixtures. The rule sits where readings are accepted, so a later job cannot
/// skip it.
///
/// It reads the [`Reading`] only: no model call, no repository, no records and no network. It applies under
/// the gate of [`check_code_survey`] (a capability, no question, class `code` or `tests`, a behavior
/// criterion). It fires on either of two triggers. (a) Words: the summary or a criterion names a measure
/// (see [`RECORDS_MEASURE_PHRASES`]: `keep rule`, `planning cost`, `refusal rate`, `refusal count`, `check
/// duration`, `landing time`, `wasted work`, `throughput` in a records phrase such as `throughput section` or
/// `throughput figures`, and the identifier `time_spent`), as whole words on lowercase text in which a hyphen
/// or an underscore reads as a space. A criterion that declares `newly refused` readings is not searched, and
/// the sentence `higher refusal rate is intended` is removed first, so a refusal rule's own declaration
/// triggers nothing. (b) Paths: a created or modified deliverable is `status/throughput.rs` or
/// `status/planning.rs` in `athena-core`, the two modules that compute the figures. A code-health split or
/// move of those modules needs the criterion too, because a moved figure can change.
///
/// The reading is accepted when one behavior criterion names `real records`, an independent source (`git log`,
/// `history.json`, `commit times`, `recorded check durations`, `recorded durations` or `landing record
/// timestamps`) and an `expected range`. `status --snapshot` prints the code under change, so it is the real
/// output to compare, never the source of the range. `git log` is a located source for
/// [`check_environment_reach`] and so needs an `Environment:` assumption; `history.json` and `commit times`
/// need none.
///
/// Limits: the check is lexical, with no reading of negation, so a reading that names a measure only to say
/// it is unchanged is still refused, and so is a split or move of the two figure modules with no behavior
/// change. It checks that the criterion exists; the verifier runs it. A criterion can hold the three parts
/// without running anything on real records. Refusal counts and other figures in shared code such as
/// `status.rs` are caught by their words only, not by path. `records/throughput.rs` in `athena-data` holds
/// record types and is not a trigger.
///
/// This check refuses more readings; the higher refusal rate is intended. A replay of accepted readings
/// (`replay`) holds a job that newly refuses more than 10% unless the job's criteria declare a share. Declared
/// here: expected 3% of newly refused readings. That is an estimate, not measured: about 7 of the last 200
/// commit subjects name these measures, plus this job's own reading, and the replay at verification measures
/// the real share. Stored readings of queued requests that lack the criterion leave the drain queue until
/// `athena go` or a new read, as for any failing check.
///
/// The error names the trigger and the missing parts and gives an example criterion that takes its range
/// from `history.json` commit times.
pub fn check_records_measure(reading: &Reading) -> Result<()> {
    if !changes_code_with_behavior_criterion(reading) {
        return Ok(());
    }
    let Some(trigger) = records_measure_trigger(reading) else {
        return Ok(());
    };
    // For each behavior criterion, which of the three parts it holds: real records, an independent source
    // and an expected range.
    let parts: Vec<[bool; 3]> = reading
        .acceptance_criteria
        .iter()
        .filter(|c| c.kind == CriterionKind::Behavior)
        .map(|c| {
            let (words, _) = records_measure_forms(&c.text);
            let plain = straight_lowercase(&c.text);
            let holds = |list: &[&str]| {
                list.iter()
                    .any(|p| has_phrase(&words, p) || has_phrase(&plain, p))
            };
            [
                holds(REAL_RECORDS_PHRASES),
                holds(INDEPENDENT_SOURCE_PHRASES),
                holds(EXPECTED_RANGE_PHRASES),
            ]
        })
        .collect();
    if parts.iter().any(|p| p.iter().all(|held| *held)) {
        return Ok(());
    }
    // Judge the best behavior criterion, so the error names what is still missing from the nearest one.
    let best = parts
        .iter()
        .max_by_key(|p| p.iter().filter(|held| **held).count())
        .copied()
        .unwrap_or([false; 3]);
    let mut missing: Vec<&str> = Vec::new();
    if !best[0] {
        missing.push("`real records`");
    }
    if !best[1] {
        missing.push(
            "an independent source of the range (`git log`, `history.json`, `commit times`, `recorded check \
             durations`, `recorded durations` or `landing record timestamps`)",
        );
    }
    if !best[2] {
        missing.push("an `expected range`");
    }
    bail!(
        "the reading was refused because it changes a measure computed from Athena's records ({trigger}) but no \
         behavior criterion runs it against real records with an expected range from an independent source; \
         missing from the nearest behavior criterion: {}. A measure verified on fixture records alone has \
         shown wrong figures on the real records (2026-10-29: a landing time of 0.1 minutes, then 273.8 \
         minutes, against real landings of a few minutes). Add one behavior criterion that names `real \
         records`, an independent source and the `expected range`, for example: \"Run `cargo run -p \
         athena-cli -- status --snapshot <evidence directory>`: on the real records the landing time it prints \
         is within the expected range taken from the commit times in history.json\". The range must come from \
         a source the change does not compute; the status output is the real output compared with it. `git \
         log` also needs an `Environment:` assumption naming the site, read permission and the records or \
         history it reaches. A split or move of the figure modules with no behavior change needs the same \
         criterion, because a moved figure can change",
        missing.join(", ")
    )
}

/// The job whose evidence snapshot gives a producer a read-only copy of the real records.
const EVIDENCE_SNAPSHOT_JOB: &str = "20261030-070002-d103";

/// The subcommands that read the queue: `athena status`, `athena plan` and `athena drain`.
const ATHENA_READ_COMMANDS: [&str; 3] = ["status", "plan", "drain"];

/// Phrases that name the live `records/` queue as the place a command runs. Each is a whole-word phrase on
/// lowercase text.
const LIVE_QUEUE_PHRASES: [&str; 6] = [
    "real records",
    "live records",
    "real queue",
    "live queue",
    "records/ queue",
    "records/ directory",
];

/// The athena read command a criterion runs, as `athena <command>`, if it runs one: `athena` or `athena-cli`,
/// then at most one lone `--`, then `status`, `plan` or `drain`, all as whole words on lowercase text in which
/// backticks read as spaces. A `status` command that has `--snapshot` among its own words (up to the next
/// `athena` word) reads the evidence snapshot, not the queue, and is skipped; `--snapshot` belongs to `status`
/// alone, so a `plan` or `drain` command is never exempt.
fn live_athena_command(text: &str) -> Option<String> {
    let lowered = straight_lowercase(&text.replace('`', " "));
    let words: Vec<&str> = lowered
        .split(' ')
        .map(|w| w.trim_matches(|c: char| !(c.is_alphanumeric() || c == '-')))
        .filter(|w| !w.is_empty())
        .collect();
    let is_athena = |w: &str| w == "athena" || w == "athena-cli";
    for (at, word) in words.iter().enumerate() {
        if !is_athena(word) {
            continue;
        }
        let mut next = at + 1;
        if words.get(next) == Some(&"--") {
            next += 1;
        }
        let Some(command) = words.get(next).filter(|w| ATHENA_READ_COMMANDS.contains(w)) else {
            continue;
        };
        let end = words[next + 1..]
            .iter()
            .position(|w| is_athena(w))
            .map_or(words.len(), |p| next + 1 + p);
        if *command == "status" && words[next + 1..end].contains(&"--snapshot") {
            continue;
        }
        return Some(format!("athena {command}"));
    }
    None
}

/// Whether `text` names the live `records/` queue (see [`LIVE_QUEUE_PHRASES`]).
fn names_live_queue(text: &str) -> bool {
    let lowered = straight_lowercase(text.replace('`', " ").as_str());
    LIVE_QUEUE_PHRASES.iter().any(|p| has_phrase(&lowered, p))
}

/// Refuses a reading with a behavior criterion that runs `athena status`, `athena plan` or `athena drain`
/// against the real `records/` queue, unless the request depends on job 20261030-070002-d103.
///
/// Root cause this check removes: a reader set a criterion that the producer cannot run. The producer works in
/// a copy of the repository that has no `records/`, so a criterion such as "run `athena status` on the real
/// records" (job e5sg) or "run `athena plan` against the real records/ queue" (job sz3z) could not be run
/// there, and the job failed at verification. Job 20261030-070002-d103 adds the read-only evidence snapshot
/// and `athena status --snapshot <evidence directory>`, which is the supported way to read the real records
/// from the copy. The rule sits where readings are accepted, so a later reader cannot skip it.
///
/// It reads the [`Reading`] and the request text only: no model call, no repository, no records and no
/// network. It looks at behavior criteria. A criterion is refused when it holds both an athena read command
/// (see [`live_athena_command`]) and a live-queue phrase (see [`LIVE_QUEUE_PHRASES`]). The error names the
/// first such criterion by number and text. Two things exempt it. A `status` command that gives `--snapshot`
/// reads the evidence snapshot. And the request has a line `Depends on 20261030-070002-d103`, read through
/// [`dependency_ids_in`], which also counts the retry link of `try again on <job>`; a job id cited anywhere
/// else, or a `Depends on` line for another job, exempts nothing. Whether that job has landed is left to the
/// Depends-on hold at admission. A criterion that runs athena on a fixture or a temporary directory names no
/// live-queue phrase and is accepted.
///
/// Limits: the check is lexical, with no reading of negation. A criterion that names the real records and
/// also a fixture (`on the real records, not a fixture`) is refused, because it still asks for the contrast
/// the producer's copy cannot run. A bare `athena status` or `athena plan` with no stated live target is
/// accepted, although it reads `records/` when it runs; so is a paraphrase (`the status command`,
/// `real-records`, `live data`) and a subcommand other than the three. A `cargo test -p athena-cli -- status`
/// filter written exactly that way reads as `athena status`. A content criterion runs nothing and is not
/// looked at. The verifier still judges what the criterion needs.
///
/// This check refuses more readings; the higher refusal rate is intended. A replay of accepted readings
/// (`replay`) holds a job that newly refuses more than 10% unless the job's criteria declare a share. Declared
/// here: expected 3% of newly refused readings. That is an estimate, not measured: the records are not in the
/// producer's copy, and the replay at verification measures the real share. Stored readings of queued requests
/// with such a criterion leave the drain queue until `athena go` or a new read, as for any failing check.
///
/// The error names the criterion by number and text and gives the repairs: depend on job
/// 20261030-070002-d103, use `status --snapshot <evidence directory>`, or use a fixture or a temporary
/// directory.
pub fn check_real_records_run(reading: &Reading, request: &str) -> Result<()> {
    if dependency_ids_in(request)
        .iter()
        .any(|id| id.as_str() == EVIDENCE_SNAPSHOT_JOB)
    {
        return Ok(());
    }
    for (index, criterion) in reading.acceptance_criteria.iter().enumerate() {
        if criterion.kind != CriterionKind::Behavior || !names_live_queue(&criterion.text) {
            continue;
        }
        let Some(command) = live_athena_command(&criterion.text) else {
            continue;
        };
        bail!(
            "the reading was refused because criterion {} (\"{}\") runs `{command}` against the real records/ \
             queue, which the producer's copy does not have, so the producer cannot run it. Repair: depend on \
             job {EVIDENCE_SNAPSHOT_JOB} (a line `Depends on {EVIDENCE_SNAPSHOT_JOB}` in the request), which \
             adds the read-only evidence snapshot; or, for `status`, give `status --snapshot <evidence \
             directory>`; or use a fixture or a temporary directory the criterion builds",
            index + 1,
            criterion.text
        );
    }
    Ok(())
}

/// Phrases that claim a job, check or stage is slow or must go faster. Each is matched on whole words of
/// lowercase text in which a hyphen, an underscore and any other mark read as a word break, so `speed-up`
/// matches `speed up`. Inflected forms are listed one by one, since whole-word matching does not
/// stem. A speed phrase fires with a duration figure or with a stage noun.
const TIMING_SPEED: &[&str] = &[
    "speed up",
    "speeds up",
    "sped up",
    "speeding up",
    "speedup",
    "faster",
    "quicker",
    "slower",
    "too slow",
    "slow down",
    "slows",
    "slowed",
    "slowing",
    "slowdown",
    "takes longer",
    "take longer",
    "taking longer",
    "took longer",
];

/// Words that claim a delay or a saving. They fire only with a duration figure: `delay` also names code
/// behavior, and `earlier` is ordinary prose before a noun (see [`TIMING_EARLIER_FOLLOWERS`]).
const TIMING_DELAY: &[&str] = &["slow", "delay", "delays", "delayed", "delaying", "sooner"];

/// What may follow `earlier` when it is an adverb (`move the call earlier in the run`, `earlier to save`):
/// the end of the sentence, or one of these words. Before any other word it is an adjective of a noun
/// (`the earlier attempt`, `the earlier text`), not a claim that a call moves earlier in a run. The list is
/// the positive one, because real requests put many nouns after `earlier`.
const TIMING_EARLIER_FOLLOWERS: &[&str] = &[
    "to", "so", "by", "than", "in", "on", "at", "and", "or", "but", "before", "with", "for",
    "when", "if", "then", "as", "from",
];

/// Verbs that cut a duration. With a duration figure they fire; with a time word and a stage noun they fire.
/// `shorten` is only ever a cut verb here, so `Shorten the reader prompt so the budget tests pass` (no time
/// word, no figure) is not a claim.
const TIMING_CUT: &[&str] = &[
    "reduce",
    "reduces",
    "reduced",
    "reducing",
    "cut",
    "cuts",
    "cutting",
    "save",
    "saves",
    "saved",
    "saving",
    "shave",
    "shaves",
    "shaved",
    "shaving",
    "shorten",
    "shortens",
    "shortened",
    "shortening",
];

/// Words for the time a thing takes.
const TIMING_TIME: &[&str] = &[
    "time",
    "times",
    "wait",
    "waits",
    "waiting",
    "duration",
    "durations",
    "latency",
    "runtime",
];

/// Nouns for the stages and gates of a pipeline.
const TIMING_STAGE: &[&str] = &[
    "pipeline",
    "pipelines",
    "test suite",
    "test",
    "tests",
    "ci",
    "check",
    "checks",
    "compile",
    "compilation",
    "build",
    "builds",
    "stage",
    "stages",
    "planning",
    "reading",
    "producer",
    "verifier",
    "landing",
];

/// Units of a duration figure, as written after a number (`12 minutes`, `90s`, `500ms`).
const TIMING_UNITS: &[&str] = &[
    "s",
    "sec",
    "secs",
    "second",
    "seconds",
    "ms",
    "millisecond",
    "milliseconds",
    "min",
    "mins",
    "minute",
    "minutes",
    "h",
    "hr",
    "hrs",
    "hour",
    "hours",
];

/// `text` in lowercase with its white-space tokens that hold a `/` (paths) left out, so a directory named
/// `tests` is not a stage noun.
fn timing_plain(text: &str) -> String {
    straight_lowercase(text)
        .split(' ')
        .filter(|token| !token.contains('/'))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of `plain` ([`timing_plain`]) for the timing phrases: split at every character that is not a
/// letter or a digit.
fn timing_words(plain: &str) -> Vec<String> {
    plain
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether the words hold `phrase` (one or more words separated by single spaces) as consecutive words.
fn words_hold(words: &[String], phrase: &str) -> bool {
    let parts: Vec<&str> = phrase.split(' ').collect();
    words
        .windows(parts.len())
        .any(|w| w.iter().zip(&parts).all(|(a, b)| a == b))
}

/// The first phrase of `list` that the words hold.
fn first_held(words: &[String], list: &[&'static str]) -> Option<&'static str> {
    list.iter()
        .copied()
        .find(|phrase| words_hold(words, phrase))
}

/// How many duration figures `text` holds: a number (a decimal counts as one), then a unit of
/// [`TIMING_UNITS`] after optional spaces or one hyphen, as a whole word. A number inside a word (`sha256`,
/// `a1`) is not a figure.
fn duration_figures(text: &str) -> usize {
    let chars: Vec<char> = straight_lowercase(text).chars().collect();
    let mut count = 0;
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit()
            || (i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_'))
        {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len()
            && (chars[j].is_ascii_digit()
                || (chars[j] == '.' && chars.get(j + 1).is_some_and(char::is_ascii_digit)))
        {
            j += 1;
        }
        let mut k = j;
        while chars.get(k) == Some(&' ') {
            k += 1;
        }
        if k == j && chars.get(k) == Some(&'-') {
            k += 1;
        }
        let unit: String = chars[k..]
            .iter()
            .take_while(|c| c.is_alphabetic())
            .collect();
        if TIMING_UNITS.contains(&unit.as_str()) {
            count += 1;
        }
        i = j.max(i + 1);
    }
    count
}

/// What a timing claim rests on in one sentence, if the sentence makes one: three rules. (1) A speed, delay or
/// cut phrase and a duration figure. (2) A speed phrase and a stage noun. (3) A cut verb, a time word and a
/// stage noun. The returned text names the rule and the phrase.
fn timing_claim_in(sentence: &str) -> Option<String> {
    let plain = timing_plain(sentence);
    let words = timing_words(&plain);
    let figures = duration_figures(&plain);
    let speed = first_held(&words, TIMING_SPEED);
    let earlier = words.iter().enumerate().find_map(|(i, w)| {
        (w == "earlier"
            && words
                .get(i + 1)
                .is_none_or(|next| TIMING_EARLIER_FOLLOWERS.contains(&next.as_str())))
        .then_some("earlier")
    });
    let delay = first_held(&words, TIMING_DELAY).or(earlier);
    let cut = first_held(&words, TIMING_CUT);
    let time = first_held(&words, TIMING_TIME);
    let stage = first_held(&words, TIMING_STAGE);
    if figures > 0
        && let Some(phrase) = speed.or(delay).or(cut)
    {
        return Some(format!("the phrase \"{phrase}\" and a duration figure"));
    }
    if let (Some(phrase), Some(stage)) = (speed, stage) {
        return Some(format!(
            "the phrase \"{phrase}\" and the stage noun \"{stage}\""
        ));
    }
    if let (Some(phrase), Some(time), Some(stage)) = (cut, time, stage) {
        return Some(format!(
            "the cut verb \"{phrase}\", the time word \"{time}\" and the stage noun \"{stage}\""
        ));
    }
    None
}

/// Whether the reading adds or changes a reading check: a criterion declares `newly refused` readings and a
/// deliverable that is not deleted is a file of the reading module or its refusal corpus. Such a reading
/// describes speed requests as test input and does not change a pipeline stage. A declaration alone is not
/// enough, so a pipeline change cannot skip the check by carrying one.
fn changes_a_reading_check(reading: &Reading) -> bool {
    reading
        .acceptance_criteria
        .iter()
        .any(|c| straight_lowercase(&c.text).contains("newly refused"))
        && reading.deliverables.iter().any(|d| {
            d.action != DeliverableAction::Delete
                && (d.path.starts_with("crates/athena-core/src/reading")
                    || d.path == "crates/athena-core/tests/refusal_corpus.rs")
        })
}

/// Where the reading or its request claims a speed-up or a delay, if it does: the first sentence of the
/// request (without the lines Athena's root-cause generator copied from earlier records), the summary or a
/// criterion that [`timing_claim_in`] reads as a claim, as text for the error.
fn timing_claim_trigger(reading: &Reading, request: &str) -> Option<String> {
    let root_cause = request.contains(ROOT_CAUSE_ANCHOR);
    let mut texts: Vec<(String, &str)> = request
        .lines()
        .filter(|line| !is_generated_line(line, root_cause, false))
        .map(|line| ("request".to_string(), line))
        .collect();
    texts.push(("summary".into(), reading.summary.as_str()));
    for (i, c) in reading.acceptance_criteria.iter().enumerate() {
        texts.push((format!("criterion {}", i + 1), c.text.as_str()));
    }
    for (origin, text) in texts {
        for sentence in sentences(text) {
            if let Some(rule) = timing_claim_in(sentence) {
                let excerpt: String = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
                let excerpt: String = excerpt.chars().take(100).collect();
                return Some(format!("the {origin} says {excerpt:?}, which holds {rule}"));
            }
        }
    }
    None
}

/// The `Timeline:` assumptions of a reading: those whose trimmed text starts with that label, in any case.
fn timelines(reading: &Reading) -> Vec<&str> {
    reading
        .assumptions
        .iter()
        .map(|a| a.trim())
        .filter(|a| a.to_lowercase().starts_with("timeline:"))
        .collect()
}

/// The five parts a `Timeline:` assumption must hold, each judged on its words: a `crates/` path, two or more
/// duration figures, a marker of the stage order, a source label for the durations and a claim word.
fn timeline_parts(text: &str) -> [bool; 5] {
    let lower = straight_lowercase(text);
    let holds = |list: &[&str]| list.iter().any(|p| has_phrase(&lower, p));
    [
        names_crates_path(text),
        duration_figures(text) >= 2,
        ["->", "\u{2192}", "=>"].iter().any(|a| lower.contains(a))
            || holds(&["then", "before", "after", "followed by"]),
        holds(&["measured", "recorded", "estimate", "estimated"]),
        holds(&["claimed", "claim"]),
    ]
}

/// An example `Timeline:` assumption that passes [`check_timing_claim`]. Every path in it is a file of the
/// repository, since the reading's references are checked against the snapshot.
pub(super) const TIMELINE_EXAMPLE: &str = "Timeline: crates/athena-core/src/run/mod.rs runs reading 3 min (recorded), then \
     planning 9 min (recorded), then producer 14 min (recorded), then checks 6 min (recorded), then verifier \
     8 min (estimate); the claimed 12 minute delay sits in checks";

/// Refuses a code or tests reading, for a request that claims a delay or a speed-up, that has no `Timeline:`
/// assumption holding the real stage order and durations.
///
/// Root cause this check removes: nothing required the reading of a delay or speed-up request to check the
/// claimed figure against the real stage order and durations before planning around it. A request named a
/// fix (move a call earlier) and a timing figure, and neither the reader nor the planner was required to
/// compare that figure with the stages and their measured durations. Jobs 20261025-110525-8hzb,
/// 20261025-034733-c453 and 20261025-190606-eebk each began that way, and introspections
/// 20261025-110857-eqhd, 20261025-183009-xw7y and 20261025-190659-jvd7 each proposed a timeline of stages
/// and durations before the method is fixed. The rule sits where readings are accepted, for any request of
/// the class, not for those three jobs. The reader has no records, so the refusal text carries what it
/// lacks: the six stages in pipeline order, where the measured medians are printed, and an example.
///
/// It reads the reading and the request only: no model call, no repository, no records and no network. It
/// applies under the gate of [`check_code_survey`] (a capability, no question, class `code` or `tests`, a
/// behavior criterion). It fires when the request (without the lines Athena's root-cause request copies from
/// earlier records), the summary or a criterion holds, in one sentence, (1) a speed, delay or cut phrase
/// (`speed up`, `faster`, `delayed`, `earlier`, `reduce`, `save`) and a duration figure (`12 minutes`, `90s`),
/// or (2) a speed phrase and a stage noun (`speeds up the tests`), or (3) a cut verb, a time word and a stage
/// noun (`reduce time spent waiting for CI`). A reading that adds or changes a reading check (a criterion
/// declares `newly refused` readings, and a deliverable under `crates/athena-core/src/reading` or the refusal
/// corpus) is exempt, since it quotes such requests as test input; a declaration beside a pipeline file does
/// not exempt it.
///
/// The reading is accepted when one `Timeline:` assumption holds five parts: a `crates/` path, two or more
/// duration figures, a marker of the stage order (`then`, `before`, `after`, `followed by` or an arrow), a
/// source label (`measured`, `recorded`, `estimate`) and the claimed figure (the word `claimed`). The error
/// names the trigger and the parts missing from the nearest assumption.
///
/// Limits: the check is lexical, with no reading of negation, so a reading that says a stage is not slower is
/// still asked for the timeline. Also, figures written as words (`a minute`) are not read, so a request with
/// no figure and no stage noun is missed. `earlier`, `delay` and `slow` need a figure, and `earlier` before a
/// noun, as in `earlier attempt` or `earlier job`, is not a trigger. `throughput` and capacity requests are not read. A
/// timeline proves presence, not that its figures are true: an `estimate` label passes, and the planner and
/// the verifier judge the figures. The exemption is bounded to reading-check deliverables.
///
/// This check refuses more readings; the higher refusal rate is intended. A replay of accepted readings
/// (`replay`) holds a job that newly refuses more than 10% unless the job's criteria declare a share. Declared
/// here: expected 4% of newly refused readings. That is an estimate, not measured: 3 of about 1000 scored
/// jobs recorded this failure class, about 2 of the last 200 commit subjects name a speed topic and neither is
/// a timing claim, and the replay at verification measures the real share. Stored readings of queued requests
/// that claim a speed-up and lack the timeline leave the drain queue until they are read again, as for any
/// failing check.
///
/// The error names the trigger and what the `Timeline:` assumption lacks, lists the stages in pipeline order,
/// says where `athena status` prints their medians, and gives an example.
pub fn check_timing_claim(reading: &Reading, request: &str) -> Result<()> {
    if !changes_code_with_behavior_criterion(reading) || changes_a_reading_check(reading) {
        return Ok(());
    }
    let Some(trigger) = timing_claim_trigger(reading, request) else {
        return Ok(());
    };
    let timelines = timelines(reading);
    let best = timelines
        .iter()
        .map(|t| timeline_parts(t))
        .max_by_key(|p| p.iter().filter(|held| **held).count());
    let best = match best {
        Some(parts) if parts.iter().all(|held| *held) => return Ok(()),
        other => other,
    };
    let lacks = match best {
        None => "has no `Timeline:` assumption".to_string(),
        Some(parts) => {
            const PART_NAMES: [&str; 5] = [
                "a crates/ path of the code that runs the stages",
                "two or more durations, each with a unit such as `3 min`",
                "the order of the stages (`then`, `before`, `after`, `followed by` or an arrow)",
                "where the durations come from (`measured`, `recorded` or `estimate`)",
                "the claimed figure (the word `claimed`) and the stage where it sits",
            ];
            let missing: Vec<&str> = parts
                .iter()
                .zip(PART_NAMES)
                .filter(|(held, _)| !**held)
                .map(|(_, name)| name)
                .collect();
            format!(
                "has a `Timeline:` assumption that lacks {}",
                missing.join("; ")
            )
        }
    };
    bail!(
        "the reading was refused because the request or reading claims a delay or a speed-up ({trigger}) but \
         it {lacks}; the claimed figure was not checked against the real stage order and durations. The \
         stages of a job run in this order (as `StageMinutes::named` lists them): reading, planning, \
         producer, checks, verifier, landing and rebuild. `athena status` prints the median minutes of each \
         per landed job; a reader with no records takes the durations from the request, or from the timeouts \
         and poll intervals in the code it reads. Add an assumption that starts `Timeline:`, names the \
         crates/ path that runs the stages, lists each stage in order with its duration and whether it is \
         measured, recorded or an estimate, and names the stage where the claimed delay sits. Say whether the \
         request's own figure matches those durations, or label it an `unchecked estimate`; a stage the \
         request names that the code does not run in that order is the usual error, for example: \
         \"{TIMELINE_EXAMPLE}\". Plan the change around the stage where the time is spent, not around the \
         figure as the request gave it"
    )
}

/// The `Environment:` assumptions of a reading: those whose trimmed text starts with that label, in any case.
pub(super) fn environment_assumptions(reading: &Reading) -> Vec<&str> {
    reading
        .assumptions
        .iter()
        .map(|a| a.trim())
        .filter(|a| a.to_lowercase().starts_with("environment:"))
        .collect()
}

/// One word of a scanned text: lowercase, with whether it was written exactly `PR`/`PRs` or `CI`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EnvWord {
    lower: String,
    pr: bool,
    ci: bool,
}

/// Commands whose backticked form names a host action (`git push`, `gh pr create`).
pub(super) const ENV_GIT_COMMANDS: [&str; 5] = ["push", "fetch", "clone", "pull", "remote"];
pub(super) const ENV_GH_COMMANDS: [&str; 7] =
    ["pr", "api", "run", "auth", "workflow", "release", "issue"];
/// Word stems of the verbs that act on a pull request.
pub(super) const ENV_PR_VERB_STEMS: [&str; 7] =
    ["open", "creat", "rais", "merg", "reus", "push", "submit"];
/// Verbs of using the GitHub API.
pub(super) const ENV_API_VERBS: [&str; 10] = [
    "call", "calls", "called", "calling", "query", "queries", "queried", "use", "uses", "using",
];
/// Verbs that read a source: the phrase that names the source must follow one within 6 words.
pub(super) const ENV_SOURCE_VERBS: [&str; 12] = [
    "from", "use", "uses", "using", "read", "reads", "counts", "measures", "replays", "queries",
    "parses", "scans",
];

/// Splits `text` into runs of words. A run ends at a break: a backticked span that is not a command, and a
/// bare token with `/`, `_`, `::` or an interior `.` (a path, an identifier or a file name). Apostrophes are
/// removed. `git push|fetch|clone|pull|remote`, `gh pr|api|run|auth|workflow|release|issue` and
/// `athena/records` in backticks, and bare `athena/records` and `api.github.com`, are kept as words.
pub(super) fn scan_segments(text: &str) -> Vec<Vec<EnvWord>> {
    fn word(segments: &mut [Vec<EnvWord>], piece: &str) {
        if let Some(last) = segments.last_mut() {
            last.push(EnvWord {
                lower: piece.to_lowercase(),
                pr: piece == "PR" || piece == "PRs",
                ci: piece == "CI",
            });
        }
    }
    fn split(segments: &mut Vec<Vec<EnvWord>>) {
        if segments.last().is_some_and(|s| !s.is_empty()) {
            segments.push(Vec::new());
        }
    }
    let text = text.replace(['\'', '\u{2019}'], "");
    let mut segments: Vec<Vec<EnvWord>> = vec![Vec::new()];
    for (i, part) in text.split('`').enumerate() {
        if i % 2 == 1 {
            let span = part.trim();
            let mut words = span.split_whitespace();
            let first = words.next().unwrap_or("");
            let second = words.next().unwrap_or("");
            if span.starts_with("athena/records") {
                word(&mut segments, "athena/records");
            } else if (first == "git" && ENV_GIT_COMMANDS.contains(&second))
                || (first == "gh" && ENV_GH_COMMANDS.contains(&second))
            {
                word(&mut segments, first);
                word(&mut segments, second);
            } else {
                split(&mut segments);
            }
            continue;
        }
        for token in part.split_whitespace() {
            let token = token.trim_matches(|c: char| !c.is_alphanumeric());
            if token.is_empty() {
                continue;
            }
            let lower = token.to_lowercase();
            if lower == "athena/records" || lower == "api.github.com" {
                word(&mut segments, &lower);
            } else if token.contains(['/', '_', '.']) || token.contains("::") {
                split(&mut segments);
            } else {
                for piece in token
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|p| !p.is_empty())
                {
                    word(&mut segments, piece);
                }
            }
        }
    }
    segments
}

/// Whether any word in `seg` from `before` words ahead of `at` to `after` words behind it (not `at` itself)
/// satisfies `test`.
pub(super) fn env_near(
    seg: &[EnvWord],
    at: usize,
    before: usize,
    after: usize,
    test: impl Fn(&str) -> bool,
) -> bool {
    let from = at.saturating_sub(before);
    let to = seg.len().min(at + after + 1);
    (from..to).any(|j| j != at && test(&seg[j].lower))
}

/// Whether one run of words holds a host action: a git or gh command, a push with its target, a fetch, clone or
/// pull from a remote, a pull request or `PR` with an acting verb, a GitHub API call, or a CI write.
pub(super) fn segment_has_host_action(seg: &[EnvWord]) -> bool {
    let at = |i: usize| seg.get(i).map_or("", |w| w.lower.as_str());
    let target = |w: &str| {
        matches!(
            w,
            "origin" | "remote" | "upstream" | "branch" | "branches" | "ref" | "refs"
        )
    };
    let remote = |w: &str| matches!(w, "origin" | "remote" | "upstream");
    let pr_verb = |w: &str| ENV_PR_VERB_STEMS.iter().any(|stem| w.starts_with(stem));
    let api_verb = |w: &str| ENV_API_VERBS.contains(&w) || matches!(w, "fetch" | "fetches");
    let ci_write = |w: &str| matches!(w, "write" | "writes" | "written" | "push" | "pushes");
    let commit = |w: &str| matches!(w, "commit" | "commits");
    (0..seg.len()).any(|i| {
        let w = at(i);
        (w == "git" && ENV_GIT_COMMANDS.contains(&at(i + 1)))
            || (w == "gh" && ENV_GH_COMMANDS.contains(&at(i + 1)))
            || (matches!(w, "push" | "pushes" | "pushed" | "pushing")
                && env_near(seg, i, 4, 4, target))
            || (matches!(
                w,
                "fetch"
                    | "fetches"
                    | "fetched"
                    | "clone"
                    | "clones"
                    | "cloned"
                    | "pull"
                    | "pulls"
                    | "pulled"
            ) && !matches!(at(i + 1), "request" | "requests")
                && env_near(seg, i, 0, 3, remote))
            || (w == "pull"
                && matches!(at(i + 1), "request" | "requests")
                && env_near(seg, i, 3, 4, pr_verb))
            || (seg[i].pr && env_near(seg, i, 4, 4, pr_verb))
            || (matches!((w, at(i + 1)), ("github" | "host", "api"))
                && env_near(seg, i, 3, 4, api_verb))
            || (w == "api.github.com" && env_near(seg, i, 3, 3, api_verb))
            || (seg[i].ci
                && (env_near(seg, i, 0, 3, ci_write)
                    || commit(at(i + 1))
                    || (matches!(at(i + 1), "job" | "workflow") && commit(at(i + 2)))))
    })
}

/// Whether any run of words in `segments` holds a host action ([`segment_has_host_action`]).
pub(super) fn has_host_action(segments: &[Vec<EnvWord>]) -> bool {
    segments.iter().any(|seg| segment_has_host_action(seg))
}

/// Whether `segments` name one of `phrases` (or, with `bare_history`, the single word `history` not followed by
/// `of`) with a source verb ([`ENV_SOURCE_VERBS`]) within 6 words before it, in the same run of words.
pub(super) fn names_source(
    segments: &[Vec<EnvWord>],
    phrases: &[&[&str]],
    bare_history: bool,
) -> bool {
    segments.iter().any(|seg| {
        (0..seg.len()).any(|i| {
            let phrase = phrases.iter().any(|p| {
                seg.get(i..i + p.len())
                    .is_some_and(|s| s.iter().zip(p.iter()).all(|(w, x)| w.lower == *x))
            });
            let history = bare_history
                && seg[i].lower == "history"
                && !seg.get(i + 1).is_some_and(|n| n.lower == "of");
            (phrase || history)
                && seg[i.saturating_sub(6)..i]
                    .iter()
                    .any(|w| ENV_SOURCE_VERBS.contains(&w.lower.as_str()))
        })
    })
}

/// Place-naming sources a criterion reads at runtime: the records branch, `athena/records`, git history or log.
pub(super) const ENV_LOCATED_SOURCES: [&[&str]; 5] = [
    &["records", "branch"],
    &["athena/records"],
    &["git", "history"],
    &["git", "log"],
    &["commit", "history"],
];

/// Sources a reading's own evidence can rest on: the located ones, job records and job history.
pub(super) const ENV_EVIDENCE_SOURCES: [&[&str]; 7] = [
    &["records", "branch"],
    &["athena/records"],
    &["git", "history"],
    &["git", "log"],
    &["commit", "history"],
    &["job", "records"],
    &["job", "history"],
];

/// Whether `text` quotes a counted figure: 1 to 5 digits directly before a counted noun (job, reading, commit,
/// record, run, plan, introspection, attempt, case, percent) or before `%`. A year or a bare number is not one.
pub(super) fn quotes_counted_figure(text: &str) -> bool {
    const NOUNS: [&str; 20] = [
        "job",
        "jobs",
        "reading",
        "readings",
        "commit",
        "commits",
        "record",
        "records",
        "run",
        "runs",
        "plan",
        "plans",
        "introspection",
        "introspections",
        "attempt",
        "attempts",
        "case",
        "cases",
        "percent",
        "percentage",
    ];
    let tokens: Vec<&str> = text.split_whitespace().collect();
    tokens.iter().enumerate().any(|(i, raw)| {
        let token = raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '%');
        let (digits, percent) = match token.strip_suffix('%') {
            Some(d) => (d, true),
            None => (token, false),
        };
        if digits.is_empty() || digits.len() > 5 || !digits.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        percent
            || tokens.get(i + 1).is_some_and(|next| {
                let next = next
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_lowercase();
                NOUNS.contains(&next.as_str())
            })
    })
}

/// Whether `text` names a reachable data or doc file: a token with `/` that ends `.md`, `.json`, `.jsonl`,
/// `.csv` or `.txt` and is not under `records/` or `athena/records`. Whether the file exists is left to
/// [`check_reading_references`].
pub(super) fn names_reachable_file(text: &str) -> bool {
    text.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | '\'' | '"' | '(' | ')' | '[' | ']' | '`')
    })
    .map(|token| token.trim_end_matches(['.', ':']))
    .any(|token| {
        token.contains('/')
            && !token.starts_with("records/")
            && !token.starts_with("athena/records")
            && token
                .rsplit_once('.')
                .is_some_and(|(_, ext)| ["md", "json", "jsonl", "csv", "txt"].contains(&ext))
    })
}

/// The words of `text`, lowercase, apostrophes removed, split on anything that is not a letter or digit.
pub(super) fn plain_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['\'', '\u{2019}'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Words that name a place an action runs.
pub(super) const ENV_SITE_WORDS: [&str; 12] = [
    "ci", "runner", "workflow", "producer", "snapshot", "local", "host", "github", "reader",
    "planner", "verifier", "critic",
];
/// Words that name a permission.
pub(super) const ENV_PERMISSION_WORDS: [&str; 8] = [
    "read",
    "reads",
    "write",
    "writes",
    "writable",
    "readonly",
    "permission",
    "permissions",
];
/// Words that name the data or refs a place reaches.
pub(super) const ENV_DATA_WORDS: [&str; 18] = [
    "refs",
    "ref",
    "branch",
    "branches",
    "records",
    "history",
    "files",
    "repo",
    "repository",
    "checkout",
    "data",
    "commits",
    "logs",
    "figures",
    "origin",
    "remote",
    "api",
    "prs",
];
/// Sites that run on one machine with a working copy: for these the case with no origin must be stated.
pub(super) const ENV_LOCAL_SITE_WORDS: [&str; 5] =
    ["local", "producer", "snapshot", "checkout", "copy"];
/// Words that say a thing is missing.
pub(super) const ENV_ABSENT_WORDS: [&str; 8] = [
    "no", "without", "missing", "absent", "none", "non", "always", "lacks",
];
/// Words that name a stored copy a later run can restore: a cache or a stored artifact.
pub(super) const ENV_CACHE_WORDS: [&str; 6] = [
    "cache",
    "caches",
    "cached",
    "caching",
    "artifact",
    "artifacts",
];
/// Words that name a CI place only beside `github`, or when the reading has a workflow deliverable.
pub(super) const ENV_WEAK_CI_PLACE_WORDS: [&str; 4] =
    ["workflow", "workflows", "runner", "runners"];
/// Verbs of using a stored CI result again.
pub(super) const ENV_REUSE_WORDS: [&str; 4] = ["reuse", "reuses", "reused", "reusing"];
/// Nouns of a CI result, on the trigger side.
pub(super) const ENV_RESULT_WORDS: [&str; 7] = [
    "run", "runs", "pass", "passes", "result", "results", "status",
];
/// Words that tie a reused CI result to another ref or an earlier run, not to one commit.
pub(super) const ENV_CROSS_REF_WORDS: [&str; 16] = [
    "early", "earlier", "push", "pushes", "pushed", "pushing", "branch", "branches", "land",
    "lands", "landing", "another", "previous", "base", "ref", "refs",
];
/// Nouns a cache statement in an `Environment:` assumption names: the cache words and a stored CI result.
pub(super) const ENV_CACHE_NOUN_WORDS: [&str; 11] = [
    "cache",
    "caches",
    "cached",
    "caching",
    "artifact",
    "artifacts",
    "result",
    "results",
    "status",
    "pass",
    "passes",
];
/// Words that say a ref or event saves an entry.
pub(super) const ENV_SAVE_WORDS: [&str; 10] = [
    "save", "saves", "saved", "saving", "store", "stores", "stored", "upload", "uploads",
    "uploaded",
];
/// Words that say which runs restore an entry.
pub(super) const ENV_RESTORE_WORDS: [&str; 11] = [
    "restore",
    "restores",
    "restored",
    "restoring",
    "download",
    "downloads",
    "downloaded",
    "reuse",
    "reuses",
    "reused",
    "reusing",
];
/// Words that say who may write shared entries (plain `read` is not one).
pub(super) const ENV_WRITE_RIGHTS_WORDS: [&str; 7] = [
    "write",
    "writes",
    "written",
    "writable",
    "readonly",
    "permission",
    "permissions",
];
/// Words that name the ref scope of a cache; `default` and `pull` count only in a pair, see [`names_ref_scope`].
pub(super) const ENV_SCOPE_WORDS: [&str; 9] = [
    "branch", "branches", "ref", "refs", "main", "pr", "prs", "scope", "scoped",
];

/// Whether `words` name a ref scope: a scope word, `default` before branch, branches, ref or refs, or `pull`
/// before request or requests.
pub(super) fn names_ref_scope(words: &[String]) -> bool {
    words.iter().enumerate().any(|(i, w)| {
        let next = words.get(i + 1).map_or("", String::as_str);
        ENV_SCOPE_WORDS.contains(&w.as_str())
            || (w == "default" && matches!(next, "branch" | "branches" | "ref" | "refs"))
            || (w == "pull" && matches!(next, "request" | "requests"))
    })
}

/// Whether `text` names one of the cache and artifact actions of GitHub Actions (`actions/cache`,
/// `actions/upload-artifact`, `actions/download-artifact`), with or without a version after `@`.
pub(super) fn names_actions_cache(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || matches!(c, '`' | ',' | '(' | ')'))
        .map(|token| token.trim_matches(|c: char| !c.is_alphanumeric()))
        .map(|token| token.split('@').next().unwrap_or("").to_lowercase())
        .any(|token| {
            matches!(
                token.as_str(),
                "actions/cache" | "actions/upload-artifact" | "actions/download-artifact"
            )
        })
}

/// Whether one run of words ties a CI cache, a stored artifact or a reused CI result to a ref: a CI place (`CI`
/// written exactly, `github actions`, or a workflow or runner beside `github` or in a reading with a workflow
/// deliverable) with a cache word, or with a reuse word, a result noun and a cross-ref word and no `sha` or
/// `commit` word (a result matched by commit is not scoped to a ref).
pub(super) fn segment_has_cache_scope_trigger(
    seg: &[EnvWord],
    has_workflow_deliverable: bool,
) -> bool {
    let has = |list: &[&str]| seg.iter().any(|w| list.contains(&w.lower.as_str()));
    let github = seg.iter().any(|w| w.lower == "github");
    let ci_place = seg.iter().enumerate().any(|(i, w)| {
        w.ci || (w.lower == "github" && seg.get(i + 1).is_some_and(|n| n.lower == "actions"))
            || (ENV_WEAK_CI_PLACE_WORDS.contains(&w.lower.as_str())
                && (github || has_workflow_deliverable))
    });
    if !ci_place {
        return false;
    }
    if has(&ENV_CACHE_WORDS) {
        return true;
    }
    has(&ENV_REUSE_WORDS)
        && has(&ENV_RESULT_WORDS)
        && has(&ENV_CROSS_REF_WORDS)
        && !has(&["sha", "commit", "commits"])
}

/// Refuses a reading that assigns an action or a measurement to a place without saying who performs it, where,
/// with what permissions and what data it can reach.
///
/// Root cause this check removes: the reading stage had no step asking who performs each action, where, with
/// what permissions, and what data it reaches. It worked from the request text and the local repository view,
/// so a plan assumed that CI can write, that a GitHub origin exists, or that the job records are reachable from
/// the place that needs them. Job 20261024-220048-engm stopped in planning on records the plan could not reach
/// from a read-only CI job; job 20261025-070538-8ra0 was refused because its early push and pull request met a
/// working copy with no origin or a non-GitHub origin; job 20261025-034247-nm0k cited job records and history
/// as its evidence without quoting the figures or listing a file that holds them. Introspections
/// 20261024-220314-yjtg, 20261025-070613-4vfa and 20261026-011842-889s traced all three to the same missing
/// step.
///
/// It applies when the reading has a capability and no question. It reads four things for the place statement,
/// and a fifth for the cache statement described below, and nothing else (not the request, a content criterion,
/// an assumption or `out_of_scope`, so the repair text cannot trigger it):
/// (A) a created or modified deliverable under `.github/workflows/`; (B) a behavior criterion with a host
/// action: a `git` or `gh` command, a push with a ref, branch or origin, a fetch, clone or pull from a remote,
/// a pull request or `PR` (written exactly so) with an opening, creating, raising, merging, reusing, pushing or
/// submitting verb, a GitHub API call, or a `CI` (written exactly so) write or commit; (C1) a behavior
/// criterion that reads the records branch, `athena/records`, git history or the git log, with a read verb
/// (from, use, read, counts, measures, replays, queries, parses, scans) within 6 words before it; (C2) a summary
/// that cites job records, job history, commit history, git history, the git log, the records branch or the
/// single word `history` (not `history of`) as a source, with such a verb within 6 words before it.
///
/// A, B and C1 are met by one assumption that starts `Environment:` and names a site (CI, runner, workflow,
/// producer, snapshot, local, host, github, reader, planner, verifier, critic), a permission (read, write,
/// readonly, permission) and the data or refs it reaches (refs, branch, records, history, files, repo, origin,
/// and the like). For B, when the site is a working copy (local, producer, snapshot, checkout, copy), the
/// assumption must also say the case with no origin or a non-GitHub origin (`origin` with no, without,
/// missing, absent, none, non, always or lacks). C2 is met by a counted figure quoted in any assumption (1 to 5
/// digits before jobs, readings, commits, records, runs, plans, introspections, attempts, cases, percent or
/// `%`; a year is not one) or by an `Environment:` assumption that lists a reachable data or doc file (a path
/// ending `.md`, `.json`, `.jsonl`, `.csv` or `.txt`, not under `records/`).
///
/// C1 and C2 differ from a plain reading of "figures or a reachable file" on purpose. Code that reads the
/// records branch at runtime needs to know where it runs and what that place can see; quoted figures say
/// nothing about that, so C1 asks for the `Environment:` statement. Figures matter when the reading's own
/// claims rest on the records, which is C2. Ordinary product wording such as "computed from the job records" in
/// a behavior criterion names no place and is not a trigger.
///
/// Limits: the check is lexical. It reads behavior criteria, the deliverables and the summary only. Paths,
/// identifiers and backticked text that is not a command are skipped, so `pr.rs`, `gh/early.rs` and
/// `parse_remote` trigger nothing. A source more than 6 words from its verb is missed, as are "counts readings
/// in records" and a lowercase `pr`. A sentence can meet the word lists without being true; the check makes the
/// reader state the three facts, as `Code survey:` makes it name a path. Whether a listed file exists is left
/// to [`check_reading_references`], which does not verify paths under an unknown top directory.
///
/// This check refuses more readings; the higher refusal rate is intended. A replay of accepted readings
/// (`replay`) holds a job that newly refuses more than 10% unless the job's criteria declare a share, as
/// "expected N% of newly refused readings". The declared share for this change, expected 8% of newly refused
/// readings, is an estimate that was not measured: the records are not in the producer's working copy, and the
/// basis is that few stored readings carry a workflow deliverable, a push or pull request action, or records
/// cited in the summary. The replay at verification measures it.
///
/// Root cause of the cache rule: the reading had no step asking, for each CI cache or stored artifact, which ref
/// saves it, which runs restore it, and which runs may write shared entries. It worked from the request text and
/// the local repository view, so two plans (jobs 20261025-034731-2am0 and 20261025-055626-er96) designed a
/// result cache keyed by a fingerprint and an early push whose CI run is reused at landing without asking
/// which ref saves the entry or which runs can restore it. Introspections 20261025-050603-wrv7 and
/// 20261025-065849-n99a traced both to that missing step. The fifth input is a cache trigger in a behavior
/// criterion or the summary: (D1) a behavior criterion with a CI place (`CI` written exactly, `github actions`,
/// or a workflow or runner beside `github` or in a reading with a workflow deliverable) and a cache or artifact
/// word, or naming `actions/cache`, `actions/upload-artifact` or `actions/download-artifact`; (D2) a behavior
/// criterion with a CI place, a reuse word, a result noun and a cross-ref word (early, push, branch, landing and
/// the like) and no `sha` or `commit` word; (D3) a created or modified `.github/workflows/` deliverable with a
/// cache or artifact word in a behavior criterion or the summary. The reading then needs one `Environment:`
/// assumption that names the cache, artifact or result and says which ref and event saves it, which runs
/// restore it, which runs may write shared entries, and the ref scope. The best such assumption (fewest parts
/// missing) is judged; the union of all `Environment:` assumptions is not, so a CI block cannot hide a missing
/// part. Limits: the check is lexical; a lowercase `ci` is missed; a CI result matched by commit SHA is
/// deliberately not a trigger; a bare `runner` or `workflow` is not a CI place; a pasted CI block that holds a
/// write word and a scope word beside a cache noun can meet the write and scope parts without saying who
/// writes shared entries.
///
/// This check refuses more readings; the higher refusal rate is intended, expected 3% of newly refused readings
/// (an estimate, not measured).
///
/// The error says which trigger fired and which part is missing, and tells the reader what to write.
pub fn check_environment_reach(reading: &Reading) -> Result<()> {
    if reading.capability.is_none() || reading.question.is_some() {
        return Ok(());
    }
    let workflows: Vec<&str> = reading
        .deliverables
        .iter()
        .filter(|d| {
            d.action != DeliverableAction::Delete && d.path.starts_with(".github/workflows/")
        })
        .map(|d| d.path.as_str())
        .collect();
    let behavior: Vec<Vec<Vec<EnvWord>>> = reading
        .acceptance_criteria
        .iter()
        .filter(|c| c.kind == CriterionKind::Behavior)
        .map(|c| scan_segments(&c.text))
        .collect();
    let host_action = behavior.iter().any(|s| has_host_action(s));
    let located_read = behavior
        .iter()
        .any(|s| names_source(s, &ENV_LOCATED_SOURCES, false));
    let summary = scan_segments(&reading.summary);
    let evidence = names_source(&summary, &ENV_EVIDENCE_SOURCES, true);
    // A cache or stored artifact is tied to a ref: D1 a CI place with a cache word, D2 a reused CI result tied
    // to another ref, D3 a workflow deliverable with a cache word in a behavior criterion or the summary.
    let names_action = reading
        .acceptance_criteria
        .iter()
        .filter(|c| c.kind == CriterionKind::Behavior)
        .any(|c| names_actions_cache(&c.text));
    let mentions_cache = |segments: &[Vec<EnvWord>]| {
        segments.iter().any(|seg| {
            seg.iter()
                .any(|w| ENV_CACHE_WORDS.contains(&w.lower.as_str()))
        })
    };
    let has_workflow = !workflows.is_empty();
    let cache_trigger = names_action
        || behavior.iter().any(|segments| {
            segments
                .iter()
                .any(|seg| segment_has_cache_scope_trigger(seg, has_workflow))
        })
        || (has_workflow
            && (behavior.iter().any(|s| mentions_cache(s))
                || mentions_cache(&summary)
                || names_actions_cache(&reading.summary)));
    if workflows.is_empty() && !host_action && !located_read && !evidence && !cache_trigger {
        return Ok(());
    }
    let environments = environment_assumptions(reading);
    let mut triggers: Vec<String> = Vec::new();
    let mut problems: Vec<String> = Vec::new();
    if !workflows.is_empty() || host_action || located_read {
        if !workflows.is_empty() {
            triggers.push(format!(
                "it adds a CI workflow deliverable ({})",
                workflows.join(", ")
            ));
        }
        if host_action {
            triggers.push(
                "a behavior criterion assigns a push, pull request, GitHub API call or CI write"
                    .into(),
            );
        }
        if located_read {
            triggers.push(
                "a behavior criterion reads the records branch or git history at runtime".into(),
            );
        }
        let has =
            |words: &[String], list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
        let complete = environments.iter().any(|text| {
            let words = plain_words(text);
            let local = has(&words, &ENV_LOCAL_SITE_WORDS);
            has(&words, &ENV_SITE_WORDS)
                && has(&words, &ENV_PERMISSION_WORDS)
                && has(&words, &ENV_DATA_WORDS)
                && (!(host_action && local)
                    || (words.iter().any(|w| w == "origin") && has(&words, &ENV_ABSENT_WORDS)))
        });
        if !complete {
            let words: Vec<String> = environments.iter().flat_map(|t| plain_words(t)).collect();
            let mut missing: Vec<&str> = Vec::new();
            if environments.is_empty() {
                missing.push("an assumption that starts `Environment:`");
            }
            if !has(&words, &ENV_SITE_WORDS) {
                missing.push(
                    "the site that performs the action (CI job, producer working copy, local run)",
                );
            }
            if !has(&words, &ENV_PERMISSION_WORDS) {
                missing.push("its read or write permissions");
            }
            if !has(&words, &ENV_DATA_WORDS) {
                missing.push("the refs or data it can reach");
            }
            if missing.is_empty() {
                missing.push(
                    "the case with no origin or a non-GitHub origin, which a local site must state",
                );
            }
            problems.push(format!(
                "it has no complete `Environment:` assumption; missing {}. Repair: add an assumption that \
                 starts `Environment:` and says who performs the action and where, its read or write \
                 permissions, and the refs or data it can reach; for a local working copy also say what \
                 happens with no origin, a non-GitHub origin and a GitHub origin",
                missing.join("; ")
            ));
        }
    }
    if evidence {
        triggers.push("its summary cites job records or history as a source".into());
        let figure = reading.assumptions.iter().any(|a| quotes_counted_figure(a));
        let file = environments.iter().any(|a| names_reachable_file(a));
        if !figure && !file {
            problems.push(
                "no assumption quotes the counted figures (for example `3 jobs` or `40%`) and no \
                 `Environment:` assumption lists a reachable data or doc file; the records are not in the \
                 producer's working copy. Repair: quote the figures inline in an assumption, or list the \
                 file that holds them in an `Environment:` assumption"
                    .into(),
            );
        }
    }
    let place_problems = problems.len();
    if cache_trigger {
        triggers.push(
            "it describes a CI cache, a stored artifact or a CI result reused from another ref"
                .into(),
        );
        let has =
            |words: &[String], list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
        // The best `Environment:` assumption that names the cache, artifact or result: the one lacking the
        // fewest parts. The union of all of them would let a CI block hide a missing part.
        let best = environments
            .iter()
            .map(|text| plain_words(text))
            .filter(|words| has(words, &ENV_CACHE_NOUN_WORDS))
            .map(|words| {
                let mut lacks: Vec<&str> = Vec::new();
                if !has(&words, &ENV_SAVE_WORDS) {
                    lacks.push("which ref and event saves it");
                }
                if !has(&words, &ENV_RESTORE_WORDS) {
                    lacks.push("which runs restore it");
                }
                if !has(&words, &ENV_WRITE_RIGHTS_WORDS) {
                    lacks.push("which runs may write shared entries");
                }
                if !names_ref_scope(&words) {
                    lacks.push("the ref scope");
                }
                lacks
            })
            .min_by_key(Vec::len);
        let repair = "Repair: add one assumption that starts `Environment:`, names the cache, artifact or \
                      result and states its save scope, restore scope and write rights, for example \
                      \"Environment: the CI cache is saved by the main branch push run, restored by pull \
                      request runs of the same branch and by main, written only by main\"";
        match best {
            Some(lacks) if lacks.is_empty() => {}
            Some(lacks) => problems.push(format!(
                "the `Environment:` assumption that names the cache, artifact or result lacks {}. {repair}",
                lacks.join("; ")
            )),
            None => problems.push(format!(
                "no `Environment:` assumption names the cache, artifact or result; it must state which ref \
                 and event saves it; which runs restore it; which runs may write shared entries; the ref \
                 scope. {repair}"
            )),
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    let mut tails: Vec<&str> = Vec::new();
    if place_problems > 0 {
        tails.push("who performs it, where, with what permissions and what data it reaches");
    }
    if problems.len() > place_problems {
        tails.push(
            "which ref saves the cache or artifact, which runs restore it and which runs may write \
             shared entries",
        );
    }
    bail!(
        "the reading was refused because {}, and nothing in the reading says {}: {}",
        triggers.join("; and "),
        tails.join(", or "),
        problems.join("; and ")
    )
}

/// The `Existing code:` assumptions of a reading: those whose trimmed text starts with that label, in any case.
pub(super) fn existing_code_assumptions(reading: &Reading) -> Vec<&str> {
    reading
        .assumptions
        .iter()
        .map(|a| a.trim())
        .filter(|a| a.to_lowercase().starts_with("existing code:"))
        .collect()
}

/// Whether `text` names a path under `crates/` or `docs/` (the root followed by a letter or digit) that is not
/// in `creates`, the paths the job adds. Tokens split on white space, quotes, brackets, commas, semicolons and
/// backticks, and a trailing `.` or `:` is dropped.
pub(super) fn names_existing_path(text: &str, creates: &[&str]) -> bool {
    text.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | '\'' | '"' | '(' | ')' | '[' | ']' | '`')
    })
    .map(|token| token.trim_end_matches(['.', ':']))
    .any(|token| {
        ["crates/", "docs/"].iter().any(|root| {
            token
                .strip_prefix(root)
                .is_some_and(|rest| rest.chars().next().is_some_and(char::is_alphanumeric))
        }) && !creates.contains(&token)
    })
}

/// Whether a criterion requires an existing code section that reuses or extends what it lists: the words
/// "existing code section", then a reuse or extend word within 12 words, with no negator (no, not, never,
/// without, nothing, nor, cannot) from 3 words before the phrase through that word. A criterion such as "the
/// existing code in section 3 is unchanged" or "no existing code section is needed, nothing to reuse" fails.
pub(super) fn requires_existing_code_section(text: &str) -> bool {
    const REUSE: [&str; 8] = [
        "reuse",
        "reuses",
        "reused",
        "reusing",
        "extend",
        "extends",
        "extended",
        "extending",
    ];
    const NEGATORS: [&str; 7] = ["no", "not", "never", "without", "nothing", "nor", "cannot"];
    let lower = text
        .to_lowercase()
        .replace("n't", " not")
        .replace("n\u{2019}t", " not");
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    (0..words.len()).any(|i| {
        if words.get(i..i + 3) != Some(&["existing", "code", "section"][..]) {
            return false;
        }
        let from = i + 3;
        let Some(offset) = words[from..words.len().min(from + 12)]
            .iter()
            .position(|w| REUSE.contains(w))
        else {
            return false;
        };
        !words[i.saturating_sub(3)..=from + offset]
            .iter()
            .any(|w| NEGATORS.contains(w))
    })
}

/// Refuses a design reading that does not list the existing code it changes or reuses: it needs an assumption
/// that starts `Existing code:` and names a `crates/` or `docs/` path the job does not create, and a criterion
/// that requires an existing code section that reuses or extends it. Root cause this check removes: no
/// inventory of existing code was required before a design reading was accepted, so a design that rebuilds or
/// contradicts what the repository already holds was accepted; jobs 20261026-043137-zc0v and
/// 20261026-065046-0c1d are the design jobs that were accepted that way. It applies when the reading has a
/// capability and no question and its class of work is `design`; every other class, a question and a decline
/// are not affected. It reads only the reading (deliverable paths, assumptions, criteria), never the
/// repository; `check_reading_references` compares the named paths with the snapshot when the files are known.
/// This check refuses more readings; the higher refusal rate is intended. A replay of accepted readings
/// (`replay`) holds a job that newly refuses more than 10% unless the job's criteria declare a share, as
/// "expected N% of newly refused readings". The error names the `Existing code:` label and tells the reader
/// what to list.
pub fn check_design_existing_code(reading: &Reading) -> Result<()> {
    if reading.capability.is_none()
        || reading.question.is_some()
        || reading.class_of_work != "design"
    {
        return Ok(());
    }
    let creates: Vec<&str> = reading
        .deliverables
        .iter()
        .filter(|d| d.action == DeliverableAction::Create)
        .map(|d| d.path.as_str())
        .collect();
    if !existing_code_assumptions(reading)
        .into_iter()
        .any(|a| names_existing_path(a, &creates))
    {
        bail!(
            "the reading was refused because it is a design reading with no `Existing code:` assumption that \
             names a crates/ or docs/ path the job does not create ({}); the design was written without an \
             inventory of what is already there. Read the code, then add an assumption that starts \
             `Existing code:` and lists the crates/ or docs/ files, functions and docs the design changes or \
             reuses, not the files the job creates",
            if creates.is_empty() {
                "it creates none".to_string()
            } else {
                format!("it creates {}", creates.join(", "))
            }
        );
    }
    if !reading
        .acceptance_criteria
        .iter()
        .any(|c| requires_existing_code_section(&c.text))
    {
        bail!(
            "the reading was refused because it is a design reading whose criteria do not require the design to \
             reuse or extend the code its `Existing code:` assumption lists; add a criterion that requires an \
             existing code section that reuses or extends those files, for example 'The design has an Existing \
             code section that reuses or extends <path>' (the words existing code section, then reuses or \
             extends, with no \"no\" or \"not\" before them)"
        );
    }
    Ok(())
}
