//! The Transits tab (server/transits.py; core_logic/transits.py and key_info.py; docs/SOURCES.md section 12: gochara and
//! vedha PD 26.1-8; murthis, taras, special nakshatras, nakshatra aspects and latta PVR ch. 26; kakshyas PVR 25.5.2;
//! anga graha PD 26.35-40): POST /api/transit (the Basic Transit Results views), /api/transit/calendar (the Transit
//! Calendar) and /api/transit/correlation (Longitude Correlation).

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANETS, PLANET_ABBR};
use super::{body, Request};
use crate::ashtakavarga as AV;
use crate::coerce;
use crate::data::string;
use crate::ephemeris::{planet_positions, Config};
use crate::error::{Error, Result};
use crate::py;
use crate::pydt;
use crate::search as S;
use crate::vargas::{self as V, VargaOptions};

const BODIES: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
pub(super) const NAK: f64 = 360.0 / 27.0;
/// by house from the natal Moon
const MURTHI_CLASS: [usize; 12] = [0, 1, 2, 3, 1, 0, 2, 3, 1, 2, 0, 3];
const TARA_MEANING: [&str; 9] = ["Birth", "Wealth", "Danger", "Well-being", "Obstacles", "Achievement", "Death", "Friend", "Good friend"];
const ORDINAL: [&str; 12] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];
const REFERENCES: [&str; 3] = ["Moon", "Lagna", "Arudha lagna"];
const SIGN_TEXT: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
const RASI_NAMES_EN: [&str; 12] = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius",
                                   "Pisces"];

/// Good houses (> 0) from the Moon or lagna, planets 1 Sun .. 9 Ketu, houses 1..12: PD 26.2-8 (Rahu and Ketu as Saturn).
const GOCHARA_GOOD: [[i64; 12]; 10] = [
    [0; 12],
    [0, 0, 1, 0, 0, 1, 0, -1, 0, 1, 1, -1], [1, 0, 1, 0, 0, 1, 1, -1, 0, 1, 1, -1], [0, 0, 1, 0, 0, 1, 0, -1, 0, 0, 1, -1],
    [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 1, -1], [0, 1, 0, 0, 1, 0, 1, -1, 1, 0, 1, -1], [1, 1, 1, 1, 1, -1, 0, 1, 1, 0, 1, 1],
    [-1, -1, 1, -1, 0, 1, 0, -1, 0, 0, 1, -1], [0, 0, 1, 0, 0, 1, 0, -1, 0, 0, 1, -1], [0, 0, 1, 0, 0, 1, 0, -1, 0, 0, 1, -1],
];
/// The vedha house of each good house (PD 26.3-8, with the reference table's two differences); Rahu's and Ketu's rows
/// are the bytes the reference table's reader met past it, kept so the results match (none is a house).
const GOCHARA_VEDHA: [[i64; 12]; 10] = [
    [0; 12],
    [0, 0, 9, 0, 0, 12, 0, 0, 0, 4, 5, 0], [5, 0, 9, 0, 0, 12, 2, 0, 0, 4, 8, 0], [0, 0, 12, 0, 0, 9, 0, 0, 0, 0, 5, 0],
    [0, 5, 0, 3, 0, 9, 0, 1, 0, 7, 12, 0], [0, 12, 0, 0, 4, 0, 3, 0, 10, 0, 8, 0], [8, 7, 1, 10, 9, 0, 0, 5, 11, 0, 6, 3],
    [0, 0, 12, 0, 0, 9, 0, 0, 0, 0, 5, 0], [0, 0, 543973748, 0, 0, 1668179314, 0, 0, 0, 0, 2716453, 0],
    [0, 0, 1869881441, 0, 0, 1702240370, 0, 0, 0, 0, 26984, 0],
];
/// Janma .. Parama Mitra (PVR 26.4.1)
const TARA_GOOD: [bool; 9] = [true, true, false, true, false, true, false, true, true];
/// Saturn, Jupiter, Mars, Sun, Venus, Mercury, Moon, Lagna (PVR 25.5.2)
const KAKSHYA_LORDS: [usize; 8] = [7, 5, 3, 1, 6, 4, 2, 0];
const KAKSHYA_NAMES: [&str; 8] = ["Saturn", "Jupiter", "Mars", "Sun", "Venus", "Mercury", "Moon", "Lagna"];

/// Whether `planet` (1..9) in `house` (0-based, from the Moon or lagna) is in a good house obstructed by a graha in its
/// vedha sign; a lone Saturn does not obstruct the Sun and vice versa, nor Mercury the Moon and vice versa (PD 26.3-5).
fn gochara_vedha(signs: &[i64], planet: usize, house: usize) -> bool {
    if GOCHARA_GOOD[planet][house] <= 0 {
        return false;
    }
    let sign = (signs[planet] + GOCHARA_VEDHA[planet][house] - house as i64 + 143).rem_euclid(12);
    let n = (1..10).filter(|&p| signs[p] == sign).count();
    if n == 1 && ((planet == 1 && signs[7] == sign) || (planet == 7 && signs[1] == sign) || (planet == 2 && signs[4] == sign)) {
        return false;
    }
    n > 0 && !(n == 1 && planet == 4 && signs[2] == sign)
}

// ---------------------------------------------------------------------------------------------------------------------
// The 28-star wheel (key_info.py)
// ---------------------------------------------------------------------------------------------------------------------

pub(super) const NAKSHATRAS_27: [&str; 27] = ["Aswi", "Bhar", "Krit", "Rohi", "Mrig", "Ardr", "Puna", "Push", "Asre", "Magh", "PPha", "UPha", "Hast", "Chit",
                                   "Swat", "Visa", "Anu", "Jye", "Mool", "PSha", "USha", "Srav", "Dhan", "Sata", "PBha", "UBha", "Reva"];

pub(super) fn nakshatras_28() -> Vec<&'static str> {
    let mut v = NAKSHATRAS_27[..21].to_vec();
    v.push("Abhi");
    v.extend(&NAKSHATRAS_27[21..]);
    v
}

/// (name, meaning, steps forward on the 28-star wheel): PVR 26.4.2
pub(super) const SPECIAL_TARAS: [(&str, &str, i64); 11] = [("Janma", "Existence", 0), ("Karma", "Work", 9), ("Samudayika", "Collective", 17),
                                                ("Sanghatika", "Social", 15), ("Jaati", "Family", 3), ("Naidhana", "Death", 6), ("Desa", "Nation", 11),
                                                ("Abhisheka", "Coronation", 27), ("Aadhaana", "Kindling", 18), ("Vainasika", "Destructive", 21),
                                                ("Maanasa", "Mental", 24)];
/// Sun .. Rahu: latta direction and count (inclusive; PVR 26.7)
pub(super) const LATTA: [(i64, i64); 8] = [(1, 12), (-1, 22), (1, 3), (-1, 7), (1, 6), (-1, 5), (1, 8), (-1, 9)];
/// Sun .. Rahu: the aspected stars (inclusive counts; PVR 26.5)
pub(super) const NAK_ASPECTS: [&[i64]; 8] = [&[14, 15], &[14, 15], &[1, 3, 7, 8, 15], &[1, 15], &[10, 15, 19], &[1, 15], &[3, 5, 15, 19], &[]];

pub(super) fn nak27(lon: f64) -> i64 {
    (py::rem(lon, 360.0) / NAK) as i64
}

/// The star on the 28-star wheel: Abhijit is the last quarter of Uttarashadha (276 deg 40 min to 280 deg).
pub(super) fn nak28(lon: f64) -> i64 {
    let x = py::rem(lon, 360.0);
    if (276.0 + 2.0 / 3.0..280.0).contains(&x) {
        return 21;
    }
    let k = nak27(x);
    if k >= 21 { k + 1 } else { k }
}

/// The special nakshatras from a point's star: (name, meaning, star index on the 28-star wheel).
fn special_taras(lon: f64) -> Vec<(&'static str, &'static str, i64)> {
    let k = nak28(lon);
    SPECIAL_TARAS.iter().map(|&(n, m, d)| (n, m, (k + d).rem_euclid(28))).collect()
}

fn special_name(star: i64, table: &[(&str, &str, i64)]) -> String {
    table.iter().find(|t| t.2 == star).map_or("-".to_string(), |(n, m, _)| format!("{n} ({m})"))
}

/// The star a planet (0 Sun .. 7 Rahu) kicks.
pub(super) fn latta_star(planet: usize, lon: f64) -> i64 {
    let (sign, count) = LATTA[planet];
    (nak28(lon) + sign * (count - 1)).rem_euclid(28)
}

/// "Anga graha transits" (PD 26.35-40, PVR 26.6): the limb a planet's transit star falls on, by its count from the natal star.
const ANGA_SIX: [usize; 27] = [0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 4, 4, 5, 5, 5, 5, 5, 5, 5, 5];
const ANGA_NINE: [usize; 27] = [0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 7, 7, 8, 8];
const ANGA_INDEX: [[usize; 27]; 9] = [
    [0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 7, 7],
    [0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6, 6, 6, 7, 7, 7],
    [0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 4, 4, 5, 5, 5, 5, 6, 6, 6, 6, 7, 7],
    ANGA_SIX, ANGA_SIX, ANGA_SIX, ANGA_NINE, ANGA_NINE, ANGA_NINE,
];
const LIMBS_SIX: [&str; 9] = ["Head", "Face", "Two hands", "Stomach", "Privities", "Two feet", "-", "-", "-"];
const LIMBS_NINE: [&str; 9] = ["Face", "Right hand", "Right leg", "Left leg", "Left hand", "Stomach", "Head", "Eyes", "Back"];
const RES_SIX: [&str; 9] = ["Grief", "Gains", "Untoward events", "Influx of wealth", "Loss", "Honor and fame", "-", "-", "-"];
const RES_NINE: [&str; 9] = ["Sorrow", "Happiness", "Travel", "Loss", "Profit", "Sexual union", "Joy", "Comforts", "Danger to life"];
const ANGA_LIMBS: [[&str; 9]; 9] = [
    ["Face", "Head", "Chest", "Right hand", "Two feet", "Left hand", "Two eyes", "Privities", "-"],
    ["Face", "Head", "Back", "Tow eyes", "Chest", "Left hand", "Two feet", "Right hand", "-"],
    ["Face", "Two feet", "Chest", "Left hand", "Head", "Face", "Right hand", "Two eyes", "-"],
    LIMBS_SIX, LIMBS_SIX, LIMBS_SIX, LIMBS_NINE, LIMBS_NINE, LIMBS_NINE,
];
const ANGA_RESULTS: [[&str; 9]; 9] = [
    ["Destruction", "Influx of wealth", "Success", "Monetary benefits", "Loss of wealth", "Physical ailments", "Gain", "Danger to life", "-"],
    ["Great fear", "Safety", "Defeat of enemies", "Monetary gains", "Calm of mind", "Quarrel", "Going abroad", "Financial gain", "-"],
    ["Death", "Quarrel", "Success", "Poverty", "Gain", "Great fear", "Happiness", "Going abroad", "-"],
    RES_SIX, RES_SIX, RES_SIX, RES_NINE, RES_NINE, RES_NINE,
];

pub(super) fn anga_graha(transit: &[f64], natal_ref: f64) -> Vec<(&'static str, &'static str)> {
    let k = nak27(natal_ref);
    (0..transit.len()).map(|p| {
        let i = ANGA_INDEX[p][(nak27(transit[p]) - k).rem_euclid(27) as usize];
        (ANGA_LIMBS[p][i], ANGA_RESULTS[p][i])
    }).collect()
}

// where the special nakshatra lists' rules come from, under each list: modern teaching, not a classical text
const SPECIAL_NAKS_NOTE: &str = "Special nakshatras, counted from the natal {}'s star on the 28-star wheel with Abhijit: Janma 1st, Jaati 4th, \
Naidhana 7th, Karma 10th, Desa 12th, Sanghatika 16th, Samudayika 18th, Aadhaana 19th, Vainasika 22nd, Maanasa 25th, Abhisheka 28th. These are \
the 28-star counts taught in Sanjay Rath's school (Sri Jagannath Centre), which the app follows; classical lists differ (Jataka Parijata, as \
quoted, counts 27 stars and puts Vainasika 23rd, Jaati 25th and Desa 26th).";
const NAK_ASPECTS_NOTE: &str = "Planetary aspects on nakshatras, counted from the graha's own star (its 1st) on the 28-star wheel: Su and Mo \
14th, 15th; Ma 1st, 3rd, 7th, 8th, 15th; Me and Ve 1st, 15th; Ju 10th, 15th, 19th; Sa 3rd, 5th, 15th, 19th; Ra and Ke none. From Sanjay Rath's \
Crux of Vedic Astrology (p. 11), which names no classical source, and they are not the Sarvatobhadra's vedhas. ";

fn special_note(of: &str) -> String {
    SPECIAL_NAKS_NOTE.replace("{}", of)
}

// ---------------------------------------------------------------------------------------------------------------------
// The views
// ---------------------------------------------------------------------------------------------------------------------

/// The lagna and Sun .. Ketu of a chart.
fn lons(c: &Ctx) -> [f64; 10] {
    c.nine()
}

/// The murthi of each planet: the Moon's sign at its last entry into its sign, from the natal Moon (not the Moon's).
/// `last`: (signs, D-1 signs, murthis) of a row a day or less before, whose murthi a graha keeps while its sign and its D-1
/// sign (`d1`, this row's) are both the same.
pub(super) fn murthis(jd: f64, signs: &[i64], moon_sign: i64, cfg: &Config, last: Option<&(Vec<i64>, Vec<i64>, Vec<String>)>, d1: &[i64]) -> Result<Vec<String>> {
    let mut out = vec!["-".to_string(); 10];
    let moon = S::body_longitude(2, cfg, None)?;
    for p in 1..9 {
        if p == 2 {
            continue;
        }
        if let Some((ls, ld, lm)) = last {
            if ls[p] == signs[p] && ld[p] == d1[p] {
                out[p] = lm[p].clone();
                continue;
            }
        }
        let a = S::reaches(jd, p, signs[p] as f64 * 30.0, true, cfg, None)?;
        let b = S::reaches(jd, p, signs[p] as f64 * 30.0 + 29.9998, true, cfg, None)?;
        let entry = if b > a { b } else { a };
        let k = MURTHI_CLASS[(py::floordiv(moon.at(entry)?, 30.0) as i64 - moon_sign).rem_euclid(12) as usize];
        out[p] = string("murthis", k).to_string();
    }
    out[9] = out[8].clone(); // Ketu copies Rahu
    Ok(out)
}

/// The natal point the house and star counts run from (the Moon, the lagna or the arudha lagna).
fn reference_of(natal: &Ctx, reference: i64) -> f64 {
    let nl = lons(natal);
    if reference == 2 {
        let signs: Vec<i64> = nl.iter().map(|&x| py::floordiv(x, 30.0) as i64).collect();
        return crate::strength::bhava_arudhas(&signs, &nl, natal.s.bool("arudha_exceptions_bhava"), natal.s.bool("arudha_nodes"))[0] as f64 * 30.0;
    }
    nl[if reference == 0 { 2 } else { 0 }]
}

fn standard(jd: f64, tl: &[f64; 10], cfg: &Config, rf: f64) -> Result<Vec<Value>> {
    let (moon_sign, moon_nak) = (py::floordiv(rf, 30.0) as i64, (rf / NAK) as i64);
    let signs: Vec<i64> = tl.iter().map(|&x| py::floordiv(x, 30.0) as i64).collect();
    let murthi = murthis(jd, &signs, moon_sign, cfg, None, &[])?;
    let (mut under, mut causing): (Vec<Vec<&str>>, Vec<Vec<&str>>) = (vec![Vec::new(); 10], vec![Vec::new(); 10]);
    for p in 1..10 {
        let house = (signs[p] - moon_sign).rem_euclid(12) as usize;
        if gochara_vedha(&signs, p, house) {
            let sign = (signs[p] + GOCHARA_VEDHA[p][house] - house as i64 + 143).rem_euclid(12);
            for q in 1..10 {
                if signs[q] == sign {
                    under[p].push(BODIES[q]);
                    causing[q].push(BODIES[p]);
                }
            }
        }
    }
    let joined = |v: &[&str]| if v.is_empty() { "-".to_string() } else { v.join(", ") };
    Ok((1..10).map(|p| {
        let house = (signs[p] - moon_sign).rem_euclid(12) as usize;
        let tara = ((tl[p] / NAK) as i64 - moon_nak).rem_euclid(9) as usize;
        json!([BODIES[p], format!("{} ({})", string("taras", tara).trim(), TARA_MEANING[tara]), if p == 2 { "-".to_string() } else { murthi[p].clone() },
               format!("{}{}", ORDINAL[house], if GOCHARA_GOOD[p][house] > 0 { " (Good)" } else { "" }), joined(&under[p]), joined(&causing[p])])
    }).collect())
}

fn houses(nl: &[f64; 10], tl: &[f64; 10]) -> Vec<Value> {
    let refs = [py::floordiv(nl[2], 30.0) as i64, py::floordiv(nl[0], 30.0) as i64, crate::natal::varga_d9(nl[2]), crate::natal::varga_d9(nl[0])];
    (1..10).map(|p| {
        let mut row = vec![json!(BODIES[p])];
        row.extend(refs.iter().map(|r| json!(ORDINAL[(py::floordiv(tl[p], 30.0) as i64 - r).rem_euclid(12) as usize])));
        Value::Array(row)
    }).collect()
}

fn av_rows(nl: &[f64; 10], tl: &[f64; 10], c: &Ctx, natal_varga: i64, transit_varga: i64) -> Result<Vec<Value>> {
    let ab: Vec<&str> = std::iter::once("As").chain(PLANET_ABBR[..7].iter().copied()).collect();
    let opt = c.varga_options();
    let nl: Vec<f64> = nl.iter().map(|&x| V::varga_longitude(x, natal_varga, &opt)).collect::<Result<_>>()?;
    let tl: Vec<f64> = tl.iter().map(|&x| V::varga_longitude(x, transit_varga, &opt)).collect::<Result<_>>()?;
    let table = AV::table(&[true; 6]); // the bindus with every Parasara cell as the view has them
    let signs: Vec<i64> = nl[..8].iter().map(|&x| py::floordiv(x, 30.0) as i64).collect();
    let (parasara, definition, bhava_driven) = super::av::options(&c.s);
    let av = AV::ashtakavarga_tables(&signs, &parasara, definition, bhava_driven, false);
    Ok((0..8).map(|p| {
        let s = py::floordiv(tl[p], 30.0) as i64;
        let lord = KAKSHYA_LORDS[(py::rem(tl[p], 30.0) / 3.75) as usize];
        let who: Vec<&str> = (0..8).filter(|&c| table[p][c][(s - signs[c]).rem_euclid(12) as usize] != 0).map(|c| ab[c]).collect();
        let sav: i64 = (1..8).map(|q| av.bav[q][s as usize]).sum();
        json!([BODIES[p], av.bav[p][s as usize].to_string(), sav.to_string(), BODIES[lord], i64::from(who.contains(&ab[lord])).to_string(), who.join(", ")])
    }).collect())
}

/// Each body's kakshya: the eighth of its sign (3 deg 45' each) it is in, and that kakshya's lord.
pub(super) fn kakshyas(tl: &[f64; 10]) -> Vec<Value> {
    let dms = |d: f64| format!("{}°{:02}'", d as i64, (py::rem(d, 1.0) * 60.0).round_ties_even() as i64);
    tl.iter().enumerate().map(|(p, &x)| {
        let lon = py::norm360(x);
        let deg = py::rem(lon, 30.0);
        let k = (py::floordiv(deg, 3.75) as usize).min(7);
        let start = k as f64 * 3.75;
        json!([BODIES[p], RASI_NAMES_EN[py::floordiv(lon, 30.0) as usize], ORDINAL[k], format!("{}-{}", dms(start), dms(start + 3.75)), KAKSHYA_NAMES[k]])
    }).collect()
}

fn views(natal: &Ctx, t: &Ctx, reference: i64, natal_varga: i64, transit_varga: i64) -> Result<Value> {
    let (nl, tl) = (lons(natal), lons(t));
    let rf = reference_of(natal, reference);
    let transit: Vec<f64> = tl[1..10].to_vec();
    let names = &BODIES[1..];
    let n28 = nakshatras_28();
    let special_naks = |rf: f64| -> Vec<Value> {
        let table = special_taras(rf);
        names.iter().zip(&transit).map(|(n, &x)| json!([n, special_name(nak28(x), &table)])).collect()
    };
    let aspects = |rf: f64| -> Vec<Value> {
        let table = special_taras(rf);
        names.iter().enumerate().map(|(p, n)| {
            let stars: &[i64] = if p < 7 { NAK_ASPECTS[p] } else { &[] };
            let hits: Vec<String> = stars.iter().map(|c| special_name((nak28(transit[p]) + c - 1).rem_euclid(28), &table)).filter(|h| h != "-").collect();
            json!([n, special_name(nak28(transit[p]), &table), hits.join(", ")])
        }).collect()
    };
    let latta = {
        let table = special_taras(nl[2]);
        let lagna = nak28(nl[0]);
        names.iter().enumerate().map(|(p, n)| {
            let star = if p == 8 { nak28(transit[p]) } else { latta_star(p, transit[p]) };
            if star == lagna {
                return json!([n, n28[star as usize], "Lagna nakshatra (nakshatra of natal lagna)"]);
            }
            let name = special_name(star, &table);
            json!([n, n28[star as usize], if name != "-" { name.replacen(" (", " nakshatra (", 1) } else { "-".into() }])
        }).collect::<Vec<_>>()
    };
    let (am, al, asun) = (anga_graha(&transit, nl[2]), anga_graha(&transit, nl[0]), anga_graha(&transit, nl[1]));
    let anga: Vec<Value> = (0..9).map(|p| json!([names[p], am[p].0, am[p].1, al[p].0, al[p].1, asun[p].0, asun[p].1])).collect();
    Ok(json!([
        {"key": "standard", "name": "Standard", "note": format!("Reference: {} of natal D-1", REFERENCES[reference as usize]),
         "rows": standard(t.birth.jd_ut(), &tl, &t.cfg, rf)?, "columns": ["Graha", "Tara", "Murthi", "Bhava", "Under vedha from", "Causing vedha to"]},
        {"key": "houses", "name": "Bhavas from lagna & Moon", "rows": houses(&nl, &tl),
         "columns": ["Graha", "From Moon", "From Lagna", "From Navamsa Moon", "From Navamsa Lagna"]},
        {"key": "ashtakavarga", "name": "Ashtakavarga related", "note": format!("Natal varga: D-{natal_varga}, Transit varga: D-{transit_varga}"),
         "rows": av_rows(&nl, &tl, t, natal_varga, transit_varga)?, "columns": ["Graha", "AV Score", "SAV Score", "Kakshya", "Good?", "Good bhava from references"]},
        {"key": "kakshya", "name": "Kakshyas", "columns": ["Graha", "Sign", "Kakshya", "Span", "Kakshya lord"], "rows": kakshyas(&tl)},
        {"key": "special_naks", "name": "Special nakshatras (Moon)", "columns": ["Graha", "Special nakshatra occupied"], "note": special_note("Moon"),
         "rows": special_naks(nl[2])},
        {"key": "special_naks_lagna", "name": "Special nakshatras (lagna)", "columns": ["Graha", "Special nakshatra occupied"], "note": special_note("lagna"),
         "rows": special_naks(nl[0])},
        {"key": "special_nak_aspects", "name": "Aspects on special nakshatras (Moon)", "rows": aspects(nl[2]),
         "columns": ["Graha", "Occupied special nakshatra", "Special nakshatras aspected"], "note": format!("{NAK_ASPECTS_NOTE}{}", special_note("Moon"))},
        {"key": "special_nak_aspects_lagna", "name": "Aspects on special nakshatras (lagna)", "rows": aspects(nl[0]),
         "columns": ["Graha", "Occupied special nakshatra", "Special nakshatras aspected"], "note": format!("{NAK_ASPECTS_NOTE}{}", special_note("lagna"))},
        {"key": "latta", "name": "Latta", "columns": ["Graha", "Latta on", "Anything special about it"], "rows": latta},
        {"key": "anga_graha", "name": "Anga graha",
         "columns": ["Graha", "Limb (Moon)", "Result (from Moon)", "Limb (lagna)", "Result (from lagna)", "Limb (Sun)", "Result (from Sun)"], "rows": anga},
    ]))
}

fn division_of(b: &Value, key: &str) -> Result<i64> {
    match b.get(key) {
        None => Ok(1),
        Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid(format!("{key}: one of the divisions"))),
    }
}

/// The transit chart (the request's `birth`) and the natal one (`natal`), under the same settings.
fn both_charts(b: &Value) -> Result<(Ctx, Ctx)> {
    let natal_v = b.get("natal").ok_or_else(|| Error::Invalid("natal: required".into()))?;
    crate::birth::parse(natal_v)?;
    let t = ctx::from_body(b)?;
    let n = ctx::raw(natal_v, b.get("settings"))?;
    // the natal chart was built after the transit's: its settings' tables are the request's again
    ctx::apply_process_wide(&t.s);
    Ok((t, n))
}

/// POST /api/transit (TransitReq): the Basic Transit Results views of the transit chart against the natal one.
pub fn transit(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let reference = match b.get("reference") {
        None => 0,
        Some(v) => coerce::int(v).filter(|r| (0..=2).contains(r)).ok_or_else(|| Error::Invalid("reference: 0 to 2".into()))?,
    };
    let (nv, tv) = (division_of(&b, "natal_varga")?, division_of(&b, "transit_varga")?);
    let (t, n) = both_charts(&b)?;
    views(&n, &t, reference, nv, tv)
}

// ---------------------------------------------------------------------------------------------------------------------
// The Transit Calendar
// ---------------------------------------------------------------------------------------------------------------------

const ITEMS: [&str; 6] = ["moon", "lagna", "tara", "murthi", "av", "kakshya"];

fn house_text(h: usize, good: bool, vedha: bool) -> String {
    format!("{}{}", ORDINAL[h], if vedha { " (vedha)" } else if good { " (good)" } else { "" })
}

/// transits.calendar: every `step` days from the transit moment, the chosen items of each planet, from the chosen vargas
/// of the natal and transit charts. `offset`: rows to skip first.
#[allow(clippy::too_many_arguments)]
fn calendar(natal: &Ctx, t: &Ctx, step: f64, count: i64, items: &[String], natal_varga: i64, transit_varga: i64, offset: i64) -> Result<Value> {
    let has = |k: &str| items.iter().any(|i| i == k);
    let opt = t.varga_options();
    let nl: Vec<f64> = lons(natal).iter().map(|&x| V::varga_longitude(x, natal_varga, &opt)).collect::<Result<_>>()?;
    let natal_signs: Vec<i64> = nl[..8].iter().map(|&x| py::floordiv(x, 30.0) as i64).collect();
    let (parasara, definition, bhava_driven) = super::av::options(&t.s);
    let av = AV::ashtakavarga_tables(&natal_signs, &parasara, definition, bhava_driven, false);
    let (moon_nak, moon_sign) = ((nl[2] / NAK) as i64, natal_signs[2]);
    let tb = &t.birth;
    let start = pydt::when(i64::from(tb.year), i64::from(tb.month), i64::from(tb.day), tb.hour_local)?;
    let mut rows = Vec::new();
    let mut last: Option<(Vec<i64>, Vec<i64>, Vec<String>)> = None;
    for k in offset..offset + count {
        let jd = tb.jd_ut() + k as f64 * step;
        let pos = planet_positions(jd, &t.cfg, None, false)?;
        let lon = |p: &str| pos.iter().find(|(n, _)| *n == p).map_or(0.0, |(_, x)| x.lon);
        let mut tlons = vec![nl[0]];
        for p in PLANETS {
            tlons.push(V::varga_longitude(lon(p), transit_varga, &opt)?);
        }
        let signs: Vec<i64> = tlons.iter().map(|&x| py::floordiv(x, 30.0) as i64).collect();
        let d1: Vec<i64> = std::iter::once(0).chain(PLANETS.iter().map(|p| py::floordiv(lon(p), 30.0) as i64)).collect();
        let naks: Vec<i64> = tlons.iter().map(|&x| (x / NAK) as i64).collect();
        let murthi = if has("murthi") { murthis(jd, &signs, moon_sign, &t.cfg, last.as_ref(), &d1)? } else { Vec::new() };
        last = if step <= 1.0 { Some((signs.clone(), d1, murthi.clone())) } else { None };
        let mut cells = Map::new();
        for p in 1..10 {
            let hm = (signs[p] - natal_signs[2] + 12).rem_euclid(12) as usize;
            let hl = (signs[p] - natal_signs[0] + 12).rem_euclid(12) as usize;
            let tara = (naks[p] - moon_nak + 27).rem_euclid(9) as usize;
            let mut cell = Map::new();
            cell.insert("sign".into(), json!(SIGN_TEXT[signs[p].rem_euclid(12) as usize]));
            if has("moon") {
                cell.insert("moon".into(), json!(house_text(hm, GOCHARA_GOOD[p][hm] > 0, gochara_vedha(&signs, p, hm))));
            }
            if has("lagna") {
                cell.insert("lagna".into(), json!(house_text(hl, GOCHARA_GOOD[p][hl] > 0, gochara_vedha(&signs, p, hl))));
            }
            if has("tara") {
                cell.insert("tara".into(), json!(format!("{}{}", string("taras", tara).trim(), if TARA_GOOD[tara] { " (good)" } else { "" })));
            }
            if has("murthi") {
                let m = if p == 2 { "-" } else { murthi[p].as_str() };
                cell.insert("murthi".into(), json!(m.split(" - ").next().unwrap_or("")));
            }
            if has("av") && p < 8 {
                let sav: i64 = (1..8).map(|q| av.bav[q][signs[p] as usize]).sum();
                cell.insert("av".into(), json!(format!("{}/{}", av.bav[p][signs[p] as usize], sav)));
            }
            if has("kakshya") {
                cell.insert("kakshya".into(), json!(BODIES[KAKSHYA_LORDS[(py::rem(tlons[p], 30.0) / 3.75) as usize]]));
            }
            cells.insert(BODIES[p].into(), Value::Object(cell));
        }
        rows.push(json!({"when": start.plus(pydt::days(k as f64 * step)?)?.isoformat(), "cells": cells}));
    }
    Ok(Value::Array(rows))
}

/// POST /api/transit/calendar (CalendarReq).
pub fn transit_calendar(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let step = match b.get("step") {
        None => 1.0,
        Some(v) => coerce::float(v).filter(|s| *s > 0.0 && *s <= 366.0).ok_or_else(|| Error::Invalid("step: over 0, at most 366".into()))?,
    };
    let count = match b.get("count") {
        None => 15,
        Some(v) => coerce::int(v).filter(|c| (1..=100).contains(c)).ok_or_else(|| Error::Invalid("count: 1 to 100".into()))?,
    };
    let items: Vec<String> = match b.get("items") {
        None => ITEMS.iter().map(|s| s.to_string()).collect(),
        Some(Value::Array(a)) => a.iter().map(|x| x.as_str().filter(|s| ITEMS.contains(s)).map(str::to_string))
            .collect::<Option<_>>().ok_or_else(|| Error::Invalid("items: the calendar's items".into()))?,
        Some(_) => return Err(Error::Invalid("items: a list".into())),
    };
    let (nv, tv) = (division_of(&b, "natal_varga")?, division_of(&b, "transit_varga")?);
    let offset = match b.get("offset") {
        None => 0,
        Some(v) => coerce::int(v).filter(|o| (0..=4000).contains(o)).ok_or_else(|| Error::Invalid("offset: 0 to 4000".into()))?,
    };
    let (t, n) = both_charts(&b)?;
    super::modes::found_or_overflow(calendar(&n, &t, step, count, &items, nv, tv, offset))
}

// ---------------------------------------------------------------------------------------------------------------------
// Longitude Correlation
// ---------------------------------------------------------------------------------------------------------------------

const CORRELATION_VARGAS: [i64; 11] = [1, 9, 7, 10, 11, 12, 16, 20, 24, 30, 60];
const CORRELATION_ORDER: [&str; 9] = ["Jupiter", "Saturn", "Rahu", "Ketu", "Mars", "Sun", "Venus", "Mercury", "Moon"];
/// these print the scheme tag "(Trd)"; the default of each
const CORRELATION_TAGS: [i64; 7] = [7, 10, 12, 16, 20, 24, 60];
const ARUDHAS: [&str; 12] = ["AL", "A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9", "A10", "A11", "UL"];
const TRANSIT_MIN_VIRUPAS: f64 = 80.0;

/// The natal points the tab reads (the transit chart has no arudhas yet when this runs: 0).
fn correlation_points(c: &Ctx) -> Vec<(&'static str, f64)> {
    let sp = c.ch.special.as_ref();
    let sl = |k: &str| sp.and_then(|s| s.special_lagnas.iter().find(|x| x.0 == k)).map_or(0.0, |x| x.1);
    let mut p: Vec<(&'static str, f64)> = vec![("Lagna", c.ch.lagna_lon)];
    p.extend(PLANETS.iter().map(|n| (*n, c.lon(n))));
    p.extend([("Bhava Lagna", sl("Bhava_Lagna")), ("Hora Lagna", sl("Hora_Lagna")), ("Ghati Lagna", sl("Ghati_Lagna"))]);
    p.extend(ARUDHAS.iter().map(|a| (*a, 0.0)));
    p
}

fn fold(mut d: f64) -> f64 {
    while d < 0.0 {
        d += 360.0;
    }
    while d >= 360.0 {
        d -= 360.0;
    }
    d
}

/// (orb, strength) of planet `planet` (1 Sun .. 9 Ketu) at `transit` on a point at `natal`.
fn aspect_orb(natal: f64, transit: f64, planet: i64, orb: f64) -> (f64, &'static str) {
    let mut d = fold(natal - transit);
    if planet == 9 {
        return (d, "None");
    }
    if planet == 8 {
        d = 360.0 - d;
    }
    if d < orb {
        return (d.abs(), "Full");
    }
    if 360.0 - orb <= d {
        return ((360.0 - d).abs(), "Full");
    }
    if 180.0 - orb <= d && d < orb + 180.0 {
        return ((d - 180.0).abs(), "Full");
    }
    if 330.0 - orb <= d && d < orb + 330.0 {
        return ((d - 60.0).abs(), if planet == 8 { "Full" } else { "None" });
    }
    for (centre, full, part) in [(60.0, &[7][..], "1/4"), (90.0, &[3][..], "3/4"), (120.0, &[5, 8][..], "1/2"), (210.0, &[3][..], "3/4"),
                                 (240.0, &[5, 8][..], "1/2"), (270.0, &[7][..], "1/4")] {
        if centre - orb <= d && d < orb + centre {
            return ((d - centre).abs(), if full.contains(&planet) { "Full" } else { part });
        }
    }
    (d, "None")
}

fn orb_to(natal: f64, transit: f64, planet: i64, orb: f64, centres: &[f64]) -> f64 {
    let mut d = fold(natal - transit);
    if planet == 8 || planet == 9 {
        d = 360.0 - d;
    }
    if d < orb {
        return d.abs();
    }
    if 360.0 - orb <= d {
        return (360.0 - d).abs();
    }
    for &c in centres {
        if c - orb <= d && d < orb + c {
            return (d - c).abs();
        }
    }
    360.0
}

/// transits.transit_aspect_hit: whether the tab lists the pair, and the orb or virupas.
fn aspect_hit(natal: f64, transit: f64, planet: i64, mode: i64, orb: f64) -> Option<f64> {
    match mode {
        1 => {
            let (o, s) = aspect_orb(natal, transit, planet, orb);
            (s != "None" && s != "1/4").then_some(o)
        }
        2 | 3 => {
            let o = orb_to(natal, transit, planet, orb, if mode == 2 { &[90.0, 180.0, 270.0] } else { &[120.0, 240.0, 180.0] });
            (o < 360.0).then_some(o)
        }
        _ => {
            let v = (crate::shadbala::aspect_value(natal - transit, planet, true) as i64).abs() as f64;
            (v >= TRANSIT_MIN_VIRUPAS).then_some(v)
        }
    }
}

fn planet_index(n: &str) -> i64 {
    PLANETS.iter().position(|p| *p == n).map_or(0, |i| i as i64 + 1)
}

/// POST /api/transit/correlation (CorrelationReq): natal points aspected by the transit grahas, Parasara's rule (above a
/// threshold, D-1 and ten vargas) or by orb (conjunctions and aspects, squares, trines and the 7th) in a division.
pub fn correlation(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let threshold = match b.get("threshold") {
        None => 80.0,
        Some(v) => coerce::float(v).filter(|t| (0.0..=100.0).contains(t)).ok_or_else(|| Error::Invalid("threshold: 0 to 100".into()))?,
    };
    let rule = match b.get("rule") {
        None => 0,
        Some(v) => coerce::int(v).filter(|r| (0..=3).contains(r)).ok_or_else(|| Error::Invalid("rule: 0 to 3".into()))?,
    };
    let orb = match b.get("orb") {
        None => 1.0,
        Some(v) => coerce::float(v).filter(|o| *o > 0.0 && *o <= 30.0).ok_or_else(|| Error::Invalid("orb: over 0, at most 30".into()))?,
    };
    let division = division_of(&b, "division")?;
    let (t, n) = both_charts(&b)?;
    let def = VargaOptions::default();
    let points = correlation_points(&n);
    let speeds = planet_positions(t.birth.jd_ut(), &t.cfg, None, false)?;
    let speed = |p: &str| speeds.iter().find(|(m, _)| *m == p).map_or(0.0, |(_, x)| x.speed);
    let mut rows = Vec::new();
    if rule != 0 {
        for planet in CORRELATION_ORDER {
            let i = planet_index(planet);
            let lon = V::varga_longitude(t.lon(planet), division, &def)?;
            for (name, x) in &points {
                if ARUDHAS.contains(name) {
                    continue; // the arudhas are signs, not longitudes: nothing to take an orb from
                }
                let nx = V::varga_longitude(*x, division, &def)?;
                if let Some(hit) = aspect_hit(nx, lon, i, rule, orb) {
                    rows.push(json!({"planet": planet, "lon": lon, "speed": speed(planet), "point": format!("{name} in D-{division}"), "percent": hit,
                                     "natal_lon": nx}));
                }
            }
        }
        return Ok(Value::Array(rows));
    }
    let source = correlation_points(&t);
    for planet in CORRELATION_ORDER {
        let i = planet_index(planet);
        for ((name, lon), (_, src)) in points.iter().zip(&source) {
            for d in CORRELATION_VARGAS {
                let x = if d == 1 { *lon } else { V::varga_longitude(*src, d, &def)? };
                let v = crate::shadbala::aspect_value(x - t.lon(planet), i, true);
                if v >= threshold {
                    let natal_lon = if d == 1 { *lon } else { V::varga_longitude(*src, d, &def)? };
                    let tag = if CORRELATION_TAGS.contains(&d) { " (Trd)" } else { "" };
                    rows.push(json!({"planet": planet, "lon": t.lon(planet), "speed": speed(planet), "point": format!("{name} in D-{d}{tag}"), "percent": v,
                                     "natal_lon": natal_lon}));
                }
            }
        }
    }
    Ok(Value::Array(rows))
}
