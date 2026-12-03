//! Transits > Jamakkol (server/jamakkol.py, core_logic/jamakkol.py): POST /api/jamakkol, a Jamakkol Prasanam chart for
//! the moment of the question. The grahas are where they are then; Udayam, Aarudam, Kavippu, Rahu Kalam, Yamakandam,
//! Mrithyu and Maandi go in their boxes; the eight Jama grahas round the outside. Its rules are the Tamil horary's
//! (docs/SOURCES.md), not a classical text's.

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANETS, PLANET_ABBR};
use super::panel::{SignOf, Spec};
use super::{body, found, Request};
use crate::ephemeris::{day_night_span, julian_day_ut, sunrise_sunset};
use crate::error::{Error, Result};
use crate::py;
use crate::settings::Settings;

const POINTS: [(&str, &str); 7] = [("Udayam", "UD"), ("Aarudam", "AR"), ("Kavippu", "KV"), ("Rahu Kalam", "RK"), ("Yamakandam", "YK"), ("Mrithyu", "MR"),
                                   ("Maandi", "Md")];
const VEETHI: [&str; 3] = ["Mesha", "Rishabha", "Mithuna"];
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
/// The eight Jama grahas in their fixed order, and the boxes they sit in from Pisces backward (the corners and the box after each).
const JAMA_ORDER: [&str; 8] = ["Sun", "Mars", "Jupiter", "Mercury", "Venus", "Saturn", "Moon", "Rahu"];
const JAMA_BOXES: [i64; 8] = [11, 9, 8, 6, 5, 3, 2, 0];
const WEEKDAY_LORDS: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
/// Which eighth of the day each weekday's Rahu Kalam and Yamakandam is (Sunday first)
const RAHU_KALAM: [usize; 7] = [8, 2, 7, 5, 6, 4, 3];
const YAMAKANDAM: [usize; 7] = [5, 4, 3, 2, 1, 7, 6];
/// Mrithyu and Maandi: so far from the Sun, by weekday, by day and by night
const MRITHYU: [[f64; 2]; 7] = [[60.0, 312.0], [36.0, 288.0], [12.0, 264.0], [156.0, 240.0], [132.0, 216.0], [108.0, 192.0], [84.0, 336.0]];
const MAANDI: [[f64; 2]; 7] = [[156.0, 240.0], [132.0, 216.0], [108.0, 192.0], [84.0, 336.0], [60.0, 312.0], [36.0, 288.0], [12.0, 264.0]];

fn round(x: f64) -> Result<i64> {
    if x.is_finite() { Ok(x.round_ties_even() as i64) } else { Err(Error::Value("cannot convert float to integer".into())) }
}

/// The Sun's veethi (sign 0 Aries): Mesha with the Sun in Taurus to Leo, Mithuna in Scorpio to Aquarius, Rishabha otherwise.
fn veethi(sun_sign: i64) -> usize {
    if (1..=4).contains(&sun_sign) {
        0
    } else if (7..=10).contains(&sun_sign) {
        2
    } else {
        1
    }
}

/// jamakkol.points: Udayam (the Sun plus the part of the day or night gone by, 360 degrees each), Aarudam (5 minutes a sign
/// from Aries at the top of the hour) and Kavippu (as many signs from Udayam as Aarudam is from the veethi, moving back).
fn points(sun: f64, start: f64, end: f64, hour: f64) -> Result<[f64; 3]> {
    let part = (hour - start) / (end - start);
    let ud = py::rem(sun + 360.0 * part, 360.0);
    let secs = round(hour * 3600.0)?.rem_euclid(3600);
    let ar = secs as f64 / 300.0 * 30.0;
    let count = (veethi(py::index(sun, 30.0)) as i64 - py::index(ar, 30.0)).rem_euclid(12);
    let sign = (py::index(ud, 30.0) + count).rem_euclid(12);
    let kv = py::rem(sign as f64 * 30.0 + py::rem(30.0 - py::rem(ar, 30.0), 30.0), 360.0);
    Ok([ud, ar, kv])
}

/// jamakkol.jamam: (jamam 0-7, the part of it gone by), 90 minutes each from 6 am, the night's from 6 pm.
fn jamam(hour: f64) -> (i64, f64) {
    let m = py::rem(hour * 60.0 - 360.0, 720.0);
    (py::floordiv(m, 90.0) as i64, py::rem(m, 90.0) / 90.0)
}

/// jamakkol.jama_grahas: (graha, box, longitude) in box order; every Jama graha goes back 45 degrees through the jamam.
fn jama_grahas(weekday: usize, hour: f64) -> Vec<(&'static str, i64, f64)> {
    let (k, part) = jamam(hour);
    let lord = JAMA_ORDER.iter().position(|&g| g == WEEKDAY_LORDS[weekday]).unwrap_or(0) as i64;
    let base = 360.0 - 45.0 * part;
    JAMA_BOXES.iter().enumerate().map(|(i, &b)| (JAMA_ORDER[(lord + i as i64 - k).rem_euclid(8) as usize], b, py::rem(base - 45.0 * i as f64, 360.0))).collect()
}

/// jamakkol._clock_weekday: the weekday (0 Sunday) of the Jama grahas' day, the day before's until 6 am.
fn clock_weekday(c: &Ctx) -> usize {
    let b = &c.birth;
    let jd = julian_day_ut(b.year, b.month, b.day, 12.0, b.gregorian) - if b.hour_local < 6.0 { 1.0 } else { 0.0 };
    ((jd + 1.5).floor() as i64).rem_euclid(7) as usize
}

fn hms12(hours: f64) -> Result<String> {
    let s = round(hours * 3600.0)?.rem_euclid(86400);
    let h24 = s / 3600;
    let h12 = if h24 % 12 == 0 { 12 } else { h24 % 12 };
    Ok(format!("{}:{:02}:{:02} {}", h12, s % 3600 / 60, s % 60, if h24 < 12 { "AM" } else { "PM" }))
}

/// server/jamakkol.chart: `bhava` boxes the points by the houses from the lagna, else by sign.
fn chart(c: &Ctx, so: Option<&SignOf>) -> Result<Value> {
    let bx = |x: f64| -> Result<i64> { so.map_or_else(|| Ok(py::index(x, 30.0)), |so| so.sign(x)) };
    let corr = c.nakshatra_correction;
    let star = |lon: f64, m: &mut Map<String, Value>| {
        let x = py::rem(lon + corr, 360.0);
        m.insert("nakshatra".into(), json!(crate::data::string("nakshatra_abbr", (x * 0.075) as usize)));
        m.insert("pada".into(), json!(((x * 0.3) as i64).rem_euclid(4) + 1));
    };
    let b = &c.birth;
    let sun = c.lon("Sun");
    let mut sw = swisseph::lock();
    let span = day_night_span(&mut sw, b, &c.cfg, false)?;
    let rise = sunrise_sunset(&mut sw, b, &c.cfg)?;
    drop(sw);
    let [ud, ar, kv] = points(sun, span.start_hours, span.end_hours, b.hour_local)?;
    let (wd, night) = (span.weekday as usize, usize::from(span.is_night));
    let deg = py::rem(sun, 30.0);
    let pts = [ud, ar, kv, JAMA_BOXES[RAHU_KALAM[wd] - 1] as f64 * 30.0 + deg, JAMA_BOXES[YAMAKANDAM[wd] - 1] as f64 * 30.0 + deg,
               py::rem(sun + MRITHYU[wd][night], 360.0), py::rem(sun + MAANDI[wd][night], 360.0)];
    let mut longitudes: Vec<(&str, f64)> = vec![("As", c.ch.lagna_lon)];
    longitudes.extend(PLANETS.iter().zip(PLANET_ABBR).map(|(p, a)| (a, c.lon(p))));
    longitudes.extend(POINTS.iter().zip(pts).map(|((_, a), x)| (*a, x)));
    let mut boxes: Vec<Vec<String>> = vec![Vec::new(); 12];
    for (a, lon) in &longitudes {
        let retro = PLANET_ABBR.iter().position(|x| x == a).is_some_and(|i| c.retrograde(PLANETS[i]));
        let g = bx(*lon)?;
        boxes.get_mut(g as usize).filter(|_| g >= 0).ok_or_else(|| Error::Internal(format!("KeyError: {g}")))?.push(format!("{a}{}", if retro { "R" } else { "" }));
    }
    let weekday = clock_weekday(c);
    let (k, _) = jamam(b.hour_local);
    let jama: Vec<Value> = jama_grahas(weekday, b.hour_local).into_iter().map(|(g, bxn, lon)| {
        let mut m = Map::new();
        m.insert("name".into(), json!(g));
        m.insert("abbr".into(), json!(PLANET_ABBR[PLANETS.iter().position(|p| *p == g).unwrap_or(0)]));
        m.insert("box".into(), json!(bxn));
        m.insert("lon".into(), json!(lon));
        star(lon, &mut m);
        Value::Object(m)
    }).collect();
    let point_rows: Vec<Value> = POINTS.iter().zip(pts).map(|((n, a), x)| {
        let mut m = Map::new();
        m.insert("name".into(), json!(n));
        m.insert("abbr".into(), json!(a));
        m.insert("lon".into(), json!(x));
        star(x, &mut m);
        Value::Object(m)
    }).collect();
    let graha = |name: &str, abbr: &str, lon: f64, retro: bool| {
        let mut m = Map::new();
        m.insert("name".into(), json!(name));
        m.insert("abbr".into(), json!(abbr));
        m.insert("lon".into(), json!(lon));
        m.insert("retrograde".into(), json!(retro));
        star(lon, &mut m);
        Value::Object(m)
    };
    let mut grahas = vec![graha("Lagna", "As", c.ch.lagna_lon, false)];
    grahas.extend(PLANETS.iter().zip(PLANET_ABBR).map(|(p, a)| graha(p, a, c.lon(p), c.retrograde(p))));
    let h = b.hour_local;
    let night_jamam = py::rem(h, 24.0) >= 18.0 || h < 6.0;
    let facts = vec![
        vec!["Weekday".to_string(), WEEKDAYS[wd].to_string()],
        vec!["Sunrise".to_string(), hms12(rise.sunrise_hours)?],
        vec!["Sunset".to_string(), hms12(rise.sunset_hours)?],
        vec!["Jamam".to_string(), format!("{} of the {}, {}'s", k + 1, if night_jamam { "night" } else { "day" }, WEEKDAYS[weekday])],
        vec!["Veethi".to_string(), VEETHI[veethi(py::index(sun, 30.0))].to_string()],
    ];
    let boxes_json: Map<String, Value> = boxes.into_iter().enumerate().map(|(i, v)| (i.to_string(), json!(v))).collect();
    let degrees: Map<String, Value> = longitudes.iter().map(|(a, x)| (a.to_string(), json!(py::rem(*x, 30.0)))).collect();
    let lons: Map<String, Value> = longitudes.iter().map(|(a, x)| (a.to_string(), json!(x))).collect();
    Ok(json!({"boxes": boxes_json, "degrees": degrees, "longitudes": lons, "lagna": bx(c.ch.lagna_lon)?, "udayam": bx(ud)?, "jama": jama,
              "points": point_rows, "grahas": grahas, "facts": facts}))
}

/// POST /api/jamakkol: `kind` "rasi", or "bhava": the houses from the lagna (the house type set, whatever the bhava chart's
/// reference), not from Udayam. A ValueError anywhere in it is the form's 422, as `_found` makes it.
pub fn jamakkol(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let kind = match b.get("kind") {
        None => "rasi",
        Some(v) => v.as_str().filter(|k| ["rasi", "bhava"].contains(k)).ok_or_else(|| Error::Invalid("kind: rasi or bhava".into()))?,
    };
    if b.get("name").is_some_and(|n| !n.is_string()) {
        return Err(Error::Invalid("name: a string".into()));
    }
    Settings::from_request(b.get("settings"))?; // the request's settings are checked as they are
    found((|| {
        if kind == "rasi" {
            return chart(&ctx::from_body(&b)?, None);
        }
        let mut s = b.get("settings").and_then(Value::as_object).cloned().unwrap_or_default();
        s.insert("bhava_ref".into(), json!(0));
        let c = ctx::raw(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?, Some(&Value::Object(s)))?;
        let so = SignOf::new(&c, &Spec { kind: "bhava".into(), d: 1, ..Spec::default() })?;
        chart(&c, Some(&so))
    })())
}
