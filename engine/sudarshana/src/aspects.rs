//! Relationships and graha drishti (core_logic/aspects_friendships.py; docs/SOURCES.md sections 2 and 6): the natural
//! relationships of BPHS 3.55 (the nodes by the table in common use), the temporary ones of 3.56, the five-fold compound of
//! 3.57-58, and the drishti virupas of BPHS 26 with B. V. Raman's reading of the special aspects.

use crate::natal::{exaltation, moolatrikona, RASI_LORDS};
use crate::py::norm360;

pub const GRAHA_LIST: [&str; 9] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];

fn node_columns(p: &str) -> (i64, i64) {
    match p {
        "Sun" | "Moon" => (4, 4),
        "Mars" => (4, 2),
        "Mercury" | "Jupiter" => (3, 3),
        "Venus" => (2, 2),
        _ => (2, 4), // Saturn
    }
}
const NODE_ROW: [i64; 9] = [4, 4, 4, 3, 3, 2, 2, 0, 2];

/// The natural relationship row of one of the seven by BPHS 3.55: friends the lords of the 2nd, 4th, 5th, 8th, 9th and 12th
/// from its moolatrikona and its exaltation's lord, enemies the others, neutral a lord that is both.
fn natural_row(p: &str) -> [i64; 9] {
    let mt = moolatrikona(p).map_or(0, |m| m.0);
    let ex = exaltation(p).map_or(0, |e| e.0);
    let lord = |h: i64| RASI_LORDS[((mt + h - 1).rem_euclid(12)) as usize];
    let mut friend: Vec<&str> = [2, 4, 5, 8, 9, 12].iter().map(|&h| lord(h)).collect();
    friend.push(RASI_LORDS[ex as usize]);
    let enemy: Vec<&str> = [1, 3, 6, 7, 10, 11].iter().map(|&h| lord(h)).collect();
    let mut row = [0i64; 9];
    for (i, q) in GRAHA_LIST[..7].iter().enumerate() {
        row[i] = if *q == p {
            0
        } else if friend.contains(q) && enemy.contains(q) {
            3
        } else if friend.contains(q) {
            2
        } else {
            4
        };
    }
    let (r, k) = node_columns(p);
    row[7] = r;
    row[8] = k;
    row
}

/// NAISARGIKA_MATRIX: 0 self, 2 friend, 3 neutral, 4 enemy.
pub fn naisargika(i: usize, j: usize) -> i64 {
    if i >= 7 { NODE_ROW[j] } else { natural_row(GRAHA_LIST[i])[j] }
}

/// "Friend", "Neutral", "Enemy" or "Self" of p1 towards p2.
pub fn natural_relationship(p1: &str, p2: &str) -> &'static str {
    if p1 == p2 {
        return "Self";
    }
    let (Some(i), Some(j)) = (GRAHA_LIST.iter().position(|p| *p == p1), GRAHA_LIST.iter().position(|p| *p == p2)) else { return "Neutral" };
    match naisargika(i, j) {
        2 => "Friend",
        4 => "Enemy",
        0 => "Self",
        _ => "Neutral",
    }
}

/// "Temporary Friend" in the 2nd, 3rd, 4th, 10th, 11th or 12th from p1, else "Temporary Enemy".
pub fn tatkalika_relationship(p1_sign: i64, p2_sign: i64) -> &'static str {
    if [2, 3, 4, 10, 11, 12].contains(&((p2_sign - p1_sign).rem_euclid(12) + 1)) { "Temporary Friend" } else { "Temporary Enemy" }
}

/// The five-fold relationship of p1 towards p2: (score, English name, Sanskrit name).
pub fn panchadha_maitri(p1: &str, p2: &str, s1: i64, s2: i64) -> (i64, &'static str, &'static str) {
    if p1 == p2 {
        return (0, "Self", "Svastha");
    }
    match (natural_relationship(p1, p2), tatkalika_relationship(s1, s2)) {
        ("Friend", "Temporary Friend") => (2, "Great Friend", "Ati-Mitra"),
        ("Friend", _) => (0, "Neutral", "Sama"),
        ("Neutral", "Temporary Friend") | ("Self", "Temporary Friend") => (1, "Friend", "Mitra"),
        ("Neutral", _) | ("Self", _) => (-1, "Enemy", "Satru"),
        ("Enemy", "Temporary Friend") => (0, "Neutral", "Sama"),
        _ => (-2, "Great Enemy", "Ati-Satru"),
    }
}

/// The sphuta drishti of a planet on a point `diff` degrees ahead (BPHS 26), the special aspects' bonus added, on 0..`full`.
pub fn parasara_drik_virupas(diff: f64, planet: &str, full: f64) -> f64 {
    let d = norm360(diff);
    let mut v = if !(30.0..300.0).contains(&d) {
        0.0
    } else if d < 60.0 {
        (d - 30.0) / 2.0
    } else if d < 90.0 {
        d - 60.0 + 15.0
    } else if d < 120.0 {
        (120.0 - d) / 2.0 + 30.0
    } else if d < 150.0 {
        150.0 - d
    } else if d < 180.0 {
        (d - 150.0) * 2.0
    } else {
        (300.0 - d) / 2.0
    };
    let (bonus, ranges): (f64, &[(f64, f64)]) = match planet {
        "Mars" => (15.0, &[(90.0, 120.0), (210.0, 240.0)]),
        "Jupiter" => (30.0, &[(120.0, 150.0), (240.0, 270.0)]),
        "Saturn" => (45.0, &[(60.0, 90.0), (270.0, 300.0)]),
        _ => (0.0, &[]),
    };
    if ranges.iter().any(|&(lo, hi)| lo <= d && d < hi) {
        v += bonus;
    }
    v.clamp(0.0, 60.0) * full / 60.0
}
