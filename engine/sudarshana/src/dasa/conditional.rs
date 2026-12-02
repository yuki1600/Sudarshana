//! Which nakshatra dasa suits a chart (core_logic/conditional_dasas.py; the "Conditional Nakshatra Dasa Methodology"
//! text, docs/SOURCES.md section 9). Parasara's condition (BPHS 46) only makes a dasa applicable: it beats Vimsottari
//! when its controlling planet is strong too, and among the applicable dasas the strongest controlling planet wins.
//! The text leaves its exceptions to judgement; the Python's module docstring lists the fixed rules taken here.
//! Points are indexed as in [`JChart`]: 0 Lagna, 1 Sun .. 7 Saturn, 8 Rahu, 9 Ketu.

use serde_json::{json, Value};

use super::DasaChart;
use crate::jchart::{JChart, POINTS};
use crate::natal as N;
use crate::py;
use crate::shadbala::{compound_relationships, NATURAL_RELATIONS_9};
use crate::strength as S;

const VIMSOTTARI: &str = "vimsottari_dasa";
/// "the very beginning or end of a sign"; the text gives no number
const SIGN_EDGE_DEGREES: f64 = 1.0;
/// NATURAL_RELATIONS_9's code
const ENEMY: i64 = 4;
/// own signs by point (dasa_systems.graha OWN_SIGNS)
const OWN_SIGNS: [(i64, i64); 10] = [(0, 0), (4, 4), (3, 3), (0, 7), (2, 5), (8, 11), (1, 6), (9, 10), (10, 10), (7, 7)];

/// (dasa, controlling planet, condition)
const DASAS: [(&str, usize, &str); 9] = [
    ("shodasottari_dasa", 5, "Lagna in Sun's hora in Sukla paksha or in Moon's hora in Krishna paksha"),
    ("dwadasottari_dasa", 9, "Lagna in Taurus or Libra navamsa"),
    ("ashtottari_dasa", 3, "Rahu in a quadrant or trine from the lagna lord, but not in lagna"),
    ("panchottari_dasa", 6, "Lagna in Cancer dwadasamsa"),
    ("sataabdika_dasa", 1, "Lagna in the same sign in rasi and navamsa"),
    ("chaturaseeti_sama_dasa", 7, "The 10th lord in the 10th"),
    ("dwi_saptati_sama_dasa", 8, "Lagna lord in the 7th or 7th lord in lagna"),
    ("shashti_hayani_dasa", 2, "Sun in lagna"),
    ("shat_trimsa_sama_dasa", 4, "Lagna in Sun's hora by day or in Moon's hora by night"),
];

/// compound code -> (rung, name)
fn relation(code: i64) -> (i64, &'static str) {
    match code {
        1 => (2, "great friend's sign"),
        2 => (1, "friend's sign"),
        3 => (0, "neutral sign"),
        4 => (0, "enemy's sign"),
        5 => (0, "great enemy's sign"),
        _ => unreachable!("a compound relationship off the diagonal is 1 .. 5"),
    }
}

fn lord(jc: &JChart, house: i64) -> usize {
    S::SIGN_LORDS[(jc.signs[0][0] + house - 1).rem_euclid(12) as usize]
}

/// 0-based house of point `p` counted from point `frm` (0 the lagna) by degree: equal 30 degree houses with `frm` at the
/// midpoint of the 1st.
fn house(jc: &JChart, frm: usize, p: usize) -> i64 {
    (py::floordiv(py::rem(jc.lons[p] - jc.lons[frm], 360.0) + 15.0, 30.0) as i64).rem_euclid(12)
}

fn conditions(dc: &DasaChart) -> [bool; 9] {
    let jc = &dc.jc;
    let lagna = jc.signs[0][0];
    let sun_hora = N::varga_d2(jc.lons[0], false) == 4; // Parasara's hora whatever the chart's scheme: only it has the Sun's and Moon's halves
    let l = lord(jc, 1);
    let from_lord = house(jc, l, 8);
    let is_day = dc.day["is_day"].as_bool().unwrap_or(false);
    let elongation = py::rem(jc.lons[2] - jc.lons[1], 360.0);
    [
        sun_hora == (elongation < 180.0),
        jc.signs[1][0] == 1 || jc.signs[1][0] == 6,
        house(jc, 0, 8) != 0 && (from_lord % 3 == 0 || from_lord % 4 == 0),
        jc.signs[11][0] == 3,
        jc.signs[1][0] == lagna,
        house(jc, 0, lord(jc, 10)) == 9,
        house(jc, 0, l) == 6 || house(jc, 0, lord(jc, 7)) == 0,
        house(jc, 0, 1) == 0,
        sun_hora == is_day,
    ]
}

/// The text's order of strength: (rung 5 .. 1, or 0 when weak, name).
fn dignity(p: usize, sign: i64, compound: &[Vec<i64>]) -> (i64, &'static str) {
    if S::exaltation(p) == sign {
        return (5, "exalted");
    }
    if S::debilitation(p) == sign {
        return (0, "debilitated");
    }
    if S::moolatrikona(p) == sign {
        return (4, "moolatrikona");
    }
    if OWN_SIGNS[p].0 == sign || OWN_SIGNS[p].1 == sign {
        return (3, "own sign");
    }
    relation(compound[p - 1][S::SIGN_LORDS[sign as usize] - 1])
}

/// Python's "%.0f": the nearest whole number, a tie to the even one.
fn whole(x: f64) -> String {
    format!("{x:.0}")
}

fn strength(p: usize, jc: &JChart, retrograde: &[bool], by_motion: bool, shadbala: &[f64], classical: bool) -> (f64, &'static str, Vec<String>) {
    let sg = &jc.signs[0];
    let (rung, dig) = dignity(p, sg[p], &compound_relationships(&sg[1..10]));
    let others: Vec<usize> = (1..10).filter(|&q| q != p && sg[q] == sg[p]).collect();
    // {9th lord, 10th lord} and {6th lord, 8th lord}: a dict keeps the later value of a repeated key
    let good = |q: usize| if q == lord(jc, 10) { Some("10th lord") } else if q == lord(jc, 9) { Some("9th lord") } else { None };
    let bad = |q: usize| if q == lord(jc, 8) { Some("8th lord") } else if q == lord(jc, 6) { Some("6th lord") } else { None };
    let mut weak: Vec<String> = Vec::new();
    let r = py::rem(jc.lons[p], 30.0);
    if r.min(30.0 - r) < SIGN_EDGE_DEGREES {
        weak.push("at the edge of its sign".into());
    }
    if N::is_combust(p, &jc.lons, retrograde, by_motion, classical) {
        weak.push("combust".into());
    }
    if p < 8 && p < shadbala.len() && shadbala[p] < 100.0 {
        weak.push(format!("Shadbala {}% of the minimum", whole(shadbala[p])));
    }
    if p < 8 {
        for &q in &others {
            if let (Some(b), None) = (bad(q), good(q)) {
                weak.push(format!("with {} ({b})", POINTS[q]));
            } else if NATURAL_RELATIONS_9[p - 1][q - 1] == ENEMY && good(q).is_none() {
                weak.push(format!("with its enemy {}", POINTS[q]));
            }
        }
    }
    let with_lords: Vec<String> = others.iter().filter_map(|&q| good(q).map(|g| format!("with {} ({g})", POINTS[q]))).collect();
    let node_joined = p >= 8 && !others.is_empty();
    let score = if weak.is_empty() { rung as f64 + 0.5 * (f64::from(u8::from(!with_lords.is_empty())) + f64::from(u8::from(node_joined))) } else { 0.0 };
    let mut notes = weak;
    notes.extend(with_lords);
    if node_joined {
        notes.push(format!("with {}", others.iter().map(|&q| POINTS[q]).collect::<Vec<_>>().join(", ")));
    }
    (score, dig, notes)
}

/// The method's steps on one chart (conditional_dasas.best_dasa). `best` lists the winning dasas, more than one when
/// their controlling planets tie (the text has no further rule), or Vimsottari when no applicable dasa has a strong
/// planet; `rows` shows all nine. `retrograde` by point and `by_motion` for combustion; `shadbala` the percent of the
/// required rupas by point (index 0 unused; empty: Shadbala is not weighed).
pub fn best_dasa(dc: &DasaChart, retrograde: &[bool], by_motion: bool, shadbala: &[f64], classical: bool) -> Value {
    let met = conditions(dc);
    let rows: Vec<(&str, bool, f64, Value)> = DASAS
        .iter()
        .zip(met)
        .map(|(&(key, p, text), m)| {
            let (score, dig, notes) = strength(p, &dc.jc, retrograde, by_motion, shadbala, classical);
            (key, m, score, json!({"key": key, "planet": POINTS[p], "condition": text, "met": m, "score": score, "dignity": dig, "notes": notes}))
        })
        .collect();
    let top = rows.iter().filter(|r| r.1).map(|r| r.2).fold(None, |a: Option<f64>, s| Some(a.map_or(s, |a| a.max(s)))).unwrap_or(0.0);
    let best: Vec<&str> = if top > 0.0 { rows.iter().filter(|r| r.1 && r.2 == top).map(|r| r.0).collect() } else { vec![VIMSOTTARI] };
    json!({"best": best, "rows": rows.into_iter().map(|r| r.3).collect::<Vec<_>>()})
}
