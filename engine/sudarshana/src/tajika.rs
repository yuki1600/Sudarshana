//! Tajaka (core_logic/tajika.py): the hadda terms and the Harsha, Pancha-vargeeya and Dwadasa-vargeeya balas of Sun ..
//! Saturn (VAR ch. III arts. 31-40).

use serde_json::{json, Value};

use crate::py::norm360;

/// Each Tajaka level's span in years: the year, a month (1/12), 2.5 days (1/144), 5 hours, 25 minutes, 2 minutes
/// (tajika.TAJAKA_LEVEL_YEARS).
pub const TAJAKA_LEVEL_YEARS: [f64; 6] = [1.0, 0.08333333333333333, 0.006944444444444444, 0.0005787037037037037, 4.8225308641975306e-05,
                                          4.018775720164609e-06];

/// Muntha (TN; Settings > Tajaka > Muntha) from the lagna: its longitude and its sign in each of the chart's varga
/// tables, for a Tajaka period of `counts` (tajaka_period's: whole years, then each finer level's count) beginning
/// `start_years` after birth. `signs[v][p]` is the natal chart's table: the lagna's signs, and the lords' for method 2.
///   0  the lagna progressed by `start_years` x 30 deg; every table gets the rasi sign
///   1  the lagna moved one sign per count of every level (the default)
///   2  per level: from the sign reached, its lord's sign in that table, plus that level's count
/// Method 2 without counts is a ValueError (the Python's IndexError on `counts[0]`).
pub fn muntha_position(ref_lon: f64, signs: &[[i64; 10]], counts: &[i64], start_years: f64, method: i64) -> crate::error::Result<(f64, Vec<i64>)> {
    let ref_signs: Vec<i64> = signs.iter().map(|v| v[0]).collect();
    match method {
        0 => {
            let lon = start_years * 30.0 + ref_lon;
            Ok((crate::py::rem(lon, 360.0), vec![((lon * 0.03333333333333333) as i64).rem_euclid(12); ref_signs.len()]))
        }
        1 => {
            let total: i64 = counts.iter().sum();
            Ok((crate::py::rem(total as f64 * 30.0 + ref_lon, 360.0), ref_signs.iter().map(|s| (s + total).rem_euclid(12)).collect()))
        }
        _ => {
            let Some(&first) = counts.first() else { return Err(crate::error::Error::Value("list index out of range".into())) };
            let out: Vec<i64> = signs
                .iter()
                .map(|v| {
                    let mut s = (v[0] + first).rem_euclid(12);
                    for c in counts.iter().skip(1) {
                        s = (v[HOUSE_LORDS[s as usize]] + c).rem_euclid(12);
                    }
                    s
                })
                .collect();
            let lon = match (out.first(), ref_signs.first()) {
                (Some(o), Some(r)) => crate::py::rem((o - r) as f64 * 30.0 + ref_lon, 360.0),
                _ => crate::py::rem(ref_lon, 360.0),
            };
            Ok((lon, out))
        }
    }
}

/// A Tajaka period's start in years after birth, from its counts (as tajaka_period adds them up).
pub fn tajaka_start(counts: &[i64]) -> f64 {
    let mut start = counts.first().copied().unwrap_or(0) as f64;
    for (lvl, k) in counts.iter().enumerate().skip(1) {
        start += *k as f64 * TAJAKA_LEVEL_YEARS[lvl.min(5)];
    }
    start
}

/// Friendship of Sun .. Saturn (2 own, 1 friend, 0 enemy), Tajaka's.
pub const TAJAKA_FRIENDS: [[usize; 7]; 7] = [
    [2, 1, 1, 0, 1, 0, 0], [1, 2, 1, 0, 1, 0, 0], [1, 1, 2, 0, 1, 0, 0], [0, 0, 0, 2, 0, 1, 1],
    [1, 1, 1, 0, 2, 0, 0], [0, 0, 0, 1, 0, 2, 1], [0, 0, 0, 1, 0, 1, 2],
];
/// Hadda (Tajaka terms, VAR ch. III arts. 36-37): ends of the first four terms and the five lords per sign.
pub const HADDA_ENDS: [[f64; 4]; 12] = [
    [6.0, 12.0, 20.0, 25.0], [8.0, 14.0, 22.0, 27.0], [6.0, 12.0, 17.0, 24.0], [7.0, 13.0, 19.0, 26.0], [6.0, 11.0, 18.0, 24.0],
    [7.0, 17.0, 21.0, 28.0], [6.0, 14.0, 21.0, 28.0], [7.0, 11.0, 19.0, 24.0], [12.0, 17.0, 21.0, 26.0], [7.0, 14.0, 22.0, 26.0],
    [7.0, 13.0, 20.0, 25.0], [12.0, 16.0, 19.0, 28.0],
];
pub const HADDA_LORDS: [[usize; 5]; 12] = [
    [5, 6, 4, 3, 7], [6, 4, 5, 7, 3], [4, 6, 5, 3, 7], [3, 6, 4, 5, 7], [5, 6, 7, 4, 3], [4, 6, 5, 3, 7],
    [7, 4, 5, 6, 3], [3, 6, 4, 5, 7], [5, 6, 4, 3, 7], [4, 5, 6, 7, 3], [4, 6, 5, 3, 7], [6, 5, 4, 3, 7],
];
pub const HARSHA_CLASS: [&str; 5] = ["Nil", "Little", "Average", "Full", "Excess"];
pub const PANCHA_CLASS: [&str; 5] = ["Weak", "Ordinary", "Powerful", "Very Strong", "Extraordinary"];
const HOUSE_LORDS: [usize; 12] = [3, 6, 4, 2, 1, 4, 6, 3, 5, 7, 7, 5];
const EXALT: [i64; 7] = [0, 1, 9, 5, 3, 11, 6];
const DEBIL: [i64; 7] = [6, 7, 3, 11, 9, 5, 0];
/// 9th, 3rd, 6th, 1st, 11th, 5th, 12th from the lagna
const HARSHA_HOUSE: [i64; 7] = [8, 2, 5, 0, 10, 4, 11];
const SEVEN: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];

/// The lord (1 Sun .. 7 Saturn) of the Tajaka term a longitude falls in.
pub fn hadda_lord(lon: f64) -> usize {
    let sign = crate::py::floordiv(norm360(lon), 30.0) as usize;
    let deg = norm360(lon) - sign as f64 * 30.0;
    let k = HADDA_ENDS[sign].iter().filter(|&&end| deg >= end).count();
    HADDA_LORDS[sign][k]
}

/// Harsha, Pancha-vargeeya and Dwadasa-vargeeya balas of Sun .. Saturn. `varga_signs[v][p]`: signs of points 0 Lagna ..
/// 9 Ketu in the chart tables' varga order (D1, D9, D2, D3 ...); `lons` rasi longitudes of points 0 .. 9; `uchcha` the
/// uchcha bala (virupas) of Sun .. Saturn; `is_day`: born between sunrise and sunset.
pub fn tajaka_balas(varga_signs: &[[i64; 10]], lons: &[f64; 10], uchcha: &[f64; 7], is_day: bool) -> Vec<(&'static str, Value)> {
    let d1 = varga_signs[0];
    (0..7)
        .map(|i| {
            let p = i + 1;
            let (sign, house) = (d1[p], (d1[p] - d1[0]).rem_euclid(12));
            let mut h = 5 * i64::from(house == HARSHA_HOUSE[i]);
            h += 5 * i64::from(HOUSE_LORDS[sign as usize] == p || sign == EXALT[i]);
            let male = matches!(p, 1 | 3 | 5);
            h += 5 * i64::from(((house / 3) % 2 == 1) == male);
            h += 5 * i64::from(is_day == male);
            let rel = |lord: usize| TAJAKA_FRIENDS[i][lord - 1];
            let pv = (uchcha[i] / 3.0 + [7.5, 15.0, 30.0][rel(HOUSE_LORDS[sign as usize])]
                + [3.75, 7.5, 15.0][rel(hadda_lord(lons[p]))]
                + [2.5, 5.0, 10.0][rel(HOUSE_LORDS[varga_signs[3][p] as usize])]
                + [1.25, 2.5, 5.0][rel(HOUSE_LORDS[varga_signs[1][p] as usize])])
                * 0.25;
            let mut dw = 0;
            for row in &varga_signs[..12] {
                let s = row[p];
                dw += if s == EXALT[i] {
                    1
                } else if s == DEBIL[i] {
                    0
                } else {
                    i64::from(rel(HOUSE_LORDS[s as usize]) != 0)
                };
            }
            let class = [5.0, 10.0, 15.0, 20.0].iter().filter(|&&t| pv >= t).count();
            (SEVEN[i], json!({"harsha": h, "harsha_class": HARSHA_CLASS[(h / 5) as usize], "pancha_vargeeya": pv,
                              "pancha_class": PANCHA_CLASS[class], "dwadasa_vargeeya": dw}))
        })
        .collect()
}
