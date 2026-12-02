//! Kalachakra dasa (BPHS 46.52-95; core_logic/dasa_systems/kalachakra.py): years by sign, the 216-entry sign table
//! (savya 0 .. 107, apasavya 108 .. 215, rows of 9 per pada) and the pada -> row table; and the Sudarsana Chakra rule.

use super::{periods, Clock, DasaChart, Period, Rule};
use crate::error::Result;
use crate::py;
use crate::strength as S;

pub const KALACHAKRA_YEARS: [f64; 12] = [7.0, 16.0, 9.0, 21.0, 5.0, 9.0, 16.0, 7.0, 10.0, 4.0, 4.0, 10.0];
const KC_A: [i64; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const KC_B: [i64; 12] = [7, 6, 5, 3, 4, 2, 1, 0, 11, 10, 9, 8];
const KC_C: [i64; 12] = [8, 9, 10, 11, 0, 1, 2, 4, 3, 5, 6, 7];
const KC_D: [i64; 12] = [11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
const PADA: f64 = 360.0 / 108.0;

/// (_KC_A + _KC_B) * 4 + _KC_A + _KC_C + _KC_D + _KC_C + _KC_D + _KC_C + _KC_D + _KC_D + _KC_C + _KC_D
pub fn kalachakra_sign(e: usize) -> i64 {
    let rows: [&[i64; 12]; 18] = [&KC_A, &KC_B, &KC_A, &KC_B, &KC_A, &KC_B, &KC_A, &KC_B, &KC_A, &KC_C, &KC_D, &KC_C, &KC_D, &KC_C, &KC_D, &KC_D, &KC_C, &KC_D];
    rows[e / 12][e % 12]
}

fn years_of(e: i64) -> f64 {
    KALACHAKRA_YEARS[kalachakra_sign(e as usize) as usize]
}

/// The nakshatra pada (0 .. 107) a table entry is labelled with.
pub fn kalachakra_pada(index: i64) -> i64 {
    if index < 108 {
        index
    } else if index < 180 {
        179 - index
    } else {
        287 - index
    }
}

/// Entry e kept in the savya (0 .. 107) or apasavya (108 .. 215) half of entry `half`.
fn kc_wrap(e: i64, half: i64) -> i64 {
    e.rem_euclid(108) + if half >= 108 { 108 } else { 0 }
}

/// The pada table's row of pada e: off, Rohini's 4th pada and the next swap rows.
fn kc_table_row(e: i64, rohini_4_leo: bool) -> i64 {
    let mut k = e.rem_euclid(24);
    if !rohini_4_leo && (k == 15 || k == 16) {
        k = 31 - k;
    }
    k
}

/// The 9 entries below table entry r (KalachakraDasaCalculation `method`).
pub fn kalachakra_row(r: i64, method: i64, rohini_4_leo: bool) -> Vec<i64> {
    if method == 0 || method == 1 {
        return (0..9).map(|j| (r.rem_euclid(9) + j).rem_euclid(9) + r.div_euclid(9) * 9).collect();
    }
    if method == 2 || method == 3 {
        return (0..9).map(|j| kc_wrap(r + j, r)).collect();
    }
    if r < 108 {
        return (0..9).map(|j| kc_table_row(r, rohini_4_leo) * 9 + j).collect();
    }
    let e = if r < 180 { 179 - r } else { 287 - r };
    (0..9).map(|j| kc_table_row(e, rohini_4_leo) * 9 + 8 - j).collect()
}

fn entry(r: i64) -> Period {
    let zero = crate::pydt::DateTime { year: 1, month: 1, day: 1, hour: 0, minute: 0, second: 0, microsecond: 0 };
    let mut p = Period::new(r, zero, zero, 0.0, 0.0);
    p.sign = Some(kalachakra_sign(r as usize));
    p
}

/// The sub-periods of entry p.lord: kalachakra_row, in proportion to their years.
pub fn kalachakra_rule(p: &Period, method: i64, rohini_4_leo: bool) -> Vec<(Period, f64)> {
    let row = kalachakra_row(p.lord, method, rohini_4_leo);
    let tot = py::sum(row.iter().map(|&r| years_of(r)));
    row.iter().map(|&r| (entry(r), years_of(r) / tot)).collect()
}

/// sudarsana_rule: the 12 signs, 1/12 each, each column forward from the sign of its sign's lord (or its own sign).
pub fn sudarsana_rule(signs: [i64; 10], ad_from_lord: bool) -> Rule {
    Box::new(move |p: &Period| {
        let start = |s: i64| if ad_from_lord { signs[S::SIGN_LORDS[s as usize]] } else { s };
        (0..12)
            .map(|j| {
                let mut e = entry(0);
                e.sign = None;
                e.lord = (start(p.lord) + j).rem_euclid(12);
                e.moon = Some((start(p.moon.unwrap_or(0)) + j).rem_euclid(12));
                e.sun = Some((start(p.sun.unwrap_or(0)) + j).rem_euclid(12));
                (e, 1.0 / 12.0)
            })
            .collect()
    })
}

pub fn kalachakra_dasa(dc: &DasaChart, clock: &Clock, method: i64, rohini_4_leo: bool) -> Result<Vec<Period>> {
    let moon = dc.moon();
    let p = ((moon / PADA) as i64).rem_euclid(108);
    let elapsed = py::rem(moon, PADA) / PADA;
    let (idx, bal): (Vec<i64>, f64) = if method == 5 {
        ((0..9).map(|i| (p + i).rem_euclid(108)).collect(), 1.0 - elapsed)
    } else {
        let e0 = kc_table_row(p, rohini_4_leo) * 9;
        let step = |k: i64| if method == 6 { e0.div_euclid(9) * 9 + (e0 + k).rem_euclid(9) } else { kc_wrap(e0 + k, e0) };
        let (mut k, mut bal) = (0, 1.0 - elapsed);
        if method == 0 || method == 2 || method == 6 {
            let mut rem = elapsed * py::sum((0..9).map(|j| years_of(e0.div_euclid(9) * 9 + j)));
            while k < 8 && rem >= years_of(step(k)) {
                rem -= years_of(step(k));
                k += 1;
            }
            bal = (years_of(step(k)) - rem) / years_of(step(k));
        }
        ((0..9).map(|i| step(k + i)).collect(), bal)
    };
    let ys: Vec<f64> = idx.iter().map(|&e| years_of(e)).collect();
    let mut out = periods(clock, &idx, &ys, -(1.0 - bal) * ys[0], None, None)?;
    for md in &mut out {
        md.sign = Some(kalachakra_sign(md.lord as usize));
        let mut a = md.t;
        let mut ads = Vec::new();
        for (ad, w) in kalachakra_rule(md, method, rohini_4_leo) {
            let ay = md.years * w;
            ads.push(Period { start: clock.date(a)?, end: clock.date(a + ay)?, years: ay, t: a, ..ad });
            a += ay;
        }
        md.antardasas = Some(ads);
    }
    Ok(out)
}
