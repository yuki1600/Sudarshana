//! POST /api/laghu_parasari: the "Laghu Parasari" tab (server/miscellany.py `laghu_parasari`, core_logic/longitude_sums.py):
//! sums of the longitudes of 1 .. 5 bodies (and optionally a lagna) within a division, and the ages at which that sum
//! repeats, as dates of the true sidereal solar year. A research aid with no classical source (docs/SOURCES.md section 14:
//! a convention).

use serde_json::{json, Value};

use super::modes::found_or_overflow;
use super::{body, ctx, Request};
use crate::coerce;
use crate::dasa::Clock;
use crate::error::{Error, Result};
use crate::py;
use crate::vargas::{DIVISIONS, MULTIPLIER};

/// the 9 grahas and 11 upagrahas, by point index
const BODIES: [usize; 20] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32];
/// point names of the row labels (data/point_names.csv "english", indices 0 .. 32)
const NAMES: [&str; 33] = ["Asc", "Sun", "Moon", "Mars", "Merc", "Jup", "Ven", "Sat", "Rah", "Ket", "Ura", "Nep", "Plu", "BL", "HL", "GL", "VGL", "PPL",
                           "SL", "IL", "BB", "Ku", "Dhu", "Vya", "PaV", "ICh", "UpK", "Kal", "Mri", "APr", "YGh", "Mnd", "Glk"];
/// the lagna added, by its point index
const ADDED_LAGNAS: [(&str, usize); 8] = [("Lagna", 0), ("Bhava Lagna", 13), ("Hora Lagna", 14), ("Ghati Lagna", 15), ("Vighati Lagna", 16),
                                          ("Pranapada Lagna", 17), ("Sree Lagna", 18), ("Indu Lagna", 19)];
/// point numbers of longitude_sums, by the names of the Key Info list
const POINTS: [(&str, usize); 28] = [("Lagna", 0), ("Sun", 1), ("Moon", 2), ("Mars", 3), ("Mercury", 4), ("Jupiter", 5), ("Venus", 6), ("Saturn", 7),
                                     ("Rahu", 8), ("Ketu", 9), ("Bhava Lagna", 13), ("Hora Lagna", 14), ("Ghati Lagna", 15), ("Vighati Lagna", 16),
                                     ("Pranapada Lagna", 17), ("Sree Lagna", 18), ("Indu Lagna", 19), ("Dhooma", 22), ("Vyatipata", 23),
                                     ("Parivesha", 24), ("Indra Chapa", 25), ("Upaketu", 26), ("Kaala", 27), ("Mrityu", 28), ("Artha Prahara", 29),
                                     ("Yama Ghantaka", 30), ("Maandi", 31), ("Gulika", 32)];

/// (value, span) of a longitude in the division with varga index `varga`: counting signs in a division other than D-1,
/// the parts of the sign gone (0 .. n, span n); otherwise the position inside the current part scaled to 0 .. 30.
fn part_in_division(lon: f64, varga: usize, count_signs: bool) -> (f64, f64) {
    let w = 30.0 / MULTIPLIER[varga] as f64;
    if count_signs && varga != 0 {
        let s = (lon * 0.03333333333333333) as i64;
        return ((lon - s as f64 * 30.0) / w, MULTIPLIER[varga] as f64);
    }
    let k = (lon / w) as i64;
    ((lon - k as f64 * w) * 30.0 / w, 30.0)
}

/// itertools.combinations of `pool`, `k` at a time, in its order.
fn combinations(pool: &[usize], k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut idx: Vec<usize> = (0..k).collect();
    if k > pool.len() {
        return out;
    }
    loop {
        out.push(idx.iter().map(|&i| pool[i]).collect());
        let Some(i) = (0..k).rev().find(|&i| idx[i] != i + pool.len() - k) else { return out };
        idx[i] += 1;
        for j in i + 1..k {
            idx[j] = idx[j - 1] + 1;
        }
    }
}

/// POST /api/laghu_parasari (LaghuReq).
pub fn laghu_parasari(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let mode = match b.get("mode") {
        None => 1,
        Some(v) => coerce::int(v).filter(|m| (0..=5).contains(m)).ok_or_else(|| Error::Invalid("mode: 0 to 5".into()))?,
    } as usize;
    let added = match b.get("added") {
        None => Some(0),
        Some(Value::Null) => None,
        Some(v) => Some(v.as_str().and_then(|a| ADDED_LAGNAS.iter().find(|x| x.0 == a)).map(|x| x.1).ok_or_else(|| Error::Invalid("added: a lagna".into()))?),
    };
    let span_days = match b.get("span_days") {
        None | Some(Value::Null) => None,
        Some(v) => Some(coerce::float(v).filter(|s| *s > 0.0).ok_or_else(|| Error::Invalid("span_days: over 0".into()))?),
    };
    let division = match b.get("division") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("division: one of the divisions".into()))?,
    };
    let flag = |k: &str, d: bool| -> Result<bool> {
        match b.get(k) {
            None => Ok(d),
            Some(v) => coerce::boolean(v).ok_or_else(|| Error::Invalid(format!("{k}: a boolean"))),
        }
    };
    let (count_signs, one_cycle) = (flag("count_signs", true)?, flag("one_cycle", false)?);
    let c = super::found(ctx::from_body(&b))?;
    found_or_overflow((|| {
        let mut lons = [0.0f64; 33];
        for (name, lon) in c.points() {
            if let Some((_, i)) = POINTS.iter().find(|(n, _)| *n == name) {
                lons[*i] = lon;
            }
        }
        // years since birth -> a date: the true sidereal solar year; a derived chart's 120 years fitted into its span (a convention)
        let clock = Clock::of(&c.birth, &c.cfg, 3, 0.0)?;
        let to_date = |years: f64| -> Result<String> {
            let y = match span_days {
                Some(s) => years * (s / (120.0 * 365.24219)),
                None => years,
            };
            let d = clock.date(y)?;
            Ok(format!("{:04}-{:02}-{:02}", d.year, d.month, d.day))
        };
        let varga = DIVISIONS.iter().position(|&d| d == division).expect("a division");
        let (pool, k): (&[usize], usize) = match mode {
            0 => (&BODIES, 1),
            1 => (&BODIES[..9], 2),
            2 => (&BODIES, 2),
            m => (&BODIES[..9], m),
        };
        let span = part_in_division(0.0, varga, count_signs).1;
        let ncol = (120.0 / span + 0.5) as usize;
        let keep = if one_cycle && span_days.is_some() { 1 } else { ncol };
        let mut rows = Vec::new();
        for combo in combinations(pool, k) {
            let mut v = py::sum(combo.iter().map(|&p| part_in_division(lons[p], varga, count_signs).0));
            if let Some(a) = added {
                v += part_in_division(lons[a], varga, count_signs).0;
            }
            while v >= span {
                v -= span;
            }
            while v < 0.0 {
                v += span;
            }
            let mut cells = Vec::new();
            for i in 0..ncol {
                let age = v + i as f64 * span;
                let date = to_date(age)?;
                if i < keep {
                    cells.push(json!([date, py::round(age, 2)]));
                }
            }
            let label: Vec<&str> = added.into_iter().chain(combo.iter().copied()).map(|p| NAMES[p]).collect();
            rows.push(json!({"label": label.join("-"), "cells": cells}));
        }
        Ok(Value::Array(rows))
    })())
}
