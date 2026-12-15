//! Articles 6 and 7. See voting-app/docs/ELECTION_RULES.md for the council's
//! interpretation. "Valid votes cast" is the sum of ticks for one office.
use std::collections::HashMap;

#[pyo3::pyfunction]
pub fn calculate_thresholds(
    vacancies: i64,
    valid_votes_cast: i64,
    participants: u64,
) -> (f64, u64) {
    if vacancies <= 0 {
        return (0.0, 0);
    }
    (
        valid_votes_cast as f64 / (2.0 * vacancies as f64),
        (u128::from(participants) * 2).div_ceil(5) as u64,
    )
}

#[pyo3::pyfunction]
pub fn check_candidate_elected(
    votes: i64,
    threshold_6a: f64,
    threshold_6b: u64,
) -> (bool, bool, bool) {
    let a = votes as f64 > threshold_6a;
    let b = votes >= 0 && votes as u64 >= threshold_6b;
    (a && b, a, b)
}

/// A passing candidate wins iff strictly above the first excluded score.
/// This also excludes the whole tied group at a contested cutoff.
#[pyo3::pyfunction]
pub fn elected(scores: Vec<(i64, bool, bool)>, vacancies: i64) -> Vec<bool> {
    let mut passing: Vec<_> = scores
        .iter()
        .filter_map(|&(votes, a, b)| (a && b).then_some(votes))
        .collect();
    passing.sort_unstable_by(|a, b| b.cmp(a));
    let excluded = passing.get(vacancies.max(0) as usize);
    scores
        .into_iter()
        .map(|(votes, a, b)| a && b && excluded.is_none_or(|&limit| votes > limit))
        .collect()
}

/// Unanimity needs at least three counters. A strict majority is enough
/// for comparison against individual helpers, never for accepting a tally.
#[pyo3::pyfunction]
pub fn consensus(counts: Vec<i64>) -> (&'static str, Option<i64>) {
    let mut frequencies = HashMap::new();
    for &count in &counts {
        *frequencies.entry(count).or_insert(0usize) += 1;
    }
    let state = match counts.len() {
        0 => "no_data",
        1 | 2 => "insufficient",
        _ if frequencies.len() == 1 => "ok",
        _ => "mismatch",
    };
    let majority = frequencies
        .into_iter()
        .find_map(|(n, freq)| (freq > counts.len() / 2).then_some(n));
    (state, majority)
}

#[pyo3::pyfunction]
pub fn out_of_sync(
    counts: HashMap<String, HashMap<i64, i64>>,
    modes: HashMap<i64, Option<i64>>,
) -> Vec<String> {
    let comparable: Vec<_> = modes
        .into_iter()
        .filter_map(|(id, m)| Some((id, m?)))
        .collect();
    counts
        .into_iter()
        .filter_map(|(helper, totals)| {
            let errors = comparable
                .iter()
                .filter(|(id, mode)| totals.get(id).unwrap_or(&0) != mode)
                .count();
            (errors * 10 > comparable.len() * 3).then_some(helper)
        })
        .collect()
}

/// Apply the same tally rules as the live display before advancing a round.
/// Only the first round includes postal ballots and postal participants.
#[pyo3::pyfunction]
pub fn next_slate(
    vacancies: i64,
    round: i64,
    in_person: u64,
    postal_voters: u64,
    // candidate ID, digital, paper, postal, requested for the next ballot
    candidates: Vec<(i64, i64, i64, i64, bool)>,
) -> (Vec<i64>, Vec<i64>, i64, i64) {
    let participants = in_person + if round == 1 { postal_voters } else { 0 };
    let totals: Vec<_> = candidates
        .iter()
        .map(|&(_, digital, paper, postal, _)| {
            digital + paper + if round == 1 { postal } else { 0 }
        })
        .collect();
    let (a, b) = calculate_thresholds(vacancies, totals.iter().sum(), participants);
    let scores = totals
        .into_iter()
        .map(|total| {
            let (_, pa, pb) = check_candidate_elected(total, a, b);
            (total, participants > 0 && pa, pb)
        })
        .collect();
    let mut winners = Vec::new();
    let mut carry = Vec::new();
    for ((id, _, _, _, requested), won) in candidates.into_iter().zip(elected(scores, vacancies)) {
        if won {
            winners.push(id);
        } else if requested {
            carry.push(id);
        }
    }
    let remaining = (vacancies - winners.len() as i64).max(0);
    let limit = remaining.min(carry.len() as i64);
    (winners, carry, remaining, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn postal_votes_and_participants_only_in_first_round() {
        let votes = vec![(1, 1, 1, 8, true), (2, 3, 1, 0, true)];
        assert_eq!(
            next_slate(1, 1, 5, 8, votes.clone()),
            (vec![1], vec![2], 0, 0)
        );
        assert_eq!(next_slate(1, 2, 5, 8, votes), (vec![2], vec![1], 0, 0));
    }
    #[test]
    fn thresholds_and_fractional_rounding() {
        assert_eq!(calculate_thresholds(0, 100, 10), (0., 0));
        assert_eq!(calculate_thresholds(2, 60, 31), (15., 13));
        assert_eq!(check_candidate_elected(15, 15., 13), (false, false, true));
        assert_eq!(check_candidate_elected(13, 12.5, 13), (true, true, true));
    }
    #[test]
    fn contested_cutoff_only() {
        let votes = vec![
            (18, true, true),
            (20, true, true),
            (18, true, true),
            (40, true, false),
        ];
        assert_eq!(elected(votes.clone(), 2), [false, true, false, false]);
        assert_eq!(elected(votes.clone(), 3), [true, true, true, false]);
        assert_eq!(elected(votes, 0), [false; 4]);
    }
    #[test]
    fn helpers_must_agree() {
        assert_eq!(consensus(vec![1, 1]), ("insufficient", Some(1)));
        assert_eq!(consensus(vec![2, 1, 2]), ("mismatch", Some(2)));
        assert_eq!(consensus(vec![1, 1, 2, 2]), ("mismatch", None));
        assert_eq!(consensus(vec![2, 2, 2]), ("ok", Some(2)));
    }
}
