//! Resolving a job's forecasts and scoring them (design §9).

use crate::store::{JobRecords, Records};
use athena_data::config::ReferencePriors;
use athena_data::records::{
    Candidate, Forecast, Intervention, Invocation, OutcomeState, Role, Score, Totals, Verdict,
    Verification,
};
use athena_data::{JobId, Provenance, Quantity, RecordId, Unit};
use athena_score::{JobFacts, PastJob, RulesVersion, reference_forecast, score_records};
use std::collections::BTreeSet;

/// The resolved history the reference forecaster learns from: every closed, scored job.
pub fn history(records: &Records) -> Vec<PastJob> {
    let mut past = Vec::new();
    for job in records.request_jobs() {
        let Some(score) = job.latest_score() else {
            continue;
        };
        let outcome = |event: &str| {
            score
                .events
                .iter()
                .find(|e| e.event == event)
                .and_then(|e| e.outcome)
        };
        past.push(PastJob {
            class: job.class().unwrap_or("other").to_string(),
            reading_accepted: score
                .events
                .iter()
                .filter(|e| e.event == "reading_accepted")
                .filter_map(|e| e.outcome)
                .collect(),
            verification_passed: outcome("verification_passes"),
            user_intervened: outcome("user_intervenes"),
            cost_execution_usd: score
                .quantities
                .iter()
                .find(|q| q.quantity == "cost_usd" && !q.provisional)
                .map(|q| q.actual),
            wall_time_execution_s: score
                .quantities
                .iter()
                .find(|q| q.quantity == "wall_time_s")
                .map(|q| q.actual),
        });
    }
    past
}

/// The reference forecast for a class, and a one-line basis for it.
pub fn reference(priors: &ReferencePriors, class: &str, records: &Records) -> (Forecast, String) {
    let past = history(records);
    let in_class = past.iter().filter(|j| j.class == class).count();
    let basis = if past.is_empty() {
        "Computed by Athena from the priors in athena.toml; no job has been scored yet.".to_string()
    } else if in_class >= athena_score::MIN_CLASS_HISTORY {
        format!(
            "Computed by Athena from {in_class} scored {class} jobs and the priors in athena.toml."
        )
    } else {
        format!(
            "Computed by Athena from {} scored jobs and the priors in athena.toml.",
            past.len()
        )
    };
    (reference_forecast(priors, class, &past), basis)
}

/// Sums a set of invocation costs into one quantity with honest provenance.
pub fn sum_costs<'a>(
    invocations: impl IntoIterator<Item = &'a Invocation>,
    what: &str,
) -> Quantity {
    let invocations: Vec<&Invocation> = invocations.into_iter().collect();
    let value = crate::store::positive_zero(invocations.iter().map(|i| i.cost.best_lower()).sum());
    if invocations
        .iter()
        .all(|i| i.cost.provenance() == Provenance::Reported)
    {
        return Quantity::reported(
            value,
            Unit::Usd,
            format!("sum of the reported costs of {what}"),
        );
    }
    let upper: Option<f64> = invocations
        .iter()
        .map(|i| i.cost.value().or(i.cost.upper()))
        .sum();
    Quantity::estimated(
        Some(value),
        Unit::Usd,
        format!("sum of the costs of {what}; some are bounds"),
        Some(value),
        upper,
    )
    .unwrap_or_else(|_| {
        Quantity::estimated(
            Some(value),
            Unit::Usd,
            format!("sum of the costs of {what}"),
            None,
            None,
        )
        .expect("non-negative")
    })
}

/// The totals an outcome records.
pub fn totals(invocations: &[Invocation], wall_time_execution: Option<f64>) -> Totals {
    let sums = athena_gate::reconcile::sums(invocations.iter());
    Totals {
        cost_all: sum_costs(invocations.iter(), "every invocation of the job"),
        cost_execution: sum_costs(
            invocations.iter().filter(|i| i.role != Role::Reader),
            "the producer and verifier invocations",
        ),
        wall_time_execution: wall_time_execution.map(|s| {
            Quantity::measured(
                s,
                Unit::Seconds,
                "athena clock, from dispatch to the final verdict, less any wait for the build folder",
            )
        }),
        tokens: sums.tokens,
        invocations: sums.invocations,
    }
}

/// The seconds an agent was running for a job: the `started_at..ended_at` intervals of its non-reader
/// invocations, merged so that overlapping runs count once (the busy-interval model of the throughput view).
/// Reader runs come before dispatch and are left out; so are intervals that end before they start. `None` when
/// no such invocation remains, so the caller can fall back to another measure.
///
/// The scope guard's T5 signal reads this, so that build, check, queue and landing waits between agent runs
/// do not count as agent time.
pub fn active_seconds(invocations: &[Invocation]) -> Option<f64> {
    let mut spans: Vec<(jiff::Timestamp, jiff::Timestamp)> = invocations
        .iter()
        .filter(|i| i.role != Role::Reader && i.ended_at >= i.started_at)
        .map(|i| (i.started_at, i.ended_at))
        .collect();
    if spans.is_empty() {
        return None;
    }
    spans.sort();
    let mut total = 0.0;
    let (mut start, mut end) = spans[0];
    for &(s, e) in &spans[1..] {
        if s <= end {
            end = end.max(e);
        } else {
            total += end.duration_since(start).as_secs_f64();
            (start, end) = (s, e);
        }
    }
    total += end.duration_since(start).as_secs_f64();
    Some(total)
}

/// What happened, as the closing path tracks it.
#[derive(Debug, Clone, Default)]
pub struct Happened {
    /// The final verdict, if verification ran; `Some(false)` for a failure before verification.
    pub verification_passed: Option<bool>,
    pub changed_paths: BTreeSet<String>,
    pub wall_time_execution_s: Option<f64>,
    pub state: Option<OutcomeState>,
    /// Why the job ended where it did, when it did not land.
    pub reason: Option<String>,
}

/// What a closing commit adds that the score reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct Closing<'a> {
    pub candidate: Option<&'a Candidate>,
    pub verification: Option<&'a Verification>,
    pub wall_time_execution_s: Option<f64>,
}

/// Scores a job from its records: the committed ones in `job`, every invocation (committed or new) in
/// `invocations`, what the closing commit adds, and the interventions in `records`, which must be the
/// records the closing commit is built on. The gate recomputes the score from the commit with the same
/// function, so it must see what the commit will hold (M27).
pub fn score(
    job: &JobRecords,
    records: &Records,
    invocations: &[Invocation],
    closing: Closing<'_>,
    cause: Option<RecordId>,
    at: jiff::Timestamp,
) -> Score {
    let id: &JobId = job.id();
    let interventions: Vec<&Intervention> = records.interventions_for(id);
    score_records(
        RulesVersion::CURRENT,
        &JobFacts {
            job: id,
            readings: &job.readings,
            corrections: &job.corrections,
            dispatched: job.job.as_ref(),
            invocations,
            candidate: closing.candidate,
            verification: closing.verification,
            wall_time_execution_s: closing.wall_time_execution_s,
            interventions: &interventions,
        },
        cause,
        at,
    )
}

/// Whether a final verdict passed.
pub fn passed(verdict: Verdict) -> bool {
    verdict == Verdict::Pass
}

pub use athena_score::rescore;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::planning_cost_tests::invocation;

    fn run(seq: u32, role: Role, from_min: i64, to_min: i64) -> Invocation {
        let job = JobId::parse("20261026-000001-aaaa").unwrap();
        let mut i = invocation(&job, seq, role, 0.1);
        i.started_at = jiff::Timestamp::from_second(from_min * 60).unwrap();
        i.ended_at = jiff::Timestamp::from_second(to_min * 60).unwrap();
        i
    }

    #[test]
    fn active_seconds_merges_overlap_and_skips_readers_and_bad_intervals() {
        // Two overlapping runs merge: 0..30 and 20..40 are 40 minutes, then 100..110 adds 10.
        let runs = [
            run(1, Role::Producer, 0, 30),
            run(2, Role::Planner, 20, 40),
            run(3, Role::Verifier, 100, 110),
        ];
        assert_eq!(active_seconds(&runs), Some(50.0 * 60.0));
        // A reader is left out, and an interval that ends before it starts is skipped.
        let runs = [
            run(1, Role::Reader, 0, 500),
            run(2, Role::Producer, 10, 20),
            run(3, Role::Verifier, 90, 40),
        ];
        assert_eq!(active_seconds(&runs), Some(10.0 * 60.0));
        // Nothing to count: no invocation, or only a reader, or only an inverted interval.
        assert_eq!(active_seconds(&[]), None);
        assert_eq!(active_seconds(&[run(1, Role::Reader, 0, 30)]), None);
        assert_eq!(active_seconds(&[run(1, Role::Producer, 30, 0)]), None);
    }
}
