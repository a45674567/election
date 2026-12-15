//! Use the request's own SQLite connection. The caller wraps each operation
//! in a connection context (commit on success, rollback on any error).
use pyo3::{exceptions::PyValueError, prelude::*};
use rand::Rng;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

pub const CODE_CHARS: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
pub const CODE_LENGTH: usize = 6;

#[pyfunction]
pub fn hash_code(code: &str) -> String {
    format!("{:x}", Sha256::digest(code.to_uppercase().as_bytes()))
}

/// Hash the exact exported bytes, including case and the trailing newline.
/// This is a file comparison aid, not a signature or a ballot identifier.
#[pyfunction]
pub fn tally_checksum(export: &[u8]) -> String {
    format!("{:x}", Sha256::digest(export))
}

#[pyfunction]
pub fn generate_codes(db: &Bound<'_, PyAny>, election: i64, count: usize) -> PyResult<Vec<String>> {
    let mut codes = Vec::new();
    let mut rng = rand::rng();
    for _ in 0..count.saturating_mul(10) {
        let code: String = (0..CODE_LENGTH)
            .map(|_| CODE_CHARS.as_bytes()[rng.random_range(0..CODE_CHARS.len())] as char)
            .collect();
        let cursor = db.call_method1(
            "execute",
            (
                "INSERT INTO codes (election_id,code_hash,plaintext) VALUES (?,?,?)
             ON CONFLICT(code_hash) DO NOTHING",
                (election, hash_code(&code), &code),
            ),
        )?;
        if cursor.getattr("rowcount")?.extract::<i64>()? == 1 {
            codes.push(code);
            if codes.len() == count {
                break;
            }
        }
    }
    if codes.len() != count {
        return Err(PyValueError::new_err("Failed to allocate unique codes"));
    }
    Ok(codes)
}

type Db<'a> = Bound<'a, PyAny>;

/// Validate the submitted office fields and derive warnings from the active
/// slate. Recheck the slate under the write lock before recording the vote.
#[pyfunction]
pub fn validate(
    db: &Db<'_>,
    election: i64,
    choices: HashMap<i64, Vec<i64>>,
) -> PyResult<(Vec<i64>, Vec<String>)> {
    let offices = db.call_method1(
        "execute",
        (
            "SELECT id,name,max_selections FROM offices WHERE election_id=? ORDER BY sort_order",
            (election,),
        ),
    )?;
    let mut selected = Vec::new();
    let mut warnings = Vec::new();
    for office in offices.try_iter()? {
        let row = office?;
        let id = row.get_item(0)?.extract::<i64>()?;
        let name = row.get_item(1)?.extract::<String>()?;
        let limit = row.get_item(2)?.extract::<usize>()?;
        let ids = choices.get(&id).map(Vec::as_slice).unwrap_or_default();
        if ids.len() > limit {
            return Err(PyValueError::new_err(format!(
                "Too many selections for {name}. Maximum is {limit}."
            )));
        }
        let mut active = HashSet::new();
        for candidate in db
            .call_method1(
                "execute",
                (
                    "SELECT id FROM candidates WHERE active=1 AND office_id=?",
                    (id,),
                ),
            )?
            .try_iter()?
        {
            active.insert(candidate?.get_item(0)?.extract::<i64>()?);
        }
        if ids.len() < limit.min(active.len()) {
            warnings.push(format!("{name}: you selected {} of {limit}", ids.len()));
        }
        for &candidate in ids {
            if !active.remove(&candidate) {
                return Err(PyValueError::new_err("Invalid selection."));
            }
            selected.push(candidate);
        }
    }
    Ok((selected, warnings))
}

struct Ballot<'a> {
    election: i64,
    round: i64,
    hash: &'a str,
    selections: &'a [i64],
}

impl Ballot<'_> {
    fn check(&self, db: &Db<'_>) -> PyResult<bool> {
        let open = db
            .call_method1(
                "execute",
                (
                    "SELECT 1 FROM elections WHERE id=? AND current_round=? AND voting_open=1",
                    (self.election, self.round),
                ),
            )?
            .call_method0("fetchone")?;
        if open.is_none() {
            return Err(PyValueError::new_err("Voting is no longer open."));
        }
        let available = db
            .call_method1(
                "execute",
                (
                    "SELECT 1 FROM codes WHERE election_id=? AND code_hash=? AND used=0",
                    (self.election, self.hash),
                ),
            )?
            .call_method0("fetchone")?;
        if available.is_none() {
            return Ok(false);
        }
        let mut seen = HashSet::new();
        let mut by_office = HashMap::<i64, usize>::new();
        for &id in self.selections {
            let row = db.call_method1("execute",(
                "SELECT o.id, o.max_selections FROM candidates c JOIN offices o ON o.id=c.office_id
                 WHERE c.id=? AND o.election_id=? AND c.active=1", (id,self.election)))?.call_method0("fetchone")?;
            if row.is_none() || !seen.insert(id) {
                return Err(PyValueError::new_err("Invalid selection."));
            }
            let n = by_office.entry(row.get_item(0)?.extract()?).or_default();
            *n += 1;
            if *n > row.get_item(1)?.extract::<usize>()? {
                return Err(PyValueError::new_err("Too many selections."));
            }
        }
        Ok(true)
    }

    fn cast(&self, db: &Db<'_>) -> PyResult<bool> {
        let available = self.check(db)?;
        db.call_method1(
            "execute",
            (
                "DELETE FROM provisional_ballots WHERE code_hash=?",
                (self.hash,),
            ),
        )?;
        if !available {
            return Ok(false);
        }
        db.call_method1(
            "execute",
            (
                "UPDATE codes SET used=1 WHERE election_id=? AND code_hash=? AND used=0",
                (self.election, self.hash),
            ),
        )?;
        // No code or voter identity in the permanent ballot rows.
        for &id in self.selections {
            db.call_method1("execute",(
                "INSERT INTO votes(election_id,round_number,candidate_id,source) VALUES(?,?,?,'digital')",
                (self.election,self.round,id)))?;
        }
        db.call_method1("execute",(
            "INSERT INTO round_counts(election_id,round_number,digital_ballot_count) VALUES(?,?,1)
             ON CONFLICT(election_id,round_number) DO UPDATE SET digital_ballot_count=digital_ballot_count+1",
            (self.election,self.round)))?;
        Ok(true)
    }
}

#[pyfunction]
#[pyo3(signature=(db, election, round, hash, selections, review_seconds=None))]
pub fn submit(
    db: &Db<'_>,
    election: i64,
    round: i64,
    hash: &str,
    selections: Vec<i64>,
    review_seconds: Option<u32>,
) -> PyResult<bool> {
    db.call_method1("execute", ("BEGIN IMMEDIATE",))?;
    let ballot = Ballot {
        election,
        round,
        hash,
        selections: &selections,
    };
    let Some(seconds) = review_seconds else {
        return ballot.cast(db);
    };
    if !ballot.check(db)? {
        return Ok(false);
    }
    let json =
        serde_json::to_string(&selections).map_err(|e| PyValueError::new_err(e.to_string()))?;
    db.call_method1("execute",(
        "INSERT INTO provisional_ballots(election_id,round_number,code_hash,selections,cast_deadline)
         VALUES(?,?,?,?,datetime('now','localtime',?))
         ON CONFLICT(code_hash) DO UPDATE SET election_id=excluded.election_id,
         round_number=excluded.round_number,selections=excluded.selections,cast_deadline=excluded.cast_deadline",
        (election,round,hash,json,format!("+{} seconds",u64::from(seconds)+2))))?;
    Ok(true)
}

/// The closing sweep and voting_open update share a write lock. Otherwise
/// a review could arrive after the sweep and be silently lost at close.
#[pyfunction]
pub fn sweep(db: &Db<'_>, closing: Option<(i64, i64)>) -> PyResult<Vec<(i64, i64, usize)>> {
    let mut recorded = Vec::new();
    if closing.is_none() && db.call_method1("execute",(
        "SELECT 1 FROM provisional_ballots WHERE cast_deadline <= datetime('now','localtime') LIMIT 1",
    ))?.call_method0("fetchone")?.is_none() { return Ok(recorded); }
    db.call_method1("execute", ("BEGIN IMMEDIATE",))?;
    let rows = db.call_method1("execute",(
        "SELECT p.election_id,p.round_number,p.code_hash,p.selections,e.voting_open,e.current_round
         FROM provisional_ballots p LEFT JOIN elections e ON e.id=p.election_id
         WHERE (p.election_id=?1 OR (?1 IS NULL AND p.cast_deadline<=datetime('now','localtime')))",
        (closing.map(|(id,_)| id),)))?.call_method0("fetchall")?;
    for row in rows.try_iter()? {
        let row = row?;
        let election = row.get_item(0)?.extract()?;
        let round = row.get_item(1)?.extract()?;
        let hash = row.get_item(2)?.extract::<String>()?;
        if row.get_item(4)?.extract::<Option<i64>>()? != Some(1)
            || row.get_item(5)?.extract::<i64>()? != round
        {
            db.call_method1(
                "execute",
                (
                    "DELETE FROM provisional_ballots WHERE code_hash=?",
                    (&hash,),
                ),
            )?;
            continue;
        }
        let selections: Vec<i64> = serde_json::from_str(&row.get_item(3)?.extract::<String>()?)
            .map_err(|_| PyValueError::new_err("Invalid provisional ballot"))?;
        let ballot = Ballot {
            election,
            round,
            hash: &hash,
            selections: &selections,
        };
        if ballot.cast(db)? {
            recorded.push((election, round, selections.len()));
        }
    }
    if let Some((id, round)) = closing {
        let changed = db.call_method1("execute",(
            "UPDATE elections SET voting_open=0 WHERE id=? AND current_round=? AND voting_open=1",
            (id,round)))?;
        if changed.getattr("rowcount")?.extract::<i64>()? != 1 {
            return Err(PyValueError::new_err("Round changed during close"));
        }
    }
    Ok(recorded)
}

#[cfg(test)]
mod tests {
    #[test]
    fn codes_match_existing_database() {
        assert_eq!(
            super::hash_code("abc"),
            "b5d4045c3f466fa91fe2cc6abe79232a1a57cdf104f7a26e716e0a1e2789df78"
        );
    }
}
