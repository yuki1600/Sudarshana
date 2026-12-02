//! Tajaka (core_logic/tajika.py): the hadda terms and the Harsha, Pancha-vargeeya and Dwadasa-vargeeya balas of Sun ..
//! Saturn (VAR ch. III arts. 31-40).

use serde_json::{json, Value};

use crate::py::norm360;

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
