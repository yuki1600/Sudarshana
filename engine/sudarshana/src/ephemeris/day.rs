//! The day's lords and the panchanga (core_logic/ephemeris/day.py; docs/SOURCES.md sections 1.3 and 8): the Vedic
//! weekday, the hora lord and its 5-minute sign and the Kaala lord under three day definitions, and the tithi,
//! nakshatra, yoga, karana, lunar month and samvatsara of a chart.

use serde_json::{json, Map, Value};
use swisseph::{self as swe, Swe};

use super::sun::shifted_day;
use super::{day_night_span, julian_day_ut, planet_positions_with, sunrise_sunset, Birth, Config};
use crate::error::Result;
use crate::py;

/// The Kaala lords (docs/SOURCES.md section 1.3): 1 = Sun .. 7 = Saturn, 8 = Rahu, in the Tamil jama order.
const KAALA_ORDER: [i64; 8] = [1, 3, 5, 4, 6, 7, 2, 8];
/// By weekday (0 = Sunday): the place of its lord in KAALA_ORDER, and for the night the 5th from it.
const KAALA_START_DAY: [i64; 7] = [0, 6, 1, 3, 2, 4, 5];
const KAALA_START_NIGHT: [i64; 7] = [4, 2, 5, 7, 6, 0, 1];
/// By hora lord: the first 5-minute sign of a night / day hora (a display convention).
const HORA_SIGN_NIGHT: [i64; 8] = [0, 3, 3, 0, 2, 8, 1, 9];
const HORA_SIGN_DAY: [i64; 8] = [0, 4, 4, 7, 5, 11, 6, 10];

fn local_jd(birth: &Birth, hour_local: f64) -> f64 {
    julian_day_ut(birth.year, birth.month, birth.day, hour_local - birth.tz_east_hours, birth.gregorian)
}

fn int(x: f64) -> i64 {
    py::trunc(x).unwrap_or(0)
}

/// day.py `day_lords`: the weekday, hora lord, its 5-minute sign and the Kaala lord under "sunrise" (sunrise to sunrise,
/// BPHS 27.13), "lmt" (6 am to 6 am local mean time) and "clock" (6 am to 6 am zone time); the set reported is
/// `weekday_definition`'s (0 sunrise, else lmt), the Mahakala hora `mahakala_definition`'s (2 clock, else lmt).
pub fn day_lords(s: &mut Swe, birth: &Birth, cfg: &Config, kaala_day_night_separate: bool, weekday_definition: i64,
                 mahakala_definition: i64) -> Result<Value> {
    let t = birth.jd_ut();
    let span = day_night_span(s, birth, cfg, false)?;
    let k = if span.vedic_sunrise_hours < 0.0 { -1 } else { 0 };
    let sun0 = sunrise_sunset(s, &shifted_day(birth, k), cfg)?;
    let sun1 = sunrise_sunset(s, &shifted_day(birth, k + 1), cfg)?;
    let mut bounds: Vec<(&str, (f64, f64, f64))> = vec![("sunrise", (sun0.sunrise_jd, sun0.sunset_jd, sun1.sunrise_jd))];
    for (key, hour) in [("lmt", 6.0 - birth.longitude_east / 15.0 + birth.tz_east_hours), ("clock", 6.0)] {
        let start = local_jd(birth, hour) - if birth.hour_local < hour { 1.0 } else { 0.0 };
        bounds.push((key, (start, start + 0.5, start + 1.0)));
    }
    let civil = (swe::day_of_week(local_jd(birth, 12.0)) as i64 + 1).rem_euclid(7); // swe: Monday = 0
    let is_day_a = bounds[0].1 .1 > t;
    let mut out: Vec<(&str, Map<String, Value>)> = Vec::new();
    for (key, (start, mid, end)) in &bounds {
        let is_day = *mid > t;
        let mut weekday = if birth.hour_local < 12.0 && !is_day { (civil - 1).rem_euclid(7) } else { civil };
        let x = (t - start) * 24.0 / (end - start);
        let mut hora = int(x);
        if hora >= 24 {
            hora -= 24;
            weekday = (weekday + 1).rem_euclid(7);
        }
        let hora_lord = (hora * 5 + weekday).rem_euclid(7) + 1;
        let table = if is_day { HORA_SIGN_DAY } else { HORA_SIGN_NIGHT };
        let sign = (table[hora_lord as usize] + int((x - hora as f64) * 12.0)).rem_euclid(12);
        let mut m = Map::new();
        m.insert("weekday".into(), json!(weekday));
        m.insert("is_day".into(), json!(is_day));
        m.insert("hora".into(), json!(hora));
        m.insert("hora_lord".into(), json!(hora_lord));
        m.insert("hora_5min_sign".into(), json!(sign));
        out.push((key, m));
    }
    for (i, (key, (start, _mid, end))) in bounds.iter().enumerate() {
        let part = if kaala_day_night_separate {
            // day or night from the sunrise definition for all three (in daytime the clock definition takes its part)
            let src = if *key == "clock" && is_day_a { 0 } else { i };
            let (s0, m0, e0) = bounds[src].1;
            if is_day_a { int((t - s0) * 8.0 / (m0 - s0)) } else { 8 + int((t - m0) * 8.0 / (e0 - m0)) }
        } else {
            int((t - start) * 16.0 / (end - start))
        };
        let table = if part < 8 { KAALA_START_DAY } else { KAALA_START_NIGHT };
        let weekday = out[i].1["weekday"].as_i64().unwrap_or(0);
        let lord = KAALA_ORDER[(table[weekday as usize] + part).rem_euclid(8) as usize];
        out[i].1.insert("kaala_lord".into(), json!(lord));
    }
    let get = |key: &str| out.iter().find(|(k, _)| *k == key).map(|(_, m)| m.clone()).unwrap_or_default();
    let main = get(if weekday_definition == 0 { "sunrise" } else { "lmt" });
    let maha = get(if mahakala_definition == 2 { "clock" } else { "lmt" });
    let (rise, sset, nxt) = bounds[0].1;
    // the day count of the strength tables: local civil day number - 2038, one less before sunrise
    let day_count = int(local_jd(birth, 12.0) + 0.5) - 2038 - if birth.hour_local < 12.0 && !is_day_a { 1 } else { 0 };
    let definitions: Map<String, Value> = out.iter().map(|(k, m)| (k.to_string(), Value::Object(m.clone()))).collect();
    Ok(json!({
        "definitions": definitions, "weekday": main["weekday"], "hora_lord": main["hora_lord"], "day_count": day_count,
        "is_day": is_day_a, "day_ghatis": (sset - rise) * 60.0, "night_ghatis": (nxt - sset) * 60.0,
        "hora_5min_sign": main["hora_5min_sign"], "kaala_lord": main["kaala_lord"],
        "mahakala_hora_lord": maha["hora_lord"], "mahakala_hora_5min_sign": maha["hora_5min_sign"],
        // the "Kaala Lord: x (Mahakala: y)" text gives the clock definition's lord always
        "mahakala_kaala_lord": get("clock")["kaala_lord"],
        "janma_ghatis": (t - rise) * 60.0,
    }))
}

/// Panchanga lords (docs/SOURCES.md section 8): point indices 1 = Sun .. 8 = Rahu, 9 = Ketu.
const TITHI_LORDS: [i64; 30] = [1, 2, 3, 4, 5, 6, 7, 8, 1, 2, 3, 4, 5, 6, 7, 1, 2, 3, 4, 5, 6, 7, 8, 1, 2, 3, 4, 5, 6, 8];
const NAKSHATRA_LORDS: [i64; 9] = [9, 6, 1, 2, 3, 8, 5, 7, 4];
const YOGA_LORDS: [i64; 9] = [7, 4, 9, 6, 1, 2, 3, 8, 5];
const SIGN_LORDS: [i64; 12] = [3, 6, 4, 2, 1, 4, 6, 3, 5, 7, 7, 5];

/// The karana (0 Bava .. 6 Vishti, 7 Sakuna, 8 Chatushpada, 9 Naga, 10 Kimstughna) of the k-th half tithi.
pub fn karana_index(k: i64) -> i64 {
    if k == 0 {
        return 10;
    }
    if k >= 57 { 7 + (k - 57) } else { (k - 1).rem_euclid(7) }
}

fn lon(s: &mut Swe, t: f64, cfg: &Config, body: &str) -> Result<f64> {
    Ok(planet_positions_with(s, t, cfg, None, false)?.iter().find(|p| p.0 == body).map_or(0.0, |p| p.1.lon))
}

fn elongation(s: &mut Swe, t: f64, cfg: &Config) -> Result<f64> {
    let p = planet_positions_with(s, t, cfg, None, false)?;
    let get = |n: &str| p.iter().find(|x| x.0 == n).map_or(0.0, |x| x.1.lon);
    Ok(py::norm360(get("Moon") - get("Sun")))
}

/// The new moon before (direction -1) or after (+1) `jd`.
fn new_moon(s: &mut Swe, jd: f64, cfg: &Config, direction: i64) -> Result<f64> {
    let e = elongation(s, jd, cfg)?;
    let mut t = if direction < 0 { jd - e / 12.19 } else { jd + (360.0 - e) / 12.19 };
    for _ in 0..20 {
        let d = py::rem(elongation(s, t, cfg)? + 180.0, 360.0) - 180.0;
        if d.abs() < 1e-7 {
            break;
        }
        t -= d / 12.19;
    }
    Ok(t)
}

/// day.py `panchanga`: tithi 0..29, nakshatra 0..26, yoga 0..26, karana 0..10 with their lords and the fraction left;
/// the amanta lunar month (0 = Vaisakha: the Sun's sign at the new moon before), adhika 2 when the next new moon is in the
/// same sign, 1 (nija) when the previous one is; the samvatsara 0..59.
pub fn panchanga(s: &mut Swe, birth: &Birth, sun: f64, moon: f64, lagna_sign: i64, cfg: &Config) -> Result<Value> {
    let elong = py::norm360(moon - sun);
    let tithi = int(elong / 12.0);
    let tithi_left = (12.0 * (tithi + 1) as f64 - elong) / 12.0;
    let nak = int(moon * 0.075);
    let yoga_x = py::norm360(sun + moon) * 0.075;
    let karana = karana_index(int(elong / 6.0));
    let mut karana_left = tithi_left * 2.0;
    if karana_left > 1.0 {
        karana_left -= 1.0;
    }
    let karana_lord = if karana < 7 { karana + 1 } else { SIGN_LORDS[((karana * 3 + 123 + lagna_sign).rem_euclid(12)) as usize] };
    let nm = new_moon(s, birth.jd_ut(), cfg, -1)?;
    let sign = |s: &mut Swe, t: f64, body: &str| -> Result<i64> { Ok(py::index(lon(s, t, cfg, body)?, 30.0)) };
    let (month, moon_sign) = (sign(s, nm, "Sun")?, sign(s, nm, "Moon")?);
    let after = new_moon(s, nm + 0.0035, cfg, 1)?;
    let adhika = if sign(s, after, "Moon")? == moon_sign {
        2
    } else {
        let before = new_moon(s, nm - 0.007, cfg, -1)?;
        if sign(s, before, "Moon")? == moon_sign { 1 } else { 0 }
    };
    let year = birth.year as i64 - if birth.month < 6 && (6..=10).contains(&month) { 1 } else { 0 };
    let yoga = int(yoga_x);
    Ok(json!({
        "tithi": tithi, "tithi_lord": TITHI_LORDS[tithi.rem_euclid(30) as usize], "tithi_left": tithi_left,
        "nakshatra": nak, "nakshatra_lord": NAKSHATRA_LORDS[nak.rem_euclid(9) as usize], "nakshatra_left": 1.0 - (moon * 0.075 - nak as f64),
        "yoga": yoga, "yoga_lord": YOGA_LORDS[yoga.rem_euclid(9) as usize], "yoga_left": 1.0 - (yoga_x - yoga as f64),
        "karana": karana, "karana_lord": karana_lord, "karana_left": karana_left,
        "lunar_month": month, "adhika": adhika, "samvatsara": (year + 14333).rem_euclid(60),
    }))
}
