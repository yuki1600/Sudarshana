//! The natal chart's tables and rules (core_logic/natal_chart and utils.py; docs/SOURCES.md sections 2-4): signs,
//! nakshatras and dignities (BPHS 3.49-58 and 4), the default varga functions the strengths use (BPHS 6), arudhas
//! (BPHS 29), chara karakas (BPHS 32), combustion and graha war, the Mrityu and Pushkara bhagas (PD 13.10-11, JP 1.58)
//! and the malicious divisions (PM 8.61, 9.4).

use crate::py::{floordiv, norm360, rem};

pub const RASI_NAMES_SA: [&str; 12] =
    ["Mesha", "Vrishabha", "Mithuna", "Karka", "Simha", "Kanya", "Tula", "Vrischika", "Dhanus", "Makara", "Kumbha", "Meena"];
pub const RASI_NAMES_EN: [&str; 12] =
    ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius", "Pisces"];
pub const RASI_LORDS: [&str; 12] =
    ["Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Saturn", "Jupiter"];
pub const NAKSHATRA_NAMES: [&str; 27] = [
    "Ashwini", "Bharani", "Krittika", "Rohini", "Mrigashira", "Ardra", "Punarvasu", "Pushya", "Ashlesha", "Magha",
    "Purva Phalguni", "Uttara Phalguni", "Hasta", "Chitra", "Svati", "Vishakha", "Anuradha", "Jyeshtha", "Mula",
    "Purva Ashadha", "Uttara Ashadha", "Shravana", "Dhanishta", "Shatabhisha", "Purva Bhadrapada", "Uttara Bhadrapada", "Revati",
];
pub const NAKSHATRA_LORDS: [&str; 27] = [
    "Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury", "Ketu", "Venus", "Sun", "Moon", "Mars",
    "Rahu", "Jupiter", "Saturn", "Mercury", "Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury",
];
pub const PLANETS: [&str; 9] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];

/// Exaltation sign and deep exaltation degree (natal_chart EXALTATION, by name).
pub fn exaltation(planet: &str) -> Option<(i64, f64)> {
    Some(match planet {
        "Sun" => (0, 10.0),
        "Moon" => (1, 3.0),
        "Mars" => (9, 28.0),
        "Mercury" => (5, 15.0),
        "Jupiter" => (3, 5.0),
        "Venus" => (11, 27.0),
        "Saturn" => (6, 20.0),
        "Rahu" => (1, 20.0),
        "Ketu" => (7, 20.0),
        _ => return None,
    })
}

/// The debilitation sign, the 7th from the exaltation, and the same degree.
pub fn debilitation(planet: &str) -> Option<(i64, f64)> {
    exaltation(planet).map(|(s, d)| ((s + 6).rem_euclid(12), d))
}

/// The moolatrikona zone: (sign, start, end).
pub fn moolatrikona(planet: &str) -> Option<(i64, f64, f64)> {
    Some(match planet {
        "Sun" => (4, 0.0, 20.0),
        "Moon" => (1, 3.0, 30.0),
        "Mars" => (0, 0.0, 12.0),
        "Mercury" => (5, 15.0, 20.0),
        "Jupiter" => (8, 0.0, 10.0),
        "Venus" => (6, 0.0, 15.0),
        "Saturn" => (10, 0.0, 20.0),
        _ => return None,
    })
}

pub fn own_signs(planet: &str) -> &'static [i64] {
    match planet {
        "Sun" => &[4],
        "Moon" => &[3],
        "Mars" => &[0, 7],
        "Mercury" => &[2, 5],
        "Jupiter" => &[8, 11],
        "Venus" => &[1, 6],
        "Saturn" => &[9, 10],
        "Rahu" => &[10],
        "Ketu" => &[7],
        _ => &[],
    }
}

fn sign_of(lon: f64) -> i64 {
    floordiv(norm360(lon), 30.0) as i64
}

/// Dignity: Exalted, Moolatrikona, Own Sign, Debilitated or General Sign (get_graha_dignity).
pub fn graha_dignity(planet: &str, longitude: f64) -> &'static str {
    let Some((ex_sign, _)) = exaltation(planet) else { return "Neutral" };
    let lon = norm360(longitude);
    let sign = floordiv(lon, 30.0) as i64;
    let deg = lon - sign as f64 * 30.0;
    // the moolatrikona sign is split by degree (BPHS): never two at once
    if let Some((mt, start, end)) = moolatrikona(planet) {
        if sign == mt {
            if start <= deg && deg < end {
                return "Moolatrikona";
            }
            return if sign == ex_sign && deg < start { "Exalted" } else { "Own Sign" };
        }
    }
    if sign == ex_sign {
        return "Exalted";
    }
    if sign == (ex_sign + 6).rem_euclid(12) {
        return "Debilitated";
    }
    if let Some((mt, start, end)) = moolatrikona(planet) {
        if sign == mt && start <= deg && deg <= end {
            return "Moolatrikona";
        }
    }
    if own_signs(planet).contains(&sign) {
        return "Own Sign";
    }
    "General Sign"
}

/// (nakshatra 0..26, pada 1..4, degrees in the nakshatra) of a longitude (get_nakshatra_info).
pub fn nakshatra_info(longitude: f64) -> (i64, i64, f64) {
    let lon = norm360(longitude);
    let span = 360.0 / 27.0;
    let pada_span = span / 4.0;
    let nak = floordiv(lon, span) as i64;
    let within = lon - nak as f64 * span;
    (nak, floordiv(within, pada_span) as i64 + 1, within)
}

/// utils.split_sign_dms: sign, degrees, minutes, seconds (seconds within 1e-4 of 60 carry over, below 1e-4 are 0).
pub fn split_sign_dms(lon: f64) -> (i64, i64, i64, f64) {
    let lon = rem(lon, 360.0);
    let s = (lon / 30.0) as i64;
    let x = lon - s as f64 * 30.0;
    let mut d = x as i64;
    let mut m = ((x - d as f64) * 60.0) as i64;
    let mut sec = (x - d as f64 - m as f64 * 0.016666666666666666) * 3600.0;
    if 60.0 - sec < 1e-4 {
        sec = 0.0;
        m += 1;
        if m == 60 {
            m = 0;
            d += 1;
        }
    }
    if sec < 1e-4 {
        sec = 0.0;
    }
    (s, d, m, sec)
}

/// utils.deg_to_dms: degrees, minutes, seconds rounded to 0.01 with the carry.
pub fn deg_to_dms(deg: f64) -> (i64, i64, f64) {
    let deg = norm360(deg);
    let mut d = deg as i64;
    let r = (deg - d as f64) * 60.0;
    let mut m = r as i64;
    let mut s = crate::py::round((r - m as f64) * 60.0, 2);
    if s >= 60.0 {
        s = 0.0;
        m += 1;
    }
    if m >= 60 {
        m = 0;
        d = (d + 1).rem_euclid(360);
    }
    (d, m, s)
}

/// utils.angular_distance: the shorter arc, 0..180.
pub fn angular_distance(a: f64, b: f64) -> f64 {
    let sep = norm360(a - b).abs();
    if sep <= 180.0 { sep } else { 360.0 - sep }
}

/// utils.fold180: |a - b| folded to 0..180.
pub fn fold180(a: f64, b: f64) -> f64 {
    let d = rem((a - b).abs(), 360.0);
    if d > 180.0 { 360.0 - d } else { d }
}

/// utils.nakshatra_to_28: the 28-star wheel with Abhijit (the last quarter of Uttarashadha).
pub fn nakshatra_to_28(nak: i64, pada: i64) -> i64 {
    if nak > 20 || (nak == 20 && pada == 3) { nak + 1 } else { nak }
}

// ---------------------------------------------------------------------------------------------------------------------
// The default varga functions (natal_chart/vargas.py): BPHS 6.5-41; varga_charts (vargas.rs) holds every scheme
// ---------------------------------------------------------------------------------------------------------------------

fn sd(lon: f64) -> (i64, f64, f64) {
    let lon = norm360(lon);
    let sign = floordiv(lon, 30.0) as i64;
    (sign, lon - sign as f64 * 30.0, lon)
}

fn part(lon: f64, span: f64) -> i64 {
    floordiv(rem(lon, 30.0), span) as i64
}

pub fn varga_d1(lon: f64) -> i64 {
    sign_of(lon)
}

/// D-2: "parasara" (BPHS 6.5-6) or "us", the Uma-Shambhu hora (the default).
pub fn varga_d2(lon: f64, us: bool) -> i64 {
    let (sign, deg, _) = sd(lon);
    let is_odd = sign % 2 == 0;
    if us {
        return (((sign as f64 * 30.0 + if is_odd { deg } else { 30.0 - deg }) / 15.0) as i64).rem_euclid(12);
    }
    match (is_odd, deg < 15.0) {
        (true, true) | (false, false) => 4,
        _ => 3,
    }
}

pub fn varga_d3(lon: f64, somnath: bool) -> i64 {
    let (sign, deg, _) = sd(lon);
    let p = floordiv(deg, 10.0) as i64;
    if somnath {
        return (sign * 3 + p).rem_euclid(12);
    }
    (sign + p * 4).rem_euclid(12)
}

pub fn varga_d4(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    (sign + part(l, 7.5) * 3).rem_euclid(12)
}

pub fn varga_d5(lon: f64) -> i64 {
    let (sign, mut deg, _) = sd(lon);
    let is_odd = sign % 2 == 0;
    if !is_odd {
        deg = 30.0 - deg;
    }
    let p = if deg < 6.0 { 0 } else if deg <= 12.0 { 1 } else if deg <= 18.0 { 2 } else if deg <= 24.0 { 3 } else { 4 };
    if is_odd { [0, 10, 8, 2, 6][p] } else { [7, 9, 11, 5, 1][p] }
}

pub fn varga_d6(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    (if sign % 2 == 0 { 0 } else { 6 } + part(l, 5.0)).rem_euclid(12)
}

pub fn varga_d7(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    let start = if sign % 2 == 0 { sign } else { (sign + 6).rem_euclid(12) };
    (start + part(l, 30.0 / 7.0)).rem_euclid(12)
}

pub fn varga_d8(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    ([0, 8, 4][sign.rem_euclid(3) as usize] + part(l, 3.75)).rem_euclid(12)
}

pub fn varga_d9(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    ([0, 9, 6, 3][sign.rem_euclid(4) as usize] + part(l, 30.0 / 9.0)).rem_euclid(12)
}

pub fn varga_d10(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    let start = if sign % 2 == 0 { sign } else { (sign + 8).rem_euclid(12) };
    (start + part(l, 3.0)).rem_euclid(12)
}

pub fn varga_d11(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    ((12 - sign).rem_euclid(12) + part(l, 30.0 / 11.0)).rem_euclid(12)
}

pub fn varga_d12(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    (sign + part(l, 2.5)).rem_euclid(12)
}

pub fn varga_d16(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    ([0, 4, 8][sign.rem_euclid(3) as usize] + part(l, 30.0 / 16.0)).rem_euclid(12)
}

pub fn varga_d20(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    ([0, 8, 4][sign.rem_euclid(3) as usize] + part(l, 1.5)).rem_euclid(12)
}

pub fn varga_d24(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    (if sign % 2 == 0 { 4 } else { 3 } + part(l, 1.25)).rem_euclid(12)
}

pub fn varga_d27(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    ([0, 3, 6, 9][sign.rem_euclid(4) as usize] + part(l, 30.0 / 27.0)).rem_euclid(12)
}

pub fn varga_d30(lon: f64) -> i64 {
    let (sign, deg, _) = sd(lon);
    if sign % 2 == 0 {
        if deg < 5.0 { 0 } else if deg < 10.0 { 10 } else if deg < 18.0 { 8 } else if deg < 25.0 { 2 } else { 6 }
    } else if deg < 5.0 {
        1
    } else if deg < 12.0 {
        5
    } else if deg < 20.0 {
        11
    } else if deg < 25.0 {
        9
    } else {
        7
    }
}

pub fn varga_d40(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    (if sign % 2 == 0 { 0 } else { 6 } + part(l, 0.75)).rem_euclid(12)
}

pub fn varga_d45(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    ([0, 4, 8][sign.rem_euclid(3) as usize] + part(l, 40.0 / 60.0)).rem_euclid(12)
}

pub fn varga_d60(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    (sign + part(l, 0.5)).rem_euclid(12)
}

pub fn varga_d81(lon: f64) -> i64 {
    let lon = norm360(lon);
    let n = (lon * 0.3) as i64;
    let within = (lon - n as f64 * (10.0 / 3.0)) * 9.0;
    ((((n.rem_euclid(12)) as f64 * 30.0 + within) * 0.3) as i64).rem_euclid(12)
}

pub fn varga_d108(lon: f64, from_navamsa: bool) -> i64 {
    let (sign, _, l) = sd(lon);
    let start = if from_navamsa { varga_d9(l) } else { sign };
    (start + ((l - sign as f64 * 30.0) * 3.6) as i64).rem_euclid(12)
}

pub fn varga_d144(lon: f64) -> i64 {
    let (sign, _, l) = sd(lon);
    (varga_d12(l) + ((l - sign as f64 * 30.0) * 4.8) as i64).rem_euclid(12)
}

// ---------------------------------------------------------------------------------------------------------------------
// Arudhas (BPHS 29), chara karakas (BPHS 32), war and combustion
// ---------------------------------------------------------------------------------------------------------------------

/// The arudha of a house: as far from the lord as the lord from the house; in the house or its 7th, 10 signs on.
pub fn arudha_pada(house_sign: i64, lord_sign: i64) -> i64 {
    let dist = (lord_sign - house_sign).rem_euclid(12);
    let raw = (lord_sign + dist).rem_euclid(12);
    if raw == house_sign || raw == (house_sign + 6).rem_euclid(12) { (raw + 9).rem_euclid(12) } else { raw }
}

/// The graha arudha from one of its own signs (BPHS 29.6-7).
pub fn graha_arudha_from(planet_sign: i64, owned: i64) -> i64 {
    let dist = (owned - planet_sign).rem_euclid(12);
    let raw = (owned + dist).rem_euclid(12);
    if raw == planet_sign || raw == (planet_sign + 6).rem_euclid(12) { (raw + 9).rem_euclid(12) } else { raw }
}

/// The chara karaka slots AK, AmK, BK, MK, PiK, PK, GK, DK as point indices (1 Sun .. 8 Rahu, 0 none) by
/// CharaKarakaDefinition (0 eight with Rahu from the end of its sign, 1 seven, 2 seven with PiK the 5th and PK = MK,
/// 3 Parasara's mixed scheme).
pub fn chara_karaka_slots(rasi_lons: &[f64], signs: &[i64], definition: i64) -> Vec<usize> {
    let mut deg = vec![0.0];
    for p in 1..8 {
        deg.push(rasi_lons[p] - ((rasi_lons[p] / 30.0) as i64) as f64 * 30.0);
    }
    let rahu = 30.0 - (rasi_lons[8] - ((rasi_lons[8] / 30.0) as i64) as f64 * 30.0);
    let ranked = |points: std::ops::Range<usize>, value: &dyn Fn(usize) -> f64| -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for p in points {
            let k = out.iter().position(|&o| value(o) < value(p)).unwrap_or(out.len());
            out.insert(k, p);
        }
        out
    };
    let mut deg8 = deg.clone();
    deg8.push(rahu);
    if definition != 3 {
        if definition == 0 {
            return ranked(1..9, &|p| deg8[p]);
        }
        let k = ranked(1..8, &|p| deg[p]);
        let mut out = k[..4].to_vec();
        if definition == 1 {
            out.extend([0, k[4]]);
        } else {
            out.extend([k[4], k[3]]);
        }
        out.extend(&k[5..7]);
        return out;
    }
    let k = ranked(1..8, &|p| deg[p]);
    if !(0..6).any(|i| deg[k[i + 1]] as i64 == deg[k[i]] as i64) {
        let mut out = k[..5].to_vec();
        out.extend([k[3], k[5], k[6]]); // 7 karakas: PK = MK
        return out;
    }
    let mut k = ranked(1..9, &|p| deg8[p]);
    let sthira = [4, 3, crate::strength::stronger_for_sthira(2, 3, signs, rasi_lons),
                  crate::strength::stronger_for_sthira(1, 6, signs, rasi_lons), 7, 4, 6];
    for i in 0..6 {
        if deg8[k[i + 2]] as i64 == deg8[k[i + 1]] as i64 {
            let earlier = k[i + 1];
            k[i + 2] = earlier;
            k[i + 1] = sthira[i];
        }
    }
    k
}

/// The karaka names of the slots.
pub const KARAKA_SLOTS: [&str; 8] = ["AK", "AmK", "BK", "MK", "PiK", "PK", "GK", "DK"];

/// The planetary war of points 1 Sun .. 9 Ketu: (wins, loses), within 1 degree (SS 7.19).
pub fn planetary_war(rasi_lons: &[f64]) -> Vec<(usize, (bool, bool))> {
    (1..10)
        .map(|p| {
            let others: Vec<usize> = (1..10).filter(|&q| q != p).collect();
            let wins = others.iter().any(|&q| rem(rasi_lons[p] - rasi_lons[q], 360.0) <= 1.0);
            let loses = others.iter().any(|&q| rem(rasi_lons[q] - rasi_lons[p], 360.0) <= 1.0);
            (p, (wins, loses))
        })
        .collect()
}

/// Combustion by fixed orbs: Mars .. Saturn within 6 degrees of the Sun; by motion, Mercury not when retrograde and
/// Venus only when retrograde.
pub fn is_combust_by_orbs(p: usize, rasi_lons: &[f64], retrograde: &[bool], by_motion: bool) -> bool {
    if !(3..=7).contains(&p) {
        return false;
    }
    let c = rem(rasi_lons[p] - rasi_lons[1], 360.0) <= 6.0 || rem(rasi_lons[1] - rasi_lons[p], 360.0) <= 6.0;
    if by_motion && !retrograde.is_empty() {
        if p == 4 && retrograde[4] {
            return false;
        }
        if p == 6 && !retrograde[6] {
            return false;
        }
    }
    c
}

/// The Surya Siddhanta's combustion orbs (SS 9.6-9, the Moon 10.1): (direct, retrograde), by point.
pub fn classical_combustion(p: usize) -> Option<(f64, f64)> {
    Some(match p {
        2 => (12.0, 12.0),
        3 => (17.0, 17.0),
        4 => (14.0, 12.0),
        5 => (11.0, 11.0),
        6 => (10.0, 8.0),
        7 => (15.0, 15.0),
        _ => return None,
    })
}

/// Combustion by the classical orbs, or the fixed-orb rule.
pub fn is_combust(p: usize, rasi_lons: &[f64], retrograde: &[bool], by_motion: bool, classical: bool) -> bool {
    if !classical {
        return is_combust_by_orbs(p, rasi_lons, retrograde, by_motion);
    }
    let Some(orbs) = classical_combustion(p) else { return false };
    let orb = if p < retrograde.len() && retrograde[p] { orbs.1 } else { orbs.0 };
    (rem(rasi_lons[p] - rasi_lons[1] + 180.0, 360.0) - 180.0).abs() <= orb
}

// ---------------------------------------------------------------------------------------------------------------------
// Mrityu and Pushkara bhagas (docs/SOURCES.md section 4)
// ---------------------------------------------------------------------------------------------------------------------

/// The Mrityu bhaga table of Saravali, Jataka Parijata and Sarvartha Chintamani: Sun .. Ketu, then the lagna.
pub const MRITYU_BHAGA_PARASARA: [[f64; 12]; 10] = [
    [20.0, 9.0, 12.0, 6.0, 8.0, 24.0, 16.0, 17.0, 22.0, 2.0, 3.0, 23.0],
    [8.0, 25.0, 22.0, 22.0, 21.0, 1.0, 4.0, 23.0, 18.0, 20.0, 20.0, 10.0],
    [19.0, 28.0, 25.0, 23.0, 29.0, 28.0, 14.0, 21.0, 2.0, 15.0, 11.0, 6.0],
    [15.0, 14.0, 13.0, 12.0, 8.0, 18.0, 20.0, 10.0, 21.0, 22.0, 7.0, 5.0],
    [19.0, 29.0, 12.0, 27.0, 6.0, 4.0, 13.0, 10.0, 17.0, 11.0, 15.0, 28.0],
    [28.0, 15.0, 11.0, 17.0, 10.0, 13.0, 4.0, 6.0, 27.0, 12.0, 29.0, 19.0],
    [10.0, 4.0, 7.0, 9.0, 12.0, 16.0, 3.0, 18.0, 28.0, 14.0, 13.0, 15.0],
    [14.0, 13.0, 12.0, 11.0, 24.0, 23.0, 22.0, 21.0, 10.0, 20.0, 18.0, 8.0],
    [8.0, 18.0, 20.0, 10.0, 21.0, 22.0, 23.0, 24.0, 11.0, 12.0, 13.0, 14.0],
    [1.0, 9.0, 22.0, 22.0, 25.0, 2.0, 4.0, 23.0, 18.0, 20.0, 24.0, 10.0],
];
/// The second table's Moon row (PD 13.10).
pub const MRITYU_MOON_SARAVALI: [f64; 12] = [26.0, 12.0, 13.0, 25.0, 24.0, 11.0, 26.0, 14.0, 13.0, 25.0, 5.0, 12.0];
pub const MRITYU_BHAGA_MAANDI: [f64; 12] = [23.0, 24.0, 11.0, 12.0, 13.0, 14.0, 8.0, 18.0, 20.0, 10.0, 21.0, 22.0];
pub const MB_ROWS: [&str; 11] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu", "Maandi", "Lagna"];
pub const PUSHKARA_BHAGA_SCHEME1: [f64; 12] = [21.0, 14.0, 18.0, 8.0, 19.0, 9.0, 24.0, 11.0, 23.0, 14.0, 19.0, 9.0];
pub const PUSHKARA_BHAGA_SCHEME2: [f64; 12] = [21.0, 14.0, 24.0, 7.0, 21.0, 14.0, 24.0, 7.0, 21.0, 14.0, 24.0, 7.0];

/// The Mrityu bhaga row of `row` (a name of MB_ROWS; a house cusp uses "Lagna"), the second Moon list with `saravali`.
pub fn mrityu_row(row: &str, saravali: bool) -> [f64; 12] {
    match row {
        "Maandi" => MRITYU_BHAGA_MAANDI,
        "Moon" if saravali => MRITYU_MOON_SARAVALI,
        _ => {
            let i = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"].iter().position(|r| *r == row).unwrap_or(9);
            MRITYU_BHAGA_PARASARA[i]
        }
    }
}

/// (distance from the Mrityu bhaga's centre, within 0.5 degree of it); a table degree N centred at N - 0.5 (location 2, the
/// default), N + 0.5 (0) or N (1).
pub fn mrityu_bhaga_distance(row: &str, lon: f64, saravali: bool, location: i64) -> (f64, bool) {
    let sign = sign_of(lon);
    let centre = mrityu_row(row, saravali)[sign as usize] + match location {
        0 => 0.5,
        1 => 0.0,
        _ => -0.5,
    };
    let mut d = rem(lon - (sign as f64 * 30.0 + centre), 360.0);
    if d > 180.0 {
        d = 360.0 - d;
    }
    (d, d <= 0.5)
}

/// (in a pushkaramsa, the navamsa's sign): fire signs' 7th and 9th navamsas, earth's and air's 3rd and 5th / 6th and 8th
/// (Pisces, Taurus), water's 1st and 3rd.
pub fn is_in_pushkaramsha(longitude: f64) -> (bool, i64) {
    let lon = norm360(longitude);
    let sign = floordiv(lon, 30.0) as i64;
    let nav = floordiv(rem(lon, 30.0), 30.0 / 9.0) as i64;
    let element = sign.rem_euclid(4);
    let actual = ([0, 9, 6, 3][element as usize] + nav).rem_euclid(12);
    let good: [[i64; 2]; 4] = [[6, 8], [11, 1], [11, 1], [3, 5]];
    (good[element as usize].contains(&actual), actual)
}

/// (in pushkaramsa, in pushkara bhaga, distance from the bhaga's centre): JP 1.58's table (C. S. Patel's with `raman`),
/// its degree N centred at N - 0.5, within 0.5 degree.
pub fn pushkara_position(lon: f64, raman: bool) -> (bool, bool, f64) {
    let sign = sign_of(lon);
    let centre = (if raman { PUSHKARA_BHAGA_SCHEME2 } else { PUSHKARA_BHAGA_SCHEME1 })[sign as usize] - 0.5;
    let mut d = rem(lon - (sign as f64 * 30.0 + centre), 360.0);
    if d > 180.0 {
        d = 360.0 - d;
    }
    (is_in_pushkaramsha(lon).0, d <= 0.5, d)
}

/// The Uma-Shambhu sign transposition of the drekkana.
pub const UMA_SHAMBHU_SIGN_MAP: [i64; 12] = [0, 1, 2, 5, 4, 3, 6, 7, 8, 11, 10, 9];

/// (drekkana sign, decanate 1..3, its lord) under parasara, parivritti, somanatha, jagannatha or uma_shambhu.
pub fn drekkana(longitude: f64, method: &str) -> (i64, i64, &'static str) {
    let lon = norm360(longitude);
    let sign = floordiv(lon, 30.0) as i64;
    let dec = floordiv(rem(lon, 30.0), 10.0) as i64;
    let d3 = match method.to_lowercase().as_str() {
        "parivritti" | "parivritti_traya" | "cyclic" => (sign * 3 + dec).rem_euclid(12),
        "somanatha" | "somnath" => {
            if sign % 2 == 0 { (sign + dec * 4).rem_euclid(12) } else { (11 - (sign + dec * 4).rem_euclid(12)).rem_euclid(12) }
        }
        "jagannatha" | "jagannath" => {
            let start = match sign.rem_euclid(3) {
                0 => sign,
                1 => (sign + 8).rem_euclid(12),
                _ => (sign + 4).rem_euclid(12),
            };
            (start + dec * 4).rem_euclid(12)
        }
        "uma_shambhu" | "uma_sambu" => UMA_SHAMBHU_SIGN_MAP[(sign + dec * 4).rem_euclid(12) as usize],
        _ => (sign + dec * 4).rem_euclid(12),
    };
    (d3, dec + 1, RASI_LORDS[d3 as usize])
}

/// Marana karaka sthana houses: Sun 12, Moon 8, Mars 7, Mercury 7, Jupiter 3, Venus 6, Saturn 1, Rahu 9 (Sanjay Rath).
pub const MKS_HOUSES: [(&str, i64); 8] =
    [("Sun", 12), ("Moon", 8), ("Mars", 7), ("Mercury", 7), ("Jupiter", 3), ("Venus", 6), ("Saturn", 1), ("Rahu", 9)];
