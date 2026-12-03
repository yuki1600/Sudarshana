//! The Muhurta tab (server/muhurta.py): a civil day's panchang and daily muhurtas (sunrise to next sunrise), as
//! Drikpanchang lists them (POST /api/muhurta/day), and the search for good times for an event over a month (Panchang
//! Shuddhi, data/muhurta_rules.json: POST /api/muhurta/find, GET /api/muhurta/events). The lunar months and eras are
//! server/calendars.py's.

use std::collections::BTreeSet;

use serde_json::{json, Map, Value};

use super::{body, ctx, found, Request};
use crate::ephemeris::{jd_to_calendar, lagna_at, Birth, Config};
use crate::error::{Error, Result};
use crate::panchanga::{self as P, CivilDay};
use crate::py;
use crate::search as S;

const NAK: f64 = 360.0 / 27.0;
const MINUTE: f64 = 1.0 / 1440.0;
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const SIGN_NAMES: [&str; 12] = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius",
                                "Pisces"];
const HORA_LORDS: [&str; 8] = ["", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
/// Shubha Hora
const HORA_GOOD: [&str; 4] = ["Jupiter", "Venus", "Mercury", "Moon"];
const NIGHT_CHOGHADIYA: [[&str; 7]; 7] = [
    ["Shubha", "Amrita", "Chara", "Roga", "Kala", "Labha", "Udvega"],
    ["Chara", "Roga", "Kala", "Labha", "Udvega", "Shubha", "Amrita"],
    ["Kala", "Labha", "Udvega", "Shubha", "Amrita", "Chara", "Roga"],
    ["Udvega", "Shubha", "Amrita", "Chara", "Roga", "Kala", "Labha"],
    ["Amrita", "Chara", "Roga", "Kala", "Labha", "Udvega", "Shubha"],
    ["Roga", "Kala", "Labha", "Udvega", "Shubha", "Amrita", "Chara"],
    ["Labha", "Udvega", "Shubha", "Amrita", "Chara", "Roga", "Kala"],
];
/// Auspicious yogas: the nakshatras that make them on each weekday (0 = Sunday); nakshatra 0 = Ashwini
const SARVARTHA_SIDDHI: [&[i64]; 7] = [&[0, 7, 11, 12, 18, 20, 25], &[3, 4, 7, 16, 21], &[0, 2, 8, 25], &[2, 3, 4, 12, 16], &[0, 6, 7, 16, 26],
                                       &[0, 6, 16, 21, 26], &[3, 14, 21]];
const AMRIT_SIDDHI: [i64; 7] = [12, 4, 0, 16, 7, 26, 21];
/// the Moon's nakshatra counted from the Sun's (the Sun's is 1)
const RAVI_YOGA_COUNTS: [i64; 6] = [4, 6, 9, 10, 13, 20];
const GANDA_MOOLA: [i64; 6] = [0, 8, 9, 17, 18, 26];
/// the Moon in Kumbha or Meena
const PANCHAKA_SIGNS: [i64; 2] = [10, 11];
/// the spans every event avoids; Ganda Moola and Panchak only lower a score, or are cut where a rule asks
const HARD_AVOID: [&str; 6] = ["Rahu Kalam", "Yamaganda", "Gulika Kalam", "Dur Muhurta", "Varjyam", "Bhadra (Vishti)"];
/// Vyatipata and Vaidhriti
const BAD_YOGAS: [i64; 2] = [16, 26];
const TARAS: [&str; 9] = ["Janma", "Sampat", "Vipat", "Kshema", "Pratyak", "Sadhana", "Naidhana", "Mitra", "Parama Mitra"];
const BAD_TARAS: [i64; 3] = [2, 4, 6];
/// houses of the transit Moon from the natal Moon
const GOOD_CHANDRA: [i64; 6] = [1, 3, 6, 7, 10, 11];
/// sign % 3
const LAGNA_TYPES: [&str; 3] = ["movable", "fixed", "dual"];
/// Drikpanchang drops muhurtas shorter than 5 minutes
const MIN_WINDOW: f64 = 5.0 * MINUTE;

const LUNAR_MONTHS: [&str; 12] = ["Chaitra", "Vaishakha", "Jyeshtha", "Ashadha", "Shravana", "Bhadrapada", "Ashwina", "Kartika", "Margashirsha",
                                  "Pausha", "Magha", "Phalguna"];
const RASI_NAMES_SA: [&str; 12] = ["Mesha", "Vrishabha", "Mithuna", "Karka", "Simha", "Kanya", "Tula", "Vrischika", "Dhanus", "Makara", "Kumbha",
                                   "Meena"];

fn iso(jd: f64, tz: f64) -> String {
    let (mut y, mut m, mut d, h) = jd_to_calendar(jd + tz / 24.0, true);
    let mut s = (h * 3600.0).round_ties_even() as i64;
    if s >= 86400 {
        // rounding up to midnight: the next day, as a clock would read it
        s -= 86400;
        (y, m, d, _) = jd_to_calendar(jd + tz / 24.0 + 1.0, true);
    }
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

/// A span: an index or name, from, and to (None: past the day).
type Seg = (i64, f64, Option<f64>);

/// [(index, from, to)] across a day from the (index, end) pairs the day's panchanga gives; the last runs on past the day.
fn segments(first: i64, ends: &[(i64, f64)], count: i64, start: f64) -> Vec<Seg> {
    let mut out = Vec::new();
    let (mut t, mut nxt) = (start, first);
    for &(idx, end) in ends {
        out.push((idx, t, Some(end)));
        t = end;
        nxt = (idx + 1).rem_euclid(count);
    }
    out.push((nxt, t, None));
    out
}

fn max(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

fn min(a: f64, b: f64) -> f64 {
    if b < a {
        b
    } else {
        a
    }
}

fn sort_ranges(v: &mut [(f64, f64)]) {
    v.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)));
}

/// The overlaps of two lists of (start, end) ranges.
fn intersect(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for &(s1, e1) in a {
        for &(s2, e2) in b {
            let (s, e) = (max(s1, s2), min(e1, e2));
            if s < e {
                out.push((s, e));
            }
        }
    }
    sort_ranges(&mut out);
    out
}

/// The ranges of `a` with every range of `cuts` taken out.
fn subtract(a: &[(f64, f64)], cuts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = a.to_vec();
    for &(cs, ce) in cuts {
        let mut nxt = Vec::new();
        for &(s, e) in &out {
            if ce <= s || cs >= e {
                nxt.push((s, e));
                continue;
            }
            if s < cs {
                nxt.push((s, cs));
            }
            if ce < e {
                nxt.push((ce, e));
            }
        }
        out = nxt;
    }
    sort_ranges(&mut out);
    out
}

fn slots(start: f64, stop: f64, names: &[&'static str]) -> Vec<(&'static str, f64, f64)> {
    let step = (stop - start) / 8.0;
    (0..8).map(|i| (names[i % names.len()], start + i as f64 * step, start + (i + 1) as f64 * step)).collect()
}

/// [(sign, from, to)] of the rising sign through [start, stop]: a 5-minute scan, each change narrowed by bisection.
fn lagna_table(place: &Birth, cfg: &Config, start: f64, stop: f64) -> Result<Vec<(i64, f64, f64)>> {
    let sign = |t: f64| -> Result<i64> { Ok((py::floordiv(lagna_at(&mut swisseph::lock(), t, place, cfg)?, 30.0) as i64).rem_euclid(12)) };
    let mut rows = Vec::new();
    let (mut t, mut cur, mut since) = (start, sign(start)?, start);
    while t < stop {
        let n = min(t + 5.0 * MINUTE, stop);
        let s = sign(n)?;
        if s != cur {
            let (mut lo, mut hi) = (t, n);
            for _ in 0..14 {
                let mid = (lo + hi) / 2.0;
                if sign(mid)? == cur {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            rows.push((cur, since, hi));
            since = hi;
            cur = s;
        }
        t = n;
    }
    rows.push((cur, since, stop));
    Ok(rows)
}

fn karana_name(i: i64) -> &'static str {
    P::karana_of(0.0, i as f64 * 6.0 + 0.1)
}

fn tithi_name(i: i64) -> String {
    format!("{} {}", if i < 15 { "Shukla" } else { "Krishna" }, P::TITHI_NAMES[i as usize])
}

/// calendars.eras: the years of the lunar eras for a Gregorian date in Amanta month `m` (0 = Chaitra). Chaitradi Vikram
/// and Shaka turn at Chaitra Shukla 1, the Gujarati Vikram at Kartika Shukla 1.
fn eras(g_year: i64, g_month: i64, m: i64) -> (i64, i64, i64) {
    // Pausha..Phalguna (and a Margashirsha running into January) fall in the next Gregorian year of the era
    let vikram = g_year + if (m >= 9 && g_month <= 5) || (m == 8 && g_month <= 2) { 56 } else { 57 };
    let gujarati = g_year + if m >= 7 && g_month >= 6 { 57 } else { 56 };
    (vikram, vikram - 135, gujarati)
}

/// calendars.lunar_month: the lunar month of the day that begins at `sunrise_jd` (`tithi`: 0..29 then). A month holding
/// no Sankranti is Adhika and takes the name of the next; one holding two is named by the first and the second is
/// Kshaya, lost from the year.
pub(crate) fn lunar_month(sunrise_jd: f64, tithi: i64, cfg: &Config, g_year: i64, g_month: i64) -> Result<Map<String, Value>> {
    let sun = S::body_longitude(1, cfg, None)?;
    let start = S::lunar_month(sunrise_jd, true, 2, cfg)?;
    let end = S::lunar_month(sunrise_jd, false, 2, cfg)?;
    let (s0, s1) = (py::floordiv(sun.at(start)?, 30.0) as i64, py::floordiv(sun.at(end)?, 30.0) as i64);
    let m = (s0 + 1).rem_euclid(12);
    let adhika = s0 == s1;
    let kshaya = if (s1 - s0).rem_euclid(12) == 2 { LUNAR_MONTHS[(s0 + 2).rem_euclid(12) as usize] } else { "" };
    let krishna = tithi >= 15;
    // Purnimanta: the dark half takes the next Amanta month's name (an Adhika month keeps its own, a Kshaya month skips
    // the lost one)
    let p = if krishna { (s1 + 1).rem_euclid(12) } else { m };
    // Sauramana: the solar month is the Sun's sidereal sign at sunrise
    let sign = py::floordiv(sun.at(sunrise_jd)?, 30.0) as i64;
    let (vikram, shaka, gujarati) = eras(g_year, g_month, m);
    let mut out = Map::new();
    out.insert("amanta".into(), json!(LUNAR_MONTHS[m as usize]));
    out.insert("purnimanta".into(), json!(LUNAR_MONTHS[p as usize]));
    out.insert("saura".into(), json!(RASI_NAMES_SA[sign.rem_euclid(12) as usize]));
    out.insert("adhika".into(), json!(adhika));
    out.insert("kshaya".into(), json!(kshaya));
    out.insert("paksha".into(), json!(if krishna { "Krishna" } else { "Shukla" }));
    out.insert("start_jd".into(), json!(start));
    out.insert("end_jd".into(), json!(end));
    out.insert("vikram".into(), json!(vikram));
    out.insert("shaka".into(), json!(shaka));
    out.insert("gujarati".into(), json!(gujarati));
    Ok(out)
}

/// The day at a place (its date) as Julian days: the panchang limbs, the spans to avoid and to prefer, and the slots of
/// each daily muhurta system (muhurta._raw).
struct Day {
    d: CivilDay,
    rise: f64,
    set: f64,
    stop: f64,
    wd: usize,
    tithis: Vec<Seg>,
    naks: Vec<Seg>,
    yogas: Vec<Seg>,
    karanas: Vec<Seg>,
    moon_signs: Vec<Seg>,
    auspicious: Vec<(&'static str, f64, f64)>,
    avoid: Vec<(&'static str, f64, f64)>,
    cho_day: Vec<(&'static str, f64, f64)>,
    cho_night: Vec<(&'static str, f64, f64)>,
    gowri: Vec<(&'static str, f64, f64)>,
    horas: Vec<(&'static str, f64, f64)>,
    month: Map<String, Value>,
}

impl Day {
    /// The rows with the last one's open end at the next sunrise.
    fn upto(&self, rows: &[Seg]) -> Vec<(i64, f64, f64)> {
        rows.iter().map(|&(i, a, b)| (i, a, b.unwrap_or(self.stop))).collect()
    }
}

fn day_of(place: &Birth, cfg: &Config) -> Result<Day> {
    let d = P::civil_day_panchanga(place, place.year, place.month, place.day, cfg)?;
    let (rise, set, start, wd) = (d.sunrise, d.sunset, d.start, d.weekday as usize);
    let stop = d.horas.last().expect("24 horas").2; // the next sunrise
    let tithis = segments(d.tithi, &d.tithi_ends, 30, start);
    let naks = segments(d.nakshatra, &d.nakshatra_ends, 27, start);
    let yogas = segments(d.yoga, &d.yoga_ends, 27, start);
    let karanas = segments(d.karana, &d.karana_ends, 60, start);
    let moon_signs = segments(d.moon_sign, &d.moon_sign_ends, 12, start);
    let upto = |rows: &[Seg]| -> Vec<(i64, f64, f64)> { rows.iter().map(|&(i, a, b)| (i, a, b.unwrap_or(stop))).collect() };
    let spans = |rows: &[Seg], pick: &dyn Fn(i64) -> bool, name: &'static str| -> Vec<(&'static str, f64, f64)> {
        upto(rows).into_iter().filter(|&(i, _, _)| pick(i)).map(|(_, a, b)| (name, a, b)).collect()
    };
    let sun_nak = py::floordiv(S::body_longitude(1, cfg, Some(place))?.at(start)?, NAK) as i64;
    let muhurta = (set - rise) / 15.0;
    let mut auspicious = Vec::new();
    if wd != 3 {
        auspicious.push(("Abhijit Muhurta", rise + 7.0 * muhurta, rise + 8.0 * muhurta));
    }
    auspicious.push(("Brahma Muhurta", rise - 96.0 * MINUTE, rise - 48.0 * MINUTE));
    auspicious.extend(spans(&naks, &|i| SARVARTHA_SIDDHI[wd].contains(&i), "Sarvartha Siddhi"));
    auspicious.extend(spans(&naks, &|i| i == AMRIT_SIDDHI[wd], "Amrit Siddhi"));
    auspicious.extend(spans(&naks, &|i| wd == 0 && i == 7, "Ravi Pushya"));
    auspicious.extend(spans(&naks, &|i| wd == 4 && i == 7, "Guru Pushya"));
    auspicious.extend(spans(&naks, &|i| RAVI_YOGA_COUNTS.contains(&((i - sun_nak).rem_euclid(27) + 1)), "Ravi Yoga"));
    let mut avoid = vec![("Rahu Kalam", d.rahu_kala.0, d.rahu_kala.1), ("Yamaganda", d.yamaganda.0, d.yamaganda.1),
                         ("Gulika Kalam", d.gulika_kala.0, d.gulika_kala.1)];
    avoid.extend(d.durmuhurta.iter().map(|&(a, b)| ("Dur Muhurta", a, b)));
    avoid.extend(d.varjya.iter().map(|&(a, b)| ("Varjyam", a, b)));
    avoid.extend(spans(&karanas, &|i| karana_name(i).starts_with("Vishti"), "Bhadra (Vishti)"));
    avoid.extend(spans(&naks, &|i| GANDA_MOOLA.contains(&i), "Ganda Moola"));
    avoid.extend(spans(&moon_signs, &|i| PANCHAKA_SIGNS.contains(&i), "Panchak"));
    let mut gowri = slots(rise, set, &P::GOWRI_DAY_ORDER[wd]);
    gowri.extend(slots(set, stop, &P::GOWRI_NIGHT_ORDER[wd]));
    let horas = d.horas.iter().map(|&(lord, a, b)| (HORA_LORDS[lord as usize], a, b)).collect();
    let month = lunar_month(rise, d.tithi, cfg, i64::from(place.year), i64::from(place.month))?;
    Ok(Day { rise, set, stop, wd, tithis, naks, yogas, karanas, moon_signs, auspicious, avoid,
             cho_day: slots(rise, set, &P::CHOGHADIYA_ORDER_DAY[wd]), cho_night: slots(set, stop, &NIGHT_CHOGHADIYA[wd]), gowri, horas, month, d })
}

/// muhurta.day: the panchang and daily muhurtas of the civil day at the place (its date; the clock time is not used).
fn day(place: &Birth, cfg: &Config, lunar: &str) -> Result<Value> {
    let r = day_of(place, cfg)?;
    let tz = place.tz_east_hours;
    let iso_or = |jd: Option<f64>| jd.map_or(Value::Null, |j| json!(iso(j, tz)));
    let span = |name: &str, a: f64, b: Option<f64>, good: Option<bool>| json!({"name": name, "start": iso(a, tz), "end": iso_or(b), "good": good});
    let limbs = |rows: &[Seg], name: &dyn Fn(i64) -> String, good: &dyn Fn(i64) -> Option<bool>| -> Vec<Value> {
        rows.iter().map(|&(i, a, b)| span(&name(i), a, b, good(i))).collect()
    };
    let named = |rows: &[(&'static str, f64, f64)], good: &dyn Fn(&str) -> Option<bool>| -> Vec<Value> {
        rows.iter().map(|&(n, a, b)| span(n, a, Some(b), good(n))).collect()
    };
    let mut month: Map<String, Value> = r.month.iter().filter(|(k, _)| !k.ends_with("_jd")).map(|(k, v)| (k.clone(), v.clone())).collect();
    let name = month.get(lunar).cloned().unwrap_or(Value::Null);
    month.insert("name".into(), name);
    let lagna: Vec<Value> = lagna_table(place, cfg, r.rise, r.stop)?.into_iter().map(|(i, a, b)| span(SIGN_NAMES[i as usize], a, Some(b), None)).collect();
    // a moonrise or moonset of 0 would be "none" to the Python's truth test; a Julian day never is
    let moon = |jd: f64| if jd != 0.0 { json!(iso(jd, tz)) } else { Value::Null };
    Ok(json!({
        "date": format!("{:04}-{:02}-{:02}", place.year, place.month, place.day),
        "weekday": WEEKDAYS[r.wd],
        "sunrise": iso(r.rise, tz), "sunset": iso(r.set, tz), "next_sunrise": iso(r.stop, tz),
        "moonrise": moon(r.d.moonrise), "moonset": moon(r.d.moonset),
        "month": month,
        "tithi": limbs(&r.tithis, &tithi_name, &|_| None),
        "nakshatra": limbs(&r.naks, &|i| P::NAKSHATRA_NAMES[i as usize].to_string(), &|_| None),
        "yoga": limbs(&r.yogas, &|i| P::NITYA_YOGA_NAMES[i as usize].0.to_string(), &|i| Some(P::NITYA_YOGA_NAMES[i as usize].1)),
        "karana": limbs(&r.karanas, &|i| karana_name(i).to_string(), &|i| Some(!karana_name(i).starts_with("Vishti"))),
        "moon_sign": limbs(&r.moon_signs, &|i| SIGN_NAMES[i as usize].to_string(), &|_| None),
        "avoid": named(&r.avoid, &|_| Some(false)),
        "auspicious": named(&r.auspicious, &|_| Some(true)),
        "choghadiya": {"day": named(&r.cho_day, &|n| Some(P::choghadiya_good(n))), "night": named(&r.cho_night, &|n| Some(P::choghadiya_good(n)))},
        "hora": named(&r.horas, &|n| Some(HORA_GOOD.contains(&n))),
        "gowri": named(&r.gowri, &|n| Some(P::gowri_good(n))),
        "lagna": lagna,
    }))
}

// ---------------------------------------------------------------------------------------------------------------------
// Find a muhurta
// ---------------------------------------------------------------------------------------------------------------------

/// data/muhurta_rules.json's events by id, read as the Python reads them: each time, from the app's data folder (an id
/// given twice keeps its first place and its last rule, as a dict does).
fn rules() -> Result<Map<String, Value>> {
    let path = std::path::Path::new(&crate::paths::get().data).join("muhurta_rules.json");
    let text = std::fs::read_to_string(&path).map_err(|e| Error::Unavailable(format!("{}: {e}", path.display())))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| Error::Internal(format!("muhurta_rules.json: {e}")))?;
    let mut out = Map::new();
    for e in v["events"].as_array().cloned().unwrap_or_default() {
        out.insert(e["id"].as_str().unwrap_or("").to_string(), e);
    }
    Ok(out)
}

/// rule.get(key), as the Python's truth test reads it.
fn flag(rule: &Value, key: &str) -> bool {
    match &rule[key] {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn strings(rule: &Value, key: &str) -> Vec<String> {
    rule[key].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Tithi `i` (0..29) by the rule's numbers within a paksha; Amavasya never, Purnima where the rule says.
fn tithi_allowed(rule: &Value, i: i64) -> bool {
    let n = i.rem_euclid(15) + 1;
    if n == 15 {
        return i == 14 && flag(rule, "purnima");
    }
    rule["tithis"].as_array().is_some_and(|a| a.iter().any(|x| x.as_i64() == Some(n)))
}

/// Tarabala: 0 Janma .. 8 Parama Mitra, the transit nakshatra counted from the birth nakshatra.
fn tara(natal_nak: i64, nak: i64) -> i64 {
    (nak - natal_nak).rem_euclid(27).rem_euclid(9)
}

/// Chandrabala: the house of the transit Moon from the natal Moon (1..12); 8 is Chandrashtama.
fn chandra_house(natal_sign: i64, sign: i64) -> i64 {
    (sign - natal_sign).rem_euclid(12) + 1
}

fn at(rows: &[(i64, f64, f64)], t: f64) -> Result<i64> {
    rows.iter().find(|&&(_, a, b)| a <= t && t < b).map(|r| r.0)
        .ok_or_else(|| Error::Internal("TypeError: a moment in no element".into()))
}

fn combust(cfg: &Config, jd: f64, planet: &str) -> Result<bool> {
    let (body, orb) = if planet == "Venus" { (6, 10.0) } else { (5, 11.0) };
    let sun = S::body_longitude(1, cfg, None)?.at(jd)?;
    let p = S::body_longitude(body, cfg, None)?.at(jd)?;
    Ok((py::rem(p - sun + 180.0, 360.0) - 180.0).abs() < orb)
}

fn ordinal(n: i64) -> String {
    let suffix = if (10..=20).contains(&n.rem_euclid(100)) {
        "th"
    } else {
        match n.rem_euclid(10) {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{n}{suffix}")
}

/// One day for one event: a rejection reason (Drikpanchang's wording where it has one) or the windows, best first.
fn judge(place: &Birth, cfg: &Config, rule: &Value, natal_moon: Option<f64>) -> Result<Value> {
    let r = day_of(place, cfg)?;
    let tz = place.tz_east_hours;
    let name = rule["name"].as_str().unwrap_or("");
    let month = &r.month;
    let (tithis, naks, yogas, signs) = (r.upto(&r.tithis), r.upto(&r.naks), r.upto(&r.yogas), r.upto(&r.moon_signs));
    let mut out = Map::new();
    out.insert("date".into(), json!(format!("{:04}-{:02}-{:02}", place.year, place.month, place.day)));
    out.insert("weekday".into(), json!(WEEKDAYS[r.wd]));
    out.insert("tithi".into(), json!(tithi_name(r.d.tithi)));
    out.insert("nakshatra".into(), json!(P::NAKSHATRA_NAMES[r.d.nakshatra as usize]));
    out.insert("month".into(), Value::Object(["amanta", "purnimanta", "saura", "adhika", "kshaya"].iter().map(|k| (k.to_string(), month[*k].clone())).collect()));
    out.insert("windows".into(), json!([]));
    out.insert("reason".into(), Value::Null);
    out.insert("short".into(), Value::Null);
    out.insert("best".into(), Value::Null);
    let no = |reason: String, short: String| -> Result<Value> {
        let mut o = out.clone();
        o.insert("reason".into(), json!(reason));
        o.insert("short".into(), json!(short));
        Ok(Value::Object(o))
    };
    if strings(rule, "weekdays_avoid").iter().any(|w| w == WEEKDAYS[r.wd]) {
        return no(format!("Prohibited weekday for {name}"), "Weekday".into());
    }
    if month["adhika"].as_bool() == Some(true) {
        return no("Adhika (leap) month".into(), "Adhika month".into());
    }
    let kshaya = month["kshaya"].as_str().unwrap_or("");
    if !kshaya.is_empty() {
        return no(format!("Kshaya month: {kshaya} is lost from this year"), "Kshaya month".into());
    }
    let amanta = month["amanta"].as_str().unwrap_or("");
    if strings(rule, "months_avoid").iter().any(|m| m == amanta) {
        return no(format!("{amanta} is not an auspicious month for {name}"), "Month closed".into());
    }
    let sun_sign = py::floordiv(S::body_longitude(1, cfg, None)?.at(r.rise)?, 30.0) as i64;
    if flag(rule, "kharmas") && (sun_sign == 8 || sun_sign == 11) {
        return no(format!("Kharmas: the Sun is in {}", SIGN_NAMES[sun_sign as usize]), "Kharmas".into());
    }
    for planet in strings(rule, "asta") {
        if planet != "Venus" && planet != "Jupiter" {
            return Err(Error::Internal(format!("KeyError: {}", py::repr_str(&planet))));
        }
        if combust(cfg, r.rise, &planet)? {
            return no(format!("{planet} is combust ({} Tara Asta)", if planet == "Venus" { "Shukra" } else { "Guru" }), format!("{planet} combust"));
        }
    }
    let natal_nak = natal_moon.map(|m| py::floordiv(m, NAK) as i64);
    let natal_sign = natal_moon.map(|m| py::floordiv(m, 30.0) as i64);
    let good_naks: Vec<i64> = if rule["nakshatras"].as_str() == Some("any") {
        (0..27).collect()
    } else {
        strings(rule, "nakshatras").iter().map(|n| {
            P::NAKSHATRA_NAMES.iter().position(|x| x == n).map(|i| i as i64).ok_or_else(|| Error::Internal(format!("ValueError: {n} is not in list")))
        }).collect::<Result<_>>()?
    };
    let ok_t: Vec<(f64, f64)> = tithis.iter().filter(|&&(i, _, _)| tithi_allowed(rule, i)).map(|&(_, a, b)| (a, b)).collect();
    let ok_n: Vec<(f64, f64)> = naks.iter().filter(|&&(i, _, _)| good_naks.contains(&i)).map(|&(_, a, b)| (a, b)).collect();
    if ok_t.is_empty() {
        return no(format!("Prohibited tithi for {name}"), "Tithi".into());
    }
    if ok_n.is_empty() {
        return no("Auspicious nakshatra not available".into(), "Nakshatra".into());
    }
    let span = [(r.rise, if flag(rule, "night") { r.stop } else { r.set })];
    let base = intersect(&intersect(&ok_t, &ok_n), &span);
    if base.is_empty() {
        return no("Prohibited tithi is corrupting auspicious nakshatra".into(), "Tithi".into());
    }
    let panchak = flag(rule, "panchak");
    let mut cuts: Vec<(f64, f64)> = r.avoid.iter().filter(|(n, _, _)| HARD_AVOID.contains(n) || (*n == "Panchak" && panchak)).map(|&(_, a, b)| (a, b)).collect();
    cuts.extend(yogas.iter().filter(|(i, _, _)| BAD_YOGAS.contains(i)).map(|&(_, a, b)| (a, b)));
    let mut free = subtract(&base, &cuts);
    if let Some(ns) = natal_sign {
        let ashtama: Vec<(f64, f64)> = signs.iter().filter(|&&(i, _, _)| chandra_house(ns, i) == 8).map(|&(_, a, b)| (a, b)).collect();
        if !free.is_empty() && subtract(&free, &ashtama).is_empty() {
            return no("Chandrashtama: the Moon is 8th from the birth Moon".into(), "Chandrashtama".into());
        }
        free = subtract(&free, &ashtama);
    }
    let lagnas = lagna_table(place, cfg, r.rise, r.stop)?;
    let mut pieces = Vec::new();
    for &(s, ls, le) in &lagnas {
        for (a, b) in intersect(&free, &[(ls, le)]) {
            if b - a >= MIN_WINDOW {
                pieces.push((s, a, b));
            }
        }
    }
    if pieces.is_empty() {
        return no(format!("Available auspicious time is too short for {name}"), "Too short".into());
    }
    let by_name = |rows: &[(&'static str, f64, f64)], a: f64, b: f64| -> BTreeSet<&'static str> {
        rows.iter().filter(|&&(_, s, e)| s < b && a < e).map(|r| r.0).collect()
    };
    let lagna_kinds = strings(rule, "lagna");
    let mut windows: Vec<(i64, Value)> = Vec::new();
    for (s, a, b) in pieces {
        let mid = (a + b) / 2.0;
        let (t, n, y) = (at(&tithis, mid)?, at(&naks, mid)?, at(&yogas, mid)?);
        let mut score = 60;
        let mut why = vec![json!({"label": format!("{} nakshatra", P::NAKSHATRA_NAMES[n as usize]), "good": true}),
                           json!({"label": tithi_name(t), "good": true})];
        let mut add = |points: i64, label: String, good: bool| {
            score += points;
            why.push(json!({"label": label, "good": good}));
        };
        let kind = LAGNA_TYPES[s.rem_euclid(3) as usize];
        if lagna_kinds.iter().any(|k| k == kind) {
            add(10, format!("{} lagna ({kind})", SIGN_NAMES[s as usize]), true);
        }
        if flag(rule, "shukla_bonus") && t < 15 {
            add(6, "Waxing Moon".into(), true);
        } else if t >= 25 {
            add(-6, "Late waning Moon".into(), false);
        }
        let (yn, yg) = P::NITYA_YOGA_NAMES[y as usize];
        if yg {
            add(4, format!("{yn} yoga"), true);
        } else {
            add(-8, format!("{yn} yoga"), false);
        }
        for good in by_name(&r.auspicious, a, b) {
            if good != "Brahma Muhurta" {
                add(if good == "Abhijit Muhurta" { 10 } else { 6 }, good.to_string(), true);
            }
        }
        if let Some(&(cho, _, _)) = r.cho_day.iter().chain(&r.cho_night).find(|&&(_, cs, ce)| cs <= mid && mid < ce) {
            let good = P::choghadiya_good(cho);
            add(if good { 4 } else { -4 }, format!("{cho} choghadiya"), good);
        }
        for bad in by_name(&r.avoid, a, b) {
            if !HARD_AVOID.contains(&bad) && !(panchak && bad == "Panchak") {
                add(-6, bad.to_string(), false);
            }
        }
        if let (Some(nn), Some(ns)) = (natal_nak, natal_sign) {
            let k = tara(nn, n);
            let bad = BAD_TARAS.contains(&k);
            add(if bad { -15 } else { 8 }, format!("Tarabala: {}", TARAS[k as usize]), !bad);
            let h = chandra_house(ns, at(&signs, mid)?);
            let good = GOOD_CHANDRA.contains(&h);
            add(if good { 8 } else { -6 }, format!("Chandrabala: Moon {} from the birth Moon", ordinal(h)), good);
        }
        let score = score.clamp(0, 100);
        windows.push((score, json!({"start": iso(a, tz), "end": iso(b, tz), "score": score, "lagna": SIGN_NAMES[s as usize],
                                    "nakshatra": P::NAKSHATRA_NAMES[n as usize], "tithi": tithi_name(t), "reasons": why})));
    }
    windows.sort_by(|x, y| y.0.cmp(&x.0)); // stable: equal scores keep their order
    let best = windows[0].0;
    out.insert("windows".into(), Value::Array(windows.into_iter().take(6).map(|w| w.1).collect()));
    out.insert("best".into(), json!(best));
    Ok(Value::Object(out))
}

/// muhurta.find: every day of the month of the place's date judged for `event` (the place's zone held for the whole
/// month, as the Python's shortcut).
fn find(place: &Birth, cfg: &Config, event: &str, natal_moon: Option<f64>) -> Result<Value> {
    let rule = rules()?.remove(event).ok_or_else(|| Error::Value(format!("No such event: {event}")))?;
    let n = crate::pydt::days_in_month(i64::from(place.year), i64::from(place.month));
    let mut days = Vec::new();
    for k in 1..=n {
        days.push(judge(&Birth { day: k as i32, ..place.clone() }, cfg, &rule, natal_moon)?);
    }
    let good = days.iter().filter(|x| x["windows"].as_array().is_some_and(|w| !w.is_empty())).count();
    Ok(json!({"event": {"id": rule["id"], "name": rule["name"]}, "personal": natal_moon.is_some(), "good_days": good, "days": days}))
}

/// GET /api/muhurta/events: the events the finder knows.
pub fn events(_req: &Request) -> Result<Value> {
    Ok(Value::Array(rules()?.values().map(|e| json!({"id": e["id"], "name": e["name"], "group": e["group"]})).collect()))
}

/// POST /api/muhurta/day (MuhurtaDayReq: a chart and the lunar month's naming).
pub fn muhurta_day(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let lunar = match b.get("lunar") {
        None => "purnimanta".to_string(),
        Some(v) => v.as_str().filter(|l| ["purnimanta", "amanta", "saura"].contains(l))
            .ok_or_else(|| Error::Invalid("lunar: purnimanta, amanta or saura".into()))?.to_string(),
    };
    let c = super::found(ctx::from_body(&b))?;
    found(day(&c.birth, &c.cfg, &lunar))
}

/// POST /api/muhurta/find (MuhurtaFindReq: a chart, an event, and the person to judge for too).
pub fn muhurta_find(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let event = b.get("event").and_then(Value::as_str).ok_or_else(|| Error::Invalid("event: a string".into()))?.to_string();
    let c = super::found(ctx::from_body(&b))?;
    let natal_moon = match b.get("natal") {
        None | Some(Value::Null) => None,
        Some(n) => Some(super::found(ctx::raw(n, b.get("settings")))?.lon("Moon")),
    };
    found(find(&c.birth, &c.cfg, &event, natal_moon))
}
