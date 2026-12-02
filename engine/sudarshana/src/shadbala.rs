//! Shadbala and Bhava Bala (BPHS 27), Ishta and Kashta (BPHS 28.2-6), Vimsopaka (BPHS 7.17-27) and Vaiseshikamsa
//! (BPHS 6.42-53): a port of core_logic/shadbala/engine.py, the part the app calls (docs/SOURCES.md section 10). The mean
//! planets of cheshta bala are B. V. Raman's (Graha and Bhava Balas, epoch 1 Jan 1900, 76 deg E).

use std::cell::Cell;

use serde_json::{json, Map, Value};

use crate::natal::{graha_dignity, is_combust};
use crate::py::{self, index, norm360, rem};
use crate::strength as SS;

const SEVEN: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
const SIGN_LORD_INDEX: [usize; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];
const DEBILITATION_POINT: [f64; 7] = [190.0, 213.0, 118.0, 345.0, 275.0, 177.0, 20.0];
const MT_RANGE: [(f64, f64); 7] = [(120.0, 140.0), (34.0, 50.0), (0.0, 12.0), (166.0, 170.0), (240.0, 250.0), (180.0, 195.0), (300.0, 320.0)];
const NATURAL: [[i64; 7]; 7] = [[3, 1, 1, 0, 1, -1, -1], [1, 3, 0, 1, 0, 0, 0], [1, 1, 3, -1, 1, 0, 0], [1, -1, 0, 3, 0, 1, 0],
                                [1, 1, 1, -1, 3, -1, 0], [-1, -1, 0, 1, 0, 3, 1], [-1, -1, -1, 1, 0, 1, 3]];
const NAISARGIKA: [f64; 7] = [60.0, 51.43, 17.14, 25.70, 34.28, 42.85, 8.57];
/// The required rupas (B. V. Raman, Graha and Bhava Balas section 122).
pub const REQUIRED_RUPAS: [f64; 7] = [5.0, 6.0, 5.0, 7.0, 6.5, 5.5, 5.0];
const DIG_OFFSET: [f64; 7] = [90.0, 270.0, 90.0, 180.0, 180.0, 270.0, 0.0];
const KRANTI_CUM: [f64; 6] = [0.0, 362.0, 703.0, 1002.0, 1238.0, 1388.0];
const KRANTI_DIFF: [f64; 6] = [362.0, 341.0, 299.0, 236.0, 150.0, 52.0];
const AYANA_SIGN: [f64; 7] = [1.0, -1.0, 1.0, 1.0, 1.0, 1.0, -1.0];
const CHESHTA: [[(f64, f64, f64, f64); 2]; 5] = [
    [(257.4568, 0.98560265, 0.0, 0.0), (270.22, 0.524019, 0.0, 0.0)],
    [(164.0, 4.092318, 6.67, -0.00133), (257.4568, 0.98560265, 0.0, 0.0)],
    [(257.4568, 0.98560265, 0.0, 0.0), (220.04, 0.083096, -3.33, -0.0067)],
    [(328.51, 1.602146, -5.0, -0.001), (257.4568, 0.98560265, 0.0, 0.0)],
    [(257.4568, 0.98560265, 0.0, 0.0), (236.74, 0.033439, 5.0, 0.001)],
];

thread_local! {
    /// Saptavargaja's rasi moolatrikona by BPHS's degrees (set per request, as the Python's process-wide `_MT_BPHS`).
    static MT_BPHS: Cell<bool> = const { Cell::new(false) };
}

pub fn set_moolatrikona_bphs(bphs: bool) {
    MT_BPHS.with(|m| m.set(bphs));
}

fn saptavargaja(code: i64) -> f64 {
    match code {
        -2 => 1.875,
        -1 => 3.75,
        0 => 7.5,
        1 => 15.0,
        2 => 22.5,
        _ => 30.0,
    }
}

fn special_aspects(j: usize) -> &'static [f64] {
    match j {
        2 => &[90.0, 210.0],
        4 => &[120.0, 240.0],
        6 => &[60.0, 270.0],
        _ => &[],
    }
}

fn fold180(x: f64) -> f64 {
    let x = norm360(x);
    if x > 180.0 { 360.0 - x } else { x }
}

/// The aspect (BPHS 26.6-12) of a planet (1 Sun .. 7 Saturn) on a point `d` degrees ahead, 0..100; `full_curves` gives
/// Mars, Jupiter and Saturn their own curves of 26.9-12, else they add 15 / 30 / 45 in 30-degree special ranges.
pub fn aspect_value(d: f64, planet: i64, full_curves: bool) -> f64 {
    let d = norm360(d);
    let mut v = if d >= 300.0 {
        0.0
    } else if d >= 180.0 {
        (300.0 - d) * 0.5
    } else if d >= 150.0 {
        (d - 150.0) * 2.0
    } else if d >= 120.0 {
        150.0 - d
    } else if d >= 90.0 {
        (120.0 - d) * 0.5 + 30.0
    } else if d >= 60.0 {
        d - 60.0 + 15.0
    } else if d >= 30.0 {
        (d - 30.0) * 0.5
    } else {
        0.0
    };
    if full_curves {
        match planet {
            5 => {
                if (90.0..120.0).contains(&d) {
                    v = (d - 90.0) * 0.5 + 45.0;
                } else if (120.0..150.0).contains(&d) {
                    v = 60.0 - (d - 120.0) * 2.0;
                } else if (210.0..240.0).contains(&d) {
                    v = (d - 210.0) * 0.5 + 45.0;
                } else if (240.0..270.0).contains(&d) {
                    v = 60.0 - (d - 240.0) * 1.5;
                }
            }
            3 => {
                if (60.0..90.0).contains(&d) {
                    v = (d - 60.0) * 1.5 + 15.0;
                } else if (90.0..120.0).contains(&d) {
                    v = 60.0 - (d - 90.0);
                } else if (180.0..210.0).contains(&d) {
                    return 100.0;
                } else if (210.0..240.0).contains(&d) {
                    v = 60.0 - (d - 210.0);
                }
            }
            7 => {
                if (30.0..60.0).contains(&d) {
                    v = (d - 30.0) * 2.0;
                } else if (60.0..90.0).contains(&d) {
                    v = 60.0 - (d - 60.0) * 0.5;
                } else if (240.0..270.0).contains(&d) {
                    v = d - 240.0 + 30.0;
                } else if (270.0..300.0).contains(&d) {
                    v = (300.0 - d) * 2.0;
                }
            }
            _ => {}
        }
    } else if [3, 5, 7].contains(&planet) {
        for &lo in special_aspects((planet - 1) as usize) {
            if lo <= d && d < lo + 30.0 {
                v += match planet {
                    3 => 15.0,
                    5 => 30.0,
                    _ => 45.0,
                };
            }
        }
    }
    v.min(60.0) * (5.0 / 3.0)
}

fn leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// (whole years since 1900, days since 1900-01-01 counted from the place with Raman's +76 deg meridian).
fn days_since_1900(year: i64, month: i64, day: i64, hour: f64, longitude_west: f64) -> (i64, f64) {
    let mut days = 0.0;
    let mut y = 1900;
    while y < year {
        days += if leap(y) { 366.0 } else { 365.0 };
        y += 1;
    }
    let months = [31.0, if leap(y) { 29.0 } else { 28.0 }, 31.0, 30.0, 31.0, 30.0, 31.0, 31.0, 30.0, 31.0, 30.0, 31.0];
    let mut before = 0.0;
    for m in months.iter().take((month - 1).max(0) as usize) {
        before += m;
    }
    days += before;
    (year - 1900, (day as f64 - 1.0) + days + ((longitude_west + 76.0) / 15.0 + hour) / 24.0)
}

/// The day timings shadbala reads (ephemeris.day_lords).
pub struct Day {
    pub is_day: bool,
    pub ghatis_since_sunrise: f64,
    pub day_ghatis: f64,
    pub night_ghatis: f64,
    pub day_count: i64,
}

/// What shadbala_and_bhava_bala gives: each graha's parts, the bhavas, and the natures it judged.
pub struct Shadbala {
    pub planets: Vec<(&'static str, Map<String, Value>)>,
    pub bhavas: Vec<Map<String, Value>>,
    pub natures: [i64; 7],
}

impl Shadbala {
    pub fn get(&self, name: &str, key: &str) -> f64 {
        self.planets.iter().find(|(n, _)| *n == name).and_then(|(_, m)| m.get(key)).and_then(Value::as_f64).unwrap_or(0.0)
    }
}

/// Shadbala and Bhava Bala (BPHS 27). `lons` Sun .. Saturn; `varga_signs` their signs in D1, D2, D3, D7, D9, D12, D30 (in that
/// order); the date and the local clock hour feed the mean planets of cheshta bala.
#[allow(clippy::too_many_arguments)]
pub fn shadbala_and_bhava_bala(lons: &[f64; 7], lagna_lon: f64, varga_signs: &[[i64; 7]; 7], day: &Day, year: i64, month: i64, dom: i64,
                               hour_local: f64, longitude_east: f64) -> Shadbala {
    let p_ = lons;
    let d1 = &varga_signs[0];
    let lagna_sign = index(norm360(lagna_lon), 30.0);
    // natures (BPHS 3.11): the Moon by its distance from the Sun, Mercury by its associations
    let moon_benefic = if fold180(p_[1] - p_[0]) >= 90.0 { 1 } else { -1 };
    let mut nature = [-1, moon_benefic, -1, 0, 1, 1, -1];
    let (mut score, mut touched) = (0.0f64, false);
    for j in 0..7 {
        if j == 3 {
            continue;
        }
        let dd = norm360(p_[3] - p_[j]);
        if dd <= 15.0 || dd >= 345.0 {
            touched = true;
            score += nature[j] as f64;
        }
        if (165.0..=195.0).contains(&dd) {
            touched = true;
            score += nature[j] as f64;
        }
        for &a in special_aspects(j) {
            if a - 15.0 <= dd && dd <= a + 15.0 {
                touched = true;
                score += nature[j] as f64 * 0.75;
            }
        }
    }
    nature[3] = if score >= 0.0 && (score != 0.0 || !touched) { 1 } else { -1 };
    // compound relationships from the rasi signs (BPHS 3.55-58)
    let mut comp = NATURAL;
    for a in 0..7 {
        for b in a + 1..7 {
            let mut x = (d1[a] - d1[b]).rem_euclid(12);
            x = x.min(12 - x);
            let t = if 0 < x && x < 4 { 1 } else { -1 };
            comp[a][b] += t;
            comp[b][a] += t;
        }
    }
    let paksha = fold180(p_[1] - p_[0]) / 3.0; // BPHS 27.10-11 (the Moon's doubled below)
    let natonnata = fold180(lagna_lon - p_[0] + 90.0) / 3.0; // BPHS 27.8-9
    let (years, days) = days_since_1900(year, month, dom, hour_local, -longitude_east);
    let dc = day.day_count;
    let nz = |x: i64| if x == 0 { 7 } else { x };
    let abda = (nz((dc.div_euclid(360) * 3 + 1).rem_euclid(7)) + 2).rem_euclid(7);
    let masa = (nz((dc.div_euclid(30) * 2 + 1).rem_euclid(7)) + 2).rem_euclid(7); // year and month lords: SS 1.51-52, BPHS 27.13
    let vara = (nz(dc.rem_euclid(7)) + 2).rem_euclid(7);
    let hours = (day.ghatis_since_sunrise * 24.0 / 60.0) as i64;
    let hora = [6, 4, 2, 0, 5, 3, 1][(([3, 6, 2, 5, 1, 4, 0][vara as usize] + hours).rem_euclid(7)) as usize]; // BPHS 27.13
    let tri = if day.is_day {
        // tribhaga, BPHS 27.12
        [3, 0, 6][((day.ghatis_since_sunrise / (day.day_ghatis / 3.0)) as i64).rem_euclid(3) as usize]
    } else {
        [1, 5, 2][(((day.ghatis_since_sunrise - day.day_ghatis) / (day.night_ghatis / 3.0)) as i64).rem_euclid(3) as usize]
    };
    let mt_bphs = MT_BPHS.with(|m| m.get());
    let mut planets: Vec<(&'static str, Map<String, Value>)> = Vec::with_capacity(7);
    let mut totals = [0.0f64; 7];
    for (p, name) in SEVEN.iter().enumerate() {
        let lon = p_[p];
        let uchcha = fold180(lon - DEBILITATION_POINT[p]) / 3.0;
        let mut sapta = 0.0;
        for (vi, signs) in varga_signs.iter().enumerate() {
            let mt = if mt_bphs { graha_dignity(name, lon) == "Moolatrikona" } else { MT_RANGE[p].0 <= lon && lon <= MT_RANGE[p].1 };
            if vi == 0 && mt {
                sapta += 45.0;
            } else {
                sapta += saptavargaja(comp[p][SIGN_LORD_INDEX[signs[p] as usize]]);
            }
        }
        let pref = if p == 1 || p == 5 { 1 } else { 0 };
        // oja-yugma BPHS 27.4-5, kendra 27.5, drekkana 27.6
        let oja = 15.0 * f64::from(u8::from(d1[p].rem_euclid(2) == pref)) + 15.0 * f64::from(u8::from(varga_signs[4][p].rem_euclid(2) == pref));
        let kendra = [60.0, 30.0, 15.0][((d1[p] - lagna_sign).rem_euclid(12) % 3) as usize];
        let drekkana = if varga_signs[2][p] == (d1[p] + [0, 8, 0, 4, 0, 8, 4][p]).rem_euclid(12) { 15.0 } else { 0.0 };
        let sthana = uchcha + sapta + oja + kendra + drekkana; // BPHS 27.1-6
        let dig = fold180(lon - (DIG_OFFSET[p] + lagna_lon)) / 3.0;
        let nat = match p {
            0 | 4 | 5 => natonnata,
            3 => 60.0,
            _ => 60.0 - natonnata,
        };
        let mut pak = if nature[p] >= 1 { paksha } else { 60.0 - paksha };
        if p == 1 {
            pak *= 2.0;
        }
        let tribhaga = if p == 4 || p as i64 == tri { 60.0 } else { 0.0 };
        let x = norm360(lon + 23.0);
        let mut bhuja = if x <= 180.0 { x } else { 360.0 - x };
        if bhuja > 90.0 {
            bhuja = 180.0 - bhuja;
        }
        let k = (bhuja / 15.0) as usize;
        let mut dec = if k < 6 { ((bhuja - k as f64 * 15.0) * KRANTI_DIFF[k] / 15.0 + KRANTI_CUM[k]) / 60.0 } else { 24.0 };
        if x >= 180.0 {
            dec = -dec;
        }
        dec *= AYANA_SIGN[p];
        if p == 3 && dec < 0.0 {
            dec = -dec;
        }
        let ayana = (dec + 24.0) * 1.25 * if p == 0 { 2.0 } else { 1.0 }; // BPHS 27.15-17 (the Sun's doubled)
        let parts: [(&str, f64); 9] = [
            ("natonnata", nat), ("paksha", pak), ("tribhaga", tribhaga), ("abda", if p as i64 == abda { 15.0 } else { 0.0 }),
            ("masa", if p as i64 == masa { 30.0 } else { 0.0 }), ("vara", if p as i64 == vara { 45.0 } else { 0.0 }),
            ("hora", if p as i64 == hora { 60.0 } else { 0.0 }), ("ayana", ayana), ("yuddha", 0.0),
        ];
        let kala = py::sum(parts.iter().map(|(_, v)| *v)); // BPHS 27.8-17; yuddha is left at 0
        let cheshta = match p {
            0 => fold180(lon + 113.0) / 3.0,
            1 => fold180(p_[1] - p_[0]) / 3.0,
            _ => {
                let [(b1, r1, a1, y1), (b2, r2, a2, y2)] = CHESHTA[p - 2];
                let first = norm360(days * r1 + years as f64 * y1 + b1 + a1);
                let second = norm360(years as f64 * y2 + days * r2 + a2 + b2);
                fold180(first - (second + lon) * 0.5) / 3.0
            }
        };
        // drig, BPHS 27.19
        let drig = 0.25 * py::sum((0..7).map(|j| nature[j] as f64 * aspect_value(lon - p_[j], j as i64 + 1, true) * 0.6));
        let total = sthana + dig + kala + if p >= 2 { cheshta } else { 0.0 } + NAISARGIKA[p] + drig;
        totals[p] = total;
        let mut m = Map::new();
        for (k, v) in [("uchcha", uchcha), ("saptavargaja", sapta), ("oja_yugma", oja), ("kendra", kendra), ("drekkana", drekkana), ("sthana", sthana), ("dig", dig)] {
            m.insert(k.into(), json!(v));
        }
        for (k, v) in parts {
            m.insert(k.into(), json!(v));
        }
        for (k, v) in [("kala", kala), ("cheshta", cheshta), ("naisargika", NAISARGIKA[p]), ("drig", drig), ("total", total), ("rupas", total / 60.0),
                       ("percent", total / 60.0 * 100.0 / REQUIRED_RUPAS[p]), ("ishta", (uchcha * cheshta).sqrt()),
                       ("kashta", ((60.0 - uchcha) * (60.0 - cheshta)).sqrt())] {
            m.insert(k.into(), json!(v));
        }
        planets.push((name, m));
    }
    // bhava bala (BPHS 27.26-31: dig and drig; houses are lagna + 30 deg)
    let mut kind = [2, 2, 0, 1, 2, 0, 0, 3, 0, 2, 0, 1];
    if rem(lagna_lon, 30.0) >= 15.0 {
        kind[8] = 2;
        kind[9] = 1;
    }
    let strongest = [6, 9, 3, 0];
    let mut bhavas = Vec::with_capacity(12);
    for i in 0..12i64 {
        let sign = (lagna_sign + i).rem_euclid(12);
        let lord = SIGN_LORD_INDEX[sign as usize];
        let h = (i - strongest[kind[sign as usize]] + 12).rem_euclid(12);
        let bdig = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 50.0, 40.0, 30.0, 20.0, 10.0][h as usize];
        let point = i as f64 * 30.0 + lagna_lon;
        let mut bdrig = 0.0;
        for j in 0..7 {
            let v = aspect_value(point - p_[j], j as i64 + 1, true) * 0.6;
            if nature[j] < 1 {
                bdrig += if j == 3 { v } else { -v * 0.25 };
            } else {
                bdrig += if j == 3 || j == 4 { v } else { v * 0.25 };
            }
        }
        let total = totals[lord] + bdig + bdrig;
        let mut m = Map::new();
        m.insert("lord".into(), json!(SEVEN[lord]));
        m.insert("sign".into(), json!(sign));
        m.insert("lord_bala".into(), json!(totals[lord]));
        m.insert("dig".into(), json!(bdig));
        m.insert("drig".into(), json!(bdrig));
        m.insert("total".into(), json!(total));
        m.insert("rupas".into(), json!(total / 60.0));
        bhavas.push(m);
    }
    Shadbala { planets, bhavas, natures: nature.map(|x| x as i64) }
}

/// The vargas of vimsopaka and vaiseshikamsa, in their order.
pub const VARGA_ORDER: [i64; 20] = [1, 9, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60];
/// The natural relationships of Sun .. Ketu (0 own, 2 friend, 3 neutral, 4 enemy).
pub const NATURAL_RELATIONS_9: [[i64; 9]; 9] = [
    [0, 2, 2, 3, 2, 4, 4, 4, 4], [2, 0, 3, 2, 3, 3, 3, 4, 4], [2, 2, 0, 4, 2, 3, 3, 4, 2], [2, 4, 3, 0, 3, 2, 3, 3, 3],
    [2, 2, 2, 4, 0, 4, 3, 3, 3], [4, 4, 3, 2, 3, 0, 2, 2, 2], [4, 4, 4, 2, 3, 2, 0, 2, 4], [4, 4, 4, 3, 3, 2, 2, 0, 2],
    [4, 4, 4, 3, 3, 2, 2, 0, 2],
];
const VIMSOPAKA_POINTS: [f64; 6] = [20.0, 18.0, 15.0, 10.0, 7.0, 5.0];
/// The vimsopaka groups: (name, varga indices, weights).
pub const VIMSOPAKA_GROUPS: [(&str, &[usize], &[f64]); 4] = [
    ("dasa", &[0, 2, 3, 7, 1, 9, 11, 12, 16, 19], &[3.0, 1.5, 1.5, 1.5, 1.5, 1.5, 1.5, 1.5, 1.5, 5.0]),
    ("shodasa", &[0, 2, 3, 4, 7, 1, 9, 11, 12, 13, 14, 15, 16, 17, 18, 19], &[3.5, 1.0, 1.0, 0.5, 0.5, 3.0, 0.5, 0.5, 2.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 4.0]),
    ("sapta", &[0, 2, 3, 7, 1, 11, 16], &[5.0, 2.0, 3.0, 1.0, 2.5, 4.5, 2.0]),
    ("shad", &[0, 2, 3, 1, 11, 16], &[6.0, 2.0, 4.0, 5.0, 2.0, 1.0]),
];
const LORD_POINT: [usize; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// The compound relationship codes (0 own, 1 great friend .. 5 great enemy) of Sun .. Ketu in one chart.
pub fn compound_relationships(signs: &[i64]) -> Vec<Vec<i64>> {
    (0..9)
        .map(|i| {
            (0..9)
                .map(|j| {
                    let mut code = NATURAL_RELATIONS_9[i][j];
                    if i != j {
                        code += if [1, 2, 3, 9, 10, 11].contains(&(signs[j] - signs[i]).rem_euclid(12)) { -1 } else { 1 };
                    }
                    code
                })
                .collect()
        })
        .collect()
}

/// The rashmis and Parasara's Ishta and Kashta (BPHS 28.2-6) from shadbala's parts.
pub fn rashmis_ishta_kashta(sb: &Shadbala) -> Vec<(&'static str, Map<String, Value>)> {
    sb.planets
        .iter()
        .map(|(name, p)| {
            let ru = 2.0 * (p["uchcha"].as_f64().unwrap_or(0.0) / 10.0 + 1.0);
            let rc = 2.0 * (p["cheshta"].as_f64().unwrap_or(0.0) / 10.0 + 1.0);
            let ishta = (ru * 0.5 - 1.0 + rc * 0.5 - 1.0) * 5.0;
            let mut m = Map::new();
            for (k, v) in [("uchcha_rashmi", ru), ("cheshta_rashmi", rc), ("subha", (ru + rc) * 0.25), ("asubha", 8.0 - (ru + rc) * 0.25),
                           ("ishta", ishta), ("kashta", 60.0 - ishta)] {
                m.insert(k.into(), json!(v));
            }
            (*name, m)
        })
        .collect()
}

/// Vimsopaka bala (0..20) of Sun .. Ketu in the dasa, shodasa, sapta and shad groups; `varga_signs` per VARGA_ORDER.
pub fn vimsopaka_balas(varga_signs: &[[i64; 9]; 20], from_rasi: bool) -> Vec<[f64; 4]> {
    let rel: Vec<Vec<Vec<i64>>> = (0..20).map(|v| compound_relationships(&varga_signs[if from_rasi { 0 } else { v }])).collect();
    (0..9)
        .map(|i| {
            let pts: Vec<f64> = (0..20).map(|v| VIMSOPAKA_POINTS[rel[v][i][LORD_POINT[varga_signs[v][i] as usize]] as usize]).collect();
            std::array::from_fn(|g| {
                let (_, idx, ws) = VIMSOPAKA_GROUPS[g];
                py::sum(idx.iter().zip(ws.iter()).map(|(v, w)| pts[*v] * w)) * 0.05
            })
        })
        .collect()
}

/// The good-varga options of Settings > Balas (BPHS 6.42-53); see vaiseshikamsa_counts.
#[derive(Clone, Debug, Default)]
pub struct AmsaBala {
    pub swarudha: i64,
    pub past_table: bool,
    pub combustion: bool,
    pub dispositor_combustion: bool,
    pub combustion_classical: bool,
    pub defeat: bool,
    pub dispositor_defeat: bool,
    pub neecha: bool,
    pub dispositor_neecha: bool,
    pub dispositor_neecha_rasi: bool,
    pub poor_vimsopaka: bool,
    pub dispositor_poor_vimsopaka: bool,
    pub sayanadi: bool,
    pub dispositor_sayanadi: bool,
    pub rasi_lons: Vec<f64>,
    pub retrograde: Vec<bool>,
    pub lagna_signs: Vec<i64>,
    pub lagna_lon: f64,
    pub ghatis_since_sunrise: f64,
}

const VAISESHIKAMSA_GROUPS: [(&str, &[usize]); 4] = [
    ("shad", &[0, 2, 3, 1, 11, 16]), ("sapta", &[0, 2, 3, 7, 1, 11, 16]), ("dasa", &[0, 2, 3, 7, 1, 9, 11, 12, 16, 19]),
    ("shodasa", &[0, 2, 3, 4, 7, 1, 9, 11, 12, 13, 14, 15, 16, 17, 18, 19]),
];
const MOOLATRIKONA_9: [i64; 9] = [4, 1, 0, 5, 8, 6, 10, 5, 11];
const BAD_SAYANADI: [i64; 6] = [0, 1, 2, 4, 5, 11];

struct AmsaCtx {
    lons: Vec<f64>,
    retro: Vec<bool>,
    als: Vec<Option<i64>>,
    graha: Vec<Option<Vec<i64>>>,
    activity: Option<Vec<i64>>,
}

fn amsa_context(varga_signs: &[[i64; 9]; 20], amsa: &AmsaBala) -> AmsaCtx {
    let mode = amsa.swarudha;
    let mut lons = vec![amsa.lagna_lon];
    lons.extend(&amsa.rasi_lons);
    let mut retro = vec![false];
    retro.extend(if amsa.retrograde.is_empty() { vec![false; 9] } else { amsa.retrograde.clone() });
    let need_all = [2, 4, 7].contains(&mode);
    let (mut als, mut graha) = (vec![None; 20], vec![None; 20]);
    for vi in 0..20 {
        if !need_all && vi != 0 {
            continue;
        }
        let mut signs = vec![amsa.lagna_signs[vi]];
        signs.extend(varga_signs[vi]);
        als[vi] = Some(SS::bhava_arudhas(&signs, &lons, true, true)[0]);
        if mode == 3 || mode == 4 {
            graha[vi] = Some((1..10).map(|p| SS::graha_arudha(p, &signs, &lons, true)).collect());
        }
        if amsa.past_table && vi == 0 {
            als[0] = Some(0);
            graha[0] = Some(vec![0; 9]);
        }
    }
    let activity = (amsa.sayanadi || amsa.dispositor_sayanadi).then(|| {
        crate::avasthas::graha_avasthas(&amsa.rasi_lons, amsa.lagna_lon, amsa.ghatis_since_sunrise, false, None, None)
            .iter()
            .map(|(_, m)| m["activity"].as_i64().unwrap_or(0))
            .collect()
    });
    AmsaCtx { lons, retro, als, graha, activity }
}

/// Another of Sun .. Ketu is 0..1 degree ahead.
fn defeated(p: usize, lons: &[f64]) -> bool {
    (1..10).any(|q| q != p && rem(lons[q] - lons[p], 360.0) <= 1.0)
}

fn swarudha_good(planet: usize, vi: usize, sign: i64, varga_signs: &[[i64; 9]; 20], ctx: &AmsaCtx, amsa: &AmsaBala) -> bool {
    let mode = amsa.swarudha;
    let ref_v = if [1, 3, 5, 6].contains(&mode) { 0 } else { vi };
    let al = |v: usize| ctx.als[v].unwrap_or(0);
    let ok = match mode {
        1 | 2 => (sign - al(ref_v) + 12).rem_euclid(3) == 0,
        3 | 4 => (sign - ctx.graha[ref_v].as_ref().map_or(0, |g| g[planet]) + 12).rem_euclid(3) == 0,
        5 => {
            let lord = SS::SIGN_LORDS[al(0) as usize];
            (sign - varga_signs[vi][lord - 1] + 12).rem_euclid(3) == 0
        }
        6 | 7 => (0..4).any(|k| SS::SIGN_LORDS[((al(ref_v) + 3 * k).rem_euclid(12)) as usize] == planet + 1),
        _ => return false,
    };
    if !ok {
        return false;
    }
    let lord = SS::SIGN_LORDS[sign as usize];
    let here = &varga_signs[vi];
    let rel = (amsa.poor_vimsopaka || amsa.dispositor_poor_vimsopaka).then(|| compound_relationships(here));
    let p = planet + 1;
    if amsa.combustion && vi == 0 && is_combust(p, &ctx.lons, &ctx.retro, true, amsa.combustion_classical) {
        return false;
    }
    if amsa.dispositor_combustion && is_combust(lord, &ctx.lons, &ctx.retro, true, amsa.combustion_classical) {
        return false;
    }
    if amsa.defeat && vi == 0 && defeated(p, &ctx.lons) {
        return false;
    }
    if amsa.dispositor_defeat && defeated(lord, &ctx.lons) {
        return false;
    }
    if amsa.neecha && sign == SS::debilitation(planet + 1) {
        return false;
    }
    if amsa.dispositor_neecha && here[lord - 1] == SS::debilitation(lord) {
        return false;
    }
    if amsa.dispositor_neecha_rasi && varga_signs[0][lord - 1] == SS::debilitation(lord) {
        return false;
    }
    if let Some(rel) = &rel {
        if amsa.poor_vimsopaka && [4, 5].contains(&rel[planet][lord - 1]) {
            return false;
        }
        if amsa.dispositor_poor_vimsopaka {
            let lord2 = SS::SIGN_LORDS[here[lord - 1] as usize];
            if [4, 5].contains(&rel[lord - 1][lord2 - 1]) {
                return false;
            }
        }
    }
    if let Some(act) = &ctx.activity {
        if amsa.sayanadi && BAD_SAYANADI.contains(&act[planet]) {
            return false;
        }
        if amsa.dispositor_sayanadi && BAD_SAYANADI.contains(&act[lord - 1]) {
            return false;
        }
    }
    true
}

/// The number of vargas of the shad, sapta, dasa and shodasa groups in which Sun .. Ketu are well placed (BPHS 6.42-53).
pub fn vaiseshikamsa_counts(varga_signs: &[[i64; 9]; 20], amsa: Option<&AmsaBala>) -> Vec<[i64; 4]> {
    let used = amsa.filter(|a| a.swarudha != 0);
    let ctx = used.map(|a| amsa_context(varga_signs, a));
    (0..9)
        .map(|i| {
            let good: Vec<bool> = (0..20)
                .map(|vi| {
                    let s = varga_signs[vi][i];
                    let owns = LORD_POINT[s as usize] == i || (s == 10 && i == 7) || (s == 7 && i == 8);
                    let basic = owns || SS::exaltation(i + 1) == s || MOOLATRIKONA_9[i] == s;
                    basic || used.is_some_and(|a| swarudha_good(i, vi, s, varga_signs, ctx.as_ref().expect("a context"), a))
                })
                .collect();
            std::array::from_fn(|g| VAISESHIKAMSA_GROUPS[g].1.iter().filter(|&&v| good[v]).count() as i64)
        })
        .collect()
}

/// Shadbala and Bhava Bala of a chart (ephemeris/points.py `chart_shadbala`): the default vargas, the day's timings.
pub fn chart_shadbala(sw: &mut swisseph::Swe, birth: &crate::ephemeris::Birth, chart: &crate::ephemeris::Chart,
                      cfg: &crate::ephemeris::Config) -> crate::Result<Shadbala> {
    use crate::natal as N;
    let lons: [f64; 7] = std::array::from_fn(|i| chart.lon(SEVEN[i]));
    let f: [fn(f64) -> i64; 7] = [N::varga_d1, |x| N::varga_d2(x, true), |x| N::varga_d3(x, false), N::varga_d7, N::varga_d9, N::varga_d12, N::varga_d30];
    let signs: [[i64; 7]; 7] = std::array::from_fn(|v| std::array::from_fn(|i| f[v](lons[i])));
    let d = crate::ephemeris::day_lords(sw, birth, cfg, true, 0, 1)?;
    let day = Day {
        is_day: d["is_day"].as_bool().unwrap_or(true), ghatis_since_sunrise: d["janma_ghatis"].as_f64().unwrap_or(0.0),
        day_ghatis: d["day_ghatis"].as_f64().unwrap_or(30.0), night_ghatis: d["night_ghatis"].as_f64().unwrap_or(30.0),
        day_count: d["day_count"].as_i64().unwrap_or(0),
    };
    Ok(shadbala_and_bhava_bala(&lons, chart.lagna_lon, &signs, &day, birth.year as i64, birth.month as i64, birth.day as i64,
                               birth.hour_local, birth.longitude_east))
}
