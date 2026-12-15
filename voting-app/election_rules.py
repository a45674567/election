"""Adapt the Rust election rules to the existing report and template dictionaries."""

from frca_native import calculate_thresholds, check_candidate_elected, elected


def resolve_elected_status(candidates, vacancies):
    scores = [(c["total"], bool(c.get("passes_6a")), bool(c.get("passes_6b")))
              for c in candidates]
    for candidate, won in zip(candidates, elected(scores, vacancies), strict=True):
        candidate["elected"] = won
