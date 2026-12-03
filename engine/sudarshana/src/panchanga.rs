//! A civil day's panchanga (core_logic/daily_panchanga.py; docs/SOURCES.md section 8, the elements SS 2.64-69) and the
//! tables of core_logic/panchanga.py it and the Muhurta tab read.
//!
//! * the day runs from sunrise (+ 0.01 hour) for one day; each element's end times inside it are found with the
//!   searches (search.rs): the tithi (Moon - Sun reaching the next 12 deg), nakshatra (Moon, 13 deg 20'), yoga (Moon +
//!   Sun, 13 deg 20'), karana (Moon - Sun, 6 deg; up to three) and the Moon's sign; after an end the next one is
//!   searched from 0.1 day later;
//! * Rahu kala, Gulika kala and Yamaganda: an eighth of the daytime by the weekday tables (Kalaprakasika ch. 33);
//! * varjya ([`tyajya_time`]) of the nakshatra running at the day's start and of the next, kept when it overlaps the
//!   day, and the durmuhurtas ([`DURMUHURTA_PARTS`]);
//! * moonrise and moonset by the ecliptic (the Moon's semi-diameter, search::ecliptic_rise_set);
//! * the 24 horas (sunrise to sunrise / 24, lords (weekday - 2 i) mod 7 + 1: BPHS 27.13, Kalaprakasika ch. 33) and the 16
//!   parts of day and night (eighths of each, BPHS 3.66-69).
//!
//! Times are UT Julian days.

use crate::ephemeris::sun::shifted_day;
use crate::ephemeris::{sunrise_sunset, Birth, Config};
use crate::error::Result;
use crate::py;
use crate::search::{self as S, Mode};

pub const TITHI_NAMES: [&str; 30] = [
    "Pratipada", "Dvitiya", "Tritiya", "Chaturthi", "Panchami", "Shasthi", "Saptami", "Ashtami", "Navami", "Dashami", "Ekadashi",
    "Dvadashi", "Trayodashi", "Chaturdashi", "Purnima", "Pratipada", "Dvitiya", "Tritiya", "Chaturthi", "Panchami", "Shasthi", "Saptami",
    "Ashtami", "Navami", "Dashami", "Ekadashi", "Dvadashi", "Trayodashi", "Chaturdashi", "Amavasya",
];

pub const NAKSHATRA_NAMES: [&str; 27] = [
    "Ashwini", "Bharani", "Krittika", "Rohini", "Mrigashira", "Ardra", "Punarvasu", "Pushya", "Ashlesha", "Magha", "Purva Phalguni",
    "Uttara Phalguni", "Hasta", "Chitra", "Swati", "Vishakha", "Anuradha", "Jyeshtha", "Moola", "Purva Ashadha", "Uttara Ashadha",
    "Shravana", "Dhanishta", "Shatabhisha", "Purva Bhadrapada", "Uttara Bhadrapada", "Revati",
];

/// The 27 nitya yogas and whether each is auspicious.
pub const NITYA_YOGA_NAMES: [(&str, bool); 27] = [
    ("Vishkambha", false), ("Priti", true), ("Ayushman", true), ("Saubhagya", true), ("Shobhana", true), ("Atiganda", false),
    ("Sukarma", true), ("Dhriti", true), ("Shoola", false), ("Ganda", false), ("Vriddhi", true), ("Dhruva", true), ("Vyaghata", false),
    ("Harshana", true), ("Vajra", false), ("Siddhi", true), ("Vyatipata", false), ("Variyan", true), ("Parigha", false), ("Shiva", true),
    ("Siddha", true), ("Sadhya", true), ("Shubha", true), ("Shukla", true), ("Brahma", true), ("Indra", true), ("Vaidhriti", false),
];

const CHARA_KARANAS: [&str; 7] = ["Bava", "Balava", "Kaulava", "Taitila", "Gara", "Vanija", "Vishti (Bhadra)"];

/// panchanga.compute_karana's name for an elongation (Moon - Sun): the four fixed karanas and the seven that repeat.
pub fn karana_of(sun_lon: f64, moon_lon: f64) -> &'static str {
    let elongation = py::norm360(moon_lon - sun_lon);
    match py::floordiv(elongation, 6.0) as i64 {
        0 => "Kintughna",
        57 => "Shakuni",
        58 => "Chatushpada",
        59 => "Naga",
        k => CHARA_KARANAS[(k - 1).rem_euclid(7) as usize],
    }
}

/// The 1-based eighth of the daytime for each weekday (0 = Sunday).
pub const RAHU_KALAM_PARTS: [i64; 7] = [8, 2, 7, 5, 6, 4, 3];
pub const YAMA_GHANTAM_PARTS: [i64; 7] = [5, 4, 3, 2, 1, 7, 6];
pub const GULIKA_KALAM_PARTS: [i64; 7] = [7, 6, 5, 4, 3, 2, 1];

/// The durmuhurtas: 1-based fifteenths of the daytime for each weekday (no verse checked: PM 2.21's notes name the 15 day
/// muhurtas but not a weekday list; common lists give Wednesday the 5th and Thursday the 6th and 13th).
pub const DURMUHURTA_PARTS: [&[i64]; 7] = [&[14], &[8, 12], &[4, 11], &[8], &[12, 13], &[4, 9], &[1, 2]];

/// Tyajya (varjyam): starts this many ghatis (of 60 in the nakshatra's span) into each nakshatra and lasts 4 of them
/// (the app's table; panchanga.py notes where it differs from the texts').
const TYAJYA_GHATIS: [f64; 27] = [50.0, 4.0, 30.0, 40.0, 14.0, 21.0, 30.0, 20.0, 32.0, 30.0, 20.0, 1.0, 21.0, 20.0, 14.0, 14.0, 10.0, 14.0, 20.0,
                                  20.0, 20.0, 10.0, 10.0, 18.0, 16.0, 30.0, 30.0];

/// Tyajya time of nakshatra `nak` (0 = Aswini) running from `nak_start` to `nak_end`.
pub fn tyajya_time(nak: usize, nak_start: f64, nak_end: f64) -> (f64, f64) {
    let span = nak_end - nak_start;
    let start = TYAJYA_GHATIS[nak] * span * 0.016666666666666666 + nak_start;
    (start, span * 0.06666666666666667 + start)
}

/// The Gowri panchangam of the Tamil almanacs (a regional practice; no verse checked), by weekday.
pub const GOWRI_DAY_ORDER: [[&str; 8]; 7] = [
    ["Uthama", "Amrutha", "Roga", "Labha", "Shubha", "Visha", "Chora", "Bhaya"],
    ["Amrutha", "Roga", "Labha", "Shubha", "Visha", "Chora", "Bhaya", "Uthama"],
    ["Roga", "Labha", "Shubha", "Visha", "Chora", "Bhaya", "Uthama", "Amrutha"],
    ["Labha", "Shubha", "Visha", "Chora", "Bhaya", "Uthama", "Amrutha", "Roga"],
    ["Shubha", "Visha", "Chora", "Bhaya", "Uthama", "Amrutha", "Roga", "Labha"],
    ["Visha", "Chora", "Bhaya", "Uthama", "Amrutha", "Roga", "Labha", "Shubha"],
    ["Chora", "Bhaya", "Uthama", "Amrutha", "Roga", "Labha", "Shubha", "Visha"],
];
pub const GOWRI_NIGHT_ORDER: [[&str; 8]; 7] = [
    ["Shubha", "Amrutha", "Roga", "Bhaya", "Chora", "Uthama", "Labha", "Visha"],
    ["Amrutha", "Roga", "Bhaya", "Chora", "Uthama", "Labha", "Visha", "Shubha"],
    ["Roga", "Bhaya", "Chora", "Uthama", "Labha", "Visha", "Shubha", "Amrutha"],
    ["Bhaya", "Chora", "Uthama", "Labha", "Visha", "Shubha", "Amrutha", "Roga"],
    ["Chora", "Uthama", "Labha", "Visha", "Shubha", "Amrutha", "Roga", "Bhaya"],
    ["Uthama", "Labha", "Visha", "Shubha", "Amrutha", "Roga", "Bhaya", "Chora"],
    ["Labha", "Visha", "Shubha", "Amrutha", "Roga", "Bhaya", "Chora", "Uthama"],
];

/// Whether a Gowri period is auspicious.
pub fn gowri_good(name: &str) -> bool {
    matches!(name, "Uthama" | "Amrutha" | "Labha" | "Shubha")
}

/// The day choghadiyas by weekday (miscellany.CHOGHADIYA_ORDER_DAY).
pub const CHOGHADIYA_ORDER_DAY: [[&str; 7]; 7] = [
    ["Udvega", "Chara", "Labha", "Amrita", "Kala", "Shubha", "Roga"],
    ["Amrita", "Kala", "Shubha", "Roga", "Udvega", "Chara", "Labha"],
    ["Roga", "Udvega", "Chara", "Labha", "Amrita", "Kala", "Shubha"],
    ["Labha", "Amrita", "Kala", "Shubha", "Roga", "Udvega", "Chara"],
    ["Shubha", "Roga", "Udvega", "Chara", "Labha", "Amrita", "Kala"],
    ["Chara", "Labha", "Amrita", "Kala", "Shubha", "Roga", "Udvega"],
    ["Kala", "Shubha", "Roga", "Udvega", "Chara", "Labha", "Amrita"],
];

/// Whether a choghadiya is good (miscellany.CHOGHADIYA_QUALITY).
pub fn choghadiya_good(name: &str) -> bool {
    matches!(name, "Amrita" | "Shubha" | "Labha" | "Chara")
}

/// A nakshatra, 13 deg 20' (SS 2.64).
const NAK: f64 = 13.333333333333334;
/// Days after an element's end to search for the next.
const STEP_AFTER_END: f64 = 0.1;

/// A civil day's panchanga (daily_panchanga.civil_day_panchanga's dict).
#[derive(Debug, Clone)]
pub struct CivilDay {
    pub start: f64,
    pub weekday: i64,
    pub sunrise: f64,
    pub sunset: f64,
    pub tithi: i64,
    pub tithi_ends: Vec<(i64, f64)>,
    pub nakshatra: i64,
    pub nakshatra_ends: Vec<(i64, f64)>,
    pub yoga: i64,
    pub yoga_ends: Vec<(i64, f64)>,
    pub karana: i64,
    pub karana_ends: Vec<(i64, f64)>,
    pub moon_sign: i64,
    pub moon_sign_ends: Vec<(i64, f64)>,
    pub rahu_kala: (f64, f64),
    pub gulika_kala: (f64, f64),
    pub yamaganda: (f64, f64),
    pub varjya: Vec<(f64, f64)>,
    pub durmuhurta: Vec<(f64, f64)>,
    pub moonrise: f64,
    pub moonset: f64,
    /// (lord 1 Sun .. 7 Saturn, from, to)
    pub horas: Vec<(i64, f64, f64)>,
    pub day_parts: Vec<(i64, f64, f64)>,
}

/// (index, end) of each element ending in [start, start + 1): `value(t)` is the element's index at `t`, `target_of(i)` the
/// longitude where element `i` ends, `find(t, target)` the search.
fn ends(start: f64, value: &dyn Fn(f64) -> Result<i64>, target_of: &dyn Fn(i64) -> f64, find: &dyn Fn(f64, f64) -> Result<f64>,
        limit: usize) -> Result<Vec<(i64, f64)>> {
    let mut out = Vec::new();
    let mut t = start;
    for _ in 0..limit {
        let i = value(t)?;
        let end = find(t, target_of(i))?;
        if !(start <= end && end < start + 1.0) {
            break;
        }
        out.push((i, end));
        t = end + STEP_AFTER_END;
    }
    Ok(out)
}

/// The panchanga of a civil day at the place of `birth` as the Panchanga tab computes it.
pub fn civil_day_panchanga(birth: &Birth, year: i32, month: i32, day: i32, cfg: &Config) -> Result<CivilDay> {
    let place = Birth { year, month, day, hour_local: 12.0, ..birth.clone() };
    let sun = sunrise_sunset(&mut swisseph::lock(), &place, cfg)?;
    let start = sun.sunrise_jd + 0.01 / 24.0;
    let moon = S::body_longitude(2, cfg, Some(&place))?;
    let sunl = S::body_longitude(1, cfg, Some(&place))?;
    let elong = |t: f64| -> Result<f64> {
        let (m, s) = moon.with(&sunl, t)?;
        Ok(py::rem(m - s, 360.0))
    };
    let event = |t: f64, target: f64, b: Option<usize>, mode: Mode| S::longitude_event(t, 2, target, b, mode, false, cfg, Some(&place), None);
    let diff_event = |t: f64, target: f64| event(t, py::rem(target, 360.0), Some(1), Mode::Diff);
    let moon_event = |t: f64, x: f64| event(t, py::rem(x, 360.0), None, Mode::Diff);
    let tithis = ends(start, &|t| Ok((elong(t)? / 12.0) as i64), &|i| (i + 1) as f64 * 12.0, &diff_event, 2)?;
    let naks = ends(start, &|t| Ok((moon.at(t)? / NAK) as i64), &|i| (i + 1) as f64 * NAK, &moon_event, 2)?;
    let yoga_of = |t: f64| -> Result<i64> {
        let (m, s) = moon.with(&sunl, t)?;
        Ok((py::rem(m + s, 360.0) / NAK) as i64)
    };
    let yogas = ends(start, &yoga_of, &|i| (i + 1) as f64 * NAK, &|t, x| event(t, py::rem(x, 360.0), Some(1), Mode::Sum), 2)?;
    let karanas = ends(start, &|t| Ok((elong(t)? / 6.0) as i64), &|i| (i + 1) as f64 * 6.0, &diff_event, 3)?;
    let moon_sign = ends(start, &|t| Ok((moon.at(t)? / 30.0) as i64), &|i| (i + 1) as f64 * 30.0, &moon_event, 1)?;
    let weekday = ((start + 0.5 + birth.tz_east_hours / 24.0) as i64 + 1).rem_euclid(7); // 0 = Sunday
    let (rise, set) = (sun.sunrise_jd, sun.sunset_jd);
    let eighth = (set - rise) * 0.125;
    let part = |k: i64| (rise + (k - 1) as f64 * eighth, rise + k as f64 * eighth);
    // varjya of the nakshatra at the day's start and of the next one
    let mut varjya = Vec::new();
    let mut t = start;
    let mut nak_start = S::longitude_event(start, 2, (moon.at(start)? / NAK) as i64 as f64 * NAK, None, Mode::Diff, true, cfg, Some(&place), None)?;
    for _ in 0..2 {
        let n = (moon.at(t)? / NAK) as i64;
        let nak_end = moon_event(t, (n + 1) as f64 * NAK)?;
        let (a, b) = tyajya_time(n as usize, nak_start, nak_end);
        if start <= b && a <= start + 1.0 {
            varjya.push((a, b));
        }
        nak_start = nak_end;
        t = nak_end + STEP_AFTER_END;
    }
    let muhurta = (set - rise) / 15.0;
    let wd = weekday as usize;
    let durmuhurta = DURMUHURTA_PARTS[wd].iter().map(|&k| (rise + (k - 1) as f64 * muhurta, rise + k as f64 * muhurta)).collect();
    let (moonrise, moonset) = S::ecliptic_rise_set(start, 2, &place, cfg.sunrise_definition, false, cfg)?;
    let next = sunrise_sunset(&mut swisseph::lock(), &shifted_day(&place, 1), cfg)?.sunrise_jd;
    let hora = (next - rise) / 24.0;
    let horas = (0..24).map(|i| ((weekday - 2 * i + 49).rem_euclid(7) + 1, rise + i as f64 * hora, rise + (i + 1) as f64 * hora)).collect();
    let night8 = (next - set) * 0.125;
    let mut day_parts: Vec<(i64, f64, f64)> = (0..8).map(|i| ((weekday + 5 * i).rem_euclid(7), rise + i as f64 * eighth, rise + (i + 1) as f64 * eighth)).collect();
    day_parts.extend((8..16).map(|i| ((weekday + 4 * i - 28).rem_euclid(7), set + (i - 8) as f64 * night8, set + (i - 7) as f64 * night8)));
    let (m0, s0) = moon.with(&sunl, start)?;
    Ok(CivilDay {
        start, weekday, sunrise: rise, sunset: set,
        tithi: (py::rem(m0 - s0, 360.0) / 12.0) as i64, tithi_ends: tithis,
        nakshatra: (m0 / NAK) as i64, nakshatra_ends: naks,
        yoga: (py::rem(m0 + s0, 360.0) / NAK) as i64, yoga_ends: yogas,
        karana: (py::rem(m0 - s0, 360.0) / 6.0) as i64, karana_ends: karanas,
        moon_sign: (m0 / 30.0) as i64, moon_sign_ends: moon_sign,
        rahu_kala: part(RAHU_KALAM_PARTS[wd]), gulika_kala: part(GULIKA_KALAM_PARTS[wd]), yamaganda: part(YAMA_GHANTAM_PARTS[wd]),
        varjya, durmuhurta, moonrise, moonset, horas, day_parts,
    })
}
