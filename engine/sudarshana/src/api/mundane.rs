//! The modes that search for a moment (server/modes.py, server/app/mode_routes.py): the Mundane form (the calendar
//! charts, eclipses, a body's change of sign or part, conjunctions, stations, a swearing-in), the angular return, the
//! Special Search, and the modes that only move or mark the chart (Transit, Prasna, Nisheka, Lifecycle). A mode's chart
//! is a birth the client makes the current chart, with `event` saying how its dasas fit into its span.

use serde_json::{json, Map, Value};

use super::modes::{at, found_or_overflow, moment_on, when};
use super::{body, ctx, Request};
use crate::coerce;
use crate::dasa::Clock;
use crate::ephemeris::{body_place, day_lords, jd_to_calendar, next_eclipse, planet_positions, Birth, Config, Eclipse, Nodes};
use crate::error::{Error, Result};
use crate::py;
use crate::sahams;
use crate::search::{self as S, Mode};
use crate::settings::Settings;
use crate::vargas::{self as V, VargaOptions};

/// days: a search from a derived chart starts this many days away from it, so it moves on
const STEP: f64 = 0.0035;
/// time_search's point numbers
const ABBR: [&str; 10] = ["As", "Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
/// chart kinds of dasa_systems.event_year_definition
const OTHER: i64 = 5;

/// modes._local: the birth at a UT moment, in its zone.
fn local(birth: &Birth, jd: f64) -> Birth {
    let (year, month, day, hour_local) = jd_to_calendar(jd + birth.tz_east_hours / 24.0, birth.gregorian);
    Birth { year, month, day, hour_local, ..birth.clone() }
}

/// modes._chart: the chart at UT `start` in the zone of `birth`, in effect until `end`.
pub(crate) fn chart(birth: &Birth, start: f64, end: f64, title: &str, kind: i64) -> Result<Value> {
    let eb = local(birth, start);
    Ok(json!({"title": title, "birth": crate::birth::to_json(&eb), "start": when(&eb)?.isoformat(), "end": when(&local(birth, end))?.isoformat(),
              "event": {"kind": kind, "name": title, "span_days": end - start}}))
}

/// A field of the request with its default, as pydantic takes it.
fn field<T>(b: &Value, key: &str, get: impl Fn(&Value) -> Option<T>, default: T, ok: impl Fn(&T) -> bool) -> Result<T> {
    match b.get(key) {
        None => Ok(default),
        Some(v) => get(v).filter(|x| ok(x)).ok_or_else(|| Error::Invalid(format!("{key}: not a valid value"))),
    }
}

fn name_ok(b: &Value) -> Result<()> {
    if b.get("name").is_some_and(|n| !n.is_string()) {
        return Err(Error::Invalid("name: a string".into()));
    }
    Ok(())
}

/// The moment typed into a form (MomentIn.on): the birth there, the request's birth and settings validated first.
fn form_moment(b: &Value) -> Result<(Birth, Birth)> {
    name_ok(b)?;
    let birth = crate::birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?.birth;
    Settings::from_request(b.get("settings"))?;
    let w = moment_on(b, &birth)?;
    Ok((birth, w))
}

// ---------------------------------------------------------------------------------------------------------------------
// The Mundane form
// ---------------------------------------------------------------------------------------------------------------------

const KINDS: [&str; 12] = ["solar_year", "solar_month", "lunar_year", "lunar_month", "lunar_day", "fortnight", "ardra", "eclipse", "planet_transit",
                           "conjunction", "stationary", "swearing_in"];

/// Combo of the Planetary Transit form: the part of the zodiac -> the parts in a sign, for varga_window.
fn division_parts(name: &str) -> Option<f64> {
    match name {
        "Rasi" => Some(1.0),
        "Nakshatra" => Some(2.25),
        "Navamsa" => Some(9.0),
        _ => {
            let n: i64 = name.strip_prefix("D-")?.parse().ok()?;
            [2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 108, 144].contains(&n).then_some(n as f64)
        }
    }
}

fn eclipse_name(which: &str, kind_of: &str) -> &'static str {
    match (which, kind_of) {
        ("lunar", "total") => "Tot Lun Ecli",
        ("lunar", "partial") => "Part Lun Ecli",
        ("lunar", "penumbral") => "Pen Lun Ecli",
        ("solar", "total") => "Tot Solar Ecli",
        ("local", "total") => "Total Solar Ecli",
        ("solar" | "local", "annular") => "Annular Solar Ecli",
        ("solar" | "local", "partial") => "Part Solar Ecli",
        _ => "Ann Tot S Ecli",
    }
}

fn eclipse_chart(birth: &Birth, cfg: &Config, jd: f64, which: &str, backward: bool, at_max: bool) -> Result<Value> {
    let (kind, place) = if which == "lunar" { ("lunar", None) } else { ("solar", if which == "local" { Some(birth) } else { None }) };
    // a local contact the place does not see comes back as 0
    let moment = |e: &Eclipse| if at_max { e.max_jd } else if e.begin_jd != 0.0 { e.begin_jd } else { e.max_jd };
    let mut e = next_eclipse(jd, kind, place, backward, cfg)?;
    if !backward && moment(&e) <= jd {
        // it stays on an eclipse whose start is already behind; "Next" moves on
        e = next_eclipse(e.max_jd + 1.0, kind, place, false, cfg)?;
    }
    let after = next_eclipse(moment(&e) + 1.0, kind, place, false, cfg)?; // swe_*_eclipse_when from the chart + a day
    chart(birth, moment(&e), moment(&after), eclipse_name(which, e.kind_of), OTHER)
}

/// Stationary Transit Mode: the next (previous) station of Mars .. Ketu and the one after it.
fn stationary(birth: &Birth, cfg: &Config, body: usize, jd: f64, backward: bool) -> Result<Value> {
    if body < 3 {
        return Err(Error::Value("only Mars to Ketu have stations".into()));
    }
    if body >= 8 && cfg.nodes == Nodes::Mean {
        // time_search.retrograde_station would step forever: the mean nodes never turn
        return Err(Error::Value("the mean nodes never change direction; use the true nodes in Preferences".into()));
    }
    let (start, end) = S::retrograde_period(jd, body, !backward, cfg)?;
    chart(birth, start, end, &format!("Retro change ({})", ABBR[body]), OTHER)
}

/// "Treat the current chart as a mundane chart": the same moment, its dasas fitted into the period of effect.
fn swearing_in(birth: &Birth, years: f64, days: f64) -> Result<Value> {
    let span = years * 365.24219 + days;
    if span <= 0.0 {
        return Err(Error::Value("the period of effect must be longer than zero".into()));
    }
    let jd = birth.jd_ut();
    chart(birth, jd, jd + span, "Swearing-in", OTHER)
}

#[allow(clippy::too_many_arguments)]
fn mundane_chart(birth: &Birth, cfg: &Config, s: &Settings, kind: &str, backward: bool, in_mode: bool, body: usize, other: usize, angle: f64,
                 division: &str, eclipse: &str, at_max: bool, years: f64, days: f64) -> Result<Value> {
    let mut jd = birth.jd_ut();
    let lunar_def = 2 * s.int("lunar_month_kind") + i64::from(s.bool("lunar_tropical")); // LunarYrDef
    if in_mode {
        jd += if backward { -STEP } else { STEP };
    }
    match kind {
        "eclipse" => return eclipse_chart(birth, cfg, jd, eclipse, backward, at_max),
        "stationary" => return stationary(birth, cfg, body, jd, backward),
        "swearing_in" => return swearing_in(birth, years, days),
        _ => {}
    }
    let title;
    let find: Box<dyn Fn(f64, bool) -> Result<f64> + '_> = match kind {
        "planet_transit" => {
            let parts = division_parts(division).ok_or_else(|| Error::Invalid("division: not a division".into()))?;
            title = format!("{division} change ({})", ABBR[body]);
            Box::new(move |j, back| {
                let (since, until) = S::varga_window(j, body, parts, cfg, Some(birth))?;
                Ok(if back { j - since } else { j + until })
            })
        }
        "conjunction" => {
            if body == other {
                return Err(Error::Value("choose two different bodies".into()));
            }
            title = format!("{}-{} {}", ABBR[body], ABBR[other], if angle == 180.0 { "Opp" } else { "Conj" }); // any other angle too
            let target = py::rem(angle, 360.0);
            Box::new(move |j, back| S::longitude_event(j, body, target, Some(other), Mode::Diff, back, cfg, Some(birth), None))
        }
        "solar_year" => {
            title = "Solar Month".into(); // the New Year chart's name in this list
            let (sign, trop) = (s.int("solar_year_sign"), s.bool("solar_tropical"));
            Box::new(move |j, b| S::solar_year(j, b, sign, trop, cfg))
        }
        "solar_month" => {
            title = "Solar Month".into();
            let trop = s.bool("solar_tropical");
            Box::new(move |j, b| S::solar_month(j, b, trop, cfg))
        }
        "lunar_year" => {
            title = "Lunar Year".into();
            let sign = s.int("lunar_year_sign");
            Box::new(move |j, b| S::lunar_year(j, b, lunar_def, sign, cfg))
        }
        "lunar_month" => {
            title = "Lunar Month".into();
            Box::new(move |j, b| S::lunar_month(j, b, lunar_def, cfg))
        }
        "lunar_day" => {
            title = "Lunar Day".into();
            Box::new(move |j, b| S::lunar_day(j, b, cfg))
        }
        "fortnight" => {
            title = "Fortnight Chart".into();
            Box::new(move |j, b| S::fortnight(j, b, cfg))
        }
        _ => {
            title = "Meteorological Yr".into(); // ardra
            Box::new(move |j, b| S::reaches(j, 1, 200.0 / 3.0, b, cfg, None))
        }
    };
    let start = find(jd, backward)?;
    chart(birth, start, find(start + STEP, false)?, &title, OTHER)
}

/// POST /api/modes/mundane (MundaneReq): a button of the Mundane form, the event before or after the current chart.
pub fn mundane(req: &Request) -> Result<Value> {
    let b = body(req)?;
    name_ok(&b)?;
    let kind = b.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)).ok_or_else(|| Error::Invalid("kind: not a mundane chart".into()))?.to_string();
    let backward = field(&b, "backward", coerce::boolean, true, |_| true)?;
    let in_mode = field(&b, "in_mode", coerce::boolean, false, |_| true)?;
    let body_ = field(&b, "body", coerce::int, 1, |x| (0..=9).contains(x))? as usize;
    let other = field(&b, "other", coerce::int, 7, |x| (0..=9).contains(x))? as usize;
    let angle = field(&b, "angle", coerce::float, 0.0, |x| (0.0..360.0).contains(x))?;
    let division = field(&b, "division", |v| v.as_str().map(str::to_string), "Rasi".into(), |d| division_parts(d).is_some())?;
    let eclipse = field(&b, "eclipse", |v| v.as_str().map(str::to_string), "lunar".into(), |e| ["lunar", "solar", "local"].contains(&e.as_str()))?;
    let at_max = field(&b, "at_max", coerce::boolean, false, |_| true)?;
    let years = field(&b, "years", coerce::float, 1.0, |x| *x >= 0.0)?;
    let days = field(&b, "days", coerce::float, 0.0, |x| *x >= 0.0)?;
    let c = super::found(ctx::from_body(&b))?;
    found_or_overflow(mundane_chart(&c.birth, &c.cfg, &c.s, &kind, backward, in_mode, body_, other, angle, &division, &eclipse, at_max, years, days))
}

/// POST /api/modes/angular_return (AngularReq): the moment bodies a and b (1 Sun .. 9 Ketu) are again as far apart as at
/// birth, from the moment typed into the form.
pub fn angular_return(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let a = field(&b, "a", coerce::int, 1, |x| (1..=9).contains(x))? as usize;
    let bb = field(&b, "b", coerce::int, 2, |x| (1..=9).contains(x))? as usize;
    let backward = field(&b, "backward", coerce::boolean, false, |_| true)?;
    let (_, w) = form_moment(&b)?;
    let c = super::found(ctx::from_body(&b))?;
    found_or_overflow((|| {
        if a == bb {
            return Err(Error::Value("choose two different bodies".into()));
        }
        let pos = planet_positions(c.birth.jd_ut(), &c.cfg, None, false)?;
        let lon = |p: usize| pos.iter().find(|(n, _)| *n == S::NAMES[p]).map_or(0.0, |(_, x)| x.lon);
        let target = py::rem(lon(a) - lon(bb), 360.0);
        let (t1, t2) = S::event_period(w.jd_ut(), a, target, Some(bb), Mode::Diff, backward, &c.cfg, None)?;
        chart(&c.birth, t1, t2, &format!("Ang Ret {}-{}", ABBR[a], ABBR[bb]), OTHER)
    })())
}

// ---------------------------------------------------------------------------------------------------------------------
// Special Search
// ---------------------------------------------------------------------------------------------------------------------

/// When `body`'s longitude in D-`division` reaches `goal`: steps of a sixth of the smallest part at the body's speed, then
/// bisection on the jump over the goal. A part's end jumps by up to 360 degrees; a crossing is a small move only.
#[allow(clippy::too_many_arguments)]
fn varga_event(jd: f64, body: usize, goal: f64, division: i64, backward: bool, cfg: &Config, birth: &Birth, opt: &VargaOptions) -> Result<f64> {
    let lon = S::body_longitude(body, cfg, Some(birth))?;
    let f = |j: f64| -> Result<f64> { V::varga_longitude(lon.at(j)?, division, opt) };
    let speed = if body != 0 {
        let s = body_place(&mut swisseph::lock(), jd, cfg, None, S::NAMES[body.max(1)])?.speed.abs();
        if 0.02 > s { 0.02 } else { s }
    } else {
        360.0
    };
    let step = (if backward { -1.0 } else { 1.0 }) * (30.0 / division as f64 / 6.0) / speed;
    let gap = |x: f64| py::rem(x - goal + 180.0, 360.0) - 180.0;
    let (mut a, mut ga) = (jd, gap(f(jd)?));
    let limit = 366.0 * 30.0 / step.abs();
    let mut n = 0.0;
    while n < limit {
        let mut b = a + step;
        let gb = gap(f(b)?);
        if ga * gb <= 0.0 && (ga - gb).abs() < 90.0 {
            for _ in 0..50 {
                let m = (a + b) / 2.0;
                let gm = gap(f(m)?);
                if ga * gm <= 0.0 {
                    b = m;
                } else {
                    (a, ga) = (m, gm);
                }
            }
            return Ok((a + b) / 2.0);
        }
        (a, ga) = (b, gb);
        n += 1.0;
    }
    Err(Error::Value("no such moment within 30 years".into()))
}

/// POST /api/modes/special_search (SearchReq): `body` exactly `offset` degrees behind or ahead of a natal planet or
/// sahama, or the start of a sign, in D-`division`, before or after the moment typed into the form.
pub fn special_search(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let body_ = field(&b, "body", coerce::int, 5, |x| (0..=9).contains(x))? as usize;
    let offset = field(&b, "offset", coerce::float, 0.0, |x| (0.0..360.0).contains(x))?;
    let ahead = field(&b, "ahead", coerce::boolean, false, |_| true)?;
    let target = field(&b, "target", |v| v.as_str().map(str::to_string), "saham".into(), |t| ["planet", "saham", "sign"].contains(&t.as_str()))?;
    let top = match target.as_str() {
        "planet" => 9,
        "sign" => 11,
        _ => 35,
    };
    let value = field(&b, "value", coerce::int, 0, |x| (0..=top).contains(x))?;
    let backward = field(&b, "backward", coerce::boolean, true, |_| true)?;
    let division = field(&b, "division", coerce::int, 1, |x| V::DIVISIONS.contains(x))?;
    let (_, w) = form_moment(&b)?;
    let c = super::found(ctx::from_body(&b))?;
    found_or_overflow((|| {
        let mut lon = match target.as_str() {
            "planet" => c.nine()[value as usize],
            "saham" => {
                let nine = c.nine();
                let is_day = day_lords(&mut swisseph::lock(), &c.birth, &c.cfg, true, 0, 1)?["is_day"].as_bool().unwrap_or(true);
                sahams::saham_longitudes(&nine[..8], is_day)[value as usize]
            }
            _ => value as f64 * 30.0,
        };
        let jd_from = w.jd_ut();
        if division != 1 {
            let opt = c.varga_options();
            if target != "sign" {
                lon = V::varga_longitude(lon, division, &opt)?;
            }
            let goal = py::rem(lon + if ahead { offset } else { -offset }, 360.0);
            let start = varga_event(jd_from, body_, goal, division, backward, &c.cfg, &c.birth, &opt)?;
            let end = varga_event(start + STEP, body_, goal, division, false, &c.cfg, &c.birth, &opt)?;
            return chart(&c.birth, start, end, "Transit Search", OTHER);
        }
        let goal = py::rem(lon + if ahead { offset } else { -offset }, 360.0);
        let find = |j: f64, back: bool| S::reaches(j, body_, goal, back, &c.cfg, Some(&c.birth));
        let start = find(jd_from, backward)?;
        chart(&c.birth, start, find(start + STEP, false)?, "Transit Search", OTHER)
    })())
}

/// GET /api/sahams: the sahamas in the order of saham_longitudes' results.
pub fn sahams_list(_req: &Request) -> Result<Value> {
    Ok(json!(sahams::SAHAMA_NAMES.iter().rev().collect::<Vec<_>>()))
}

// ---------------------------------------------------------------------------------------------------------------------
// The modes that move or mark the chart
// ---------------------------------------------------------------------------------------------------------------------

/// POST /api/modes/transit (TransitModeReq): the chart at the moment typed into the form, its dasas the natal ones.
pub fn transit(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let raw = b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?;
    // a mode's moved chart keeps its adjust (BirthIn.model_copy), dumped as pydantic dumps it
    let adjust = match crate::birth::parse(raw)?.adjust {
        Value::Null => Value::Null,
        a => ctx::adjust_in(&a)?.dump(),
    };
    let (_, w) = form_moment(&b)?;
    let start = when(&w).map_err(|e| match e {
        Error::Value(m) => Error::Internal(m), // not under _found: the Python's 500
        e => e,
    })?;
    let mut birth = crate::birth::to_json(&w);
    birth.as_object_mut().expect("a birth").insert("adjust".into(), adjust);
    Ok(json!({"title": "Transit", "natal_dasas": true, "start": start.isoformat(), "birth": birth}))
}

/// The Prasna Lagna of number `n` (workflows.prasna_lagna; docs/SOURCES.md section 14): "108" the middle of navamsa n,
/// "249" the start of KP sub n (KSK), "nadi" the middle of the unequal nadi n of 1800.
fn prasna_lagna(kind: &str, n: i64) -> f64 {
    match kind {
        "108" => ((n - 1).div_euclid(9)) as f64 * 30.0 + (((n - 1).rem_euclid(9)) as f64 + 0.5) * 10.0 / 3.0,
        "249" => kp_249_starts()[(n - 1) as usize],
        _ => {
            let (sign, i) = ((n - 1).div_euclid(150), (n - 1).rem_euclid(150) as usize);
            let bounds = &crate::vargas_tables::D150_BOUNDS;
            let next = if i + 1 < bounds.len() { bounds[i + 1] } else { 15120 };
            sign as f64 * 30.0 + (bounds[i] + next) as f64 / 1008.0
        }
    }
}

/// kp_astrology.KP_249_TABLE's starts: each nakshatra cut in Vimshottari proportions from its lord, a sub that crosses a
/// sign split in two (KSK vol. I).
fn kp_249_starts() -> Vec<f64> {
    const YEARS: [f64; 9] = [7.0, 20.0, 6.0, 10.0, 7.0, 18.0, 16.0, 19.0, 17.0]; // Ketu, Venus, Sun, Moon, Mars, Rahu, Jupiter, Saturn, Mercury
    let span = 360.0 / 27.0;
    let mut out = Vec::with_capacity(249);
    for nak in 0..27 {
        let mut curr = nak as f64 * span;
        for step in 0..9 {
            let sub_end = curr + (YEARS[(nak + step) % 9] / 120.0) * span;
            let boundary = (py::floordiv(curr, 30.0) as i64 + 1) as f64 * 30.0;
            out.push(curr);
            if curr < boundary - 1e-6 && sub_end > boundary + 1e-6 {
                out.push(boundary);
            }
            curr = sub_end;
        }
    }
    out
}

/// POST /api/modes/prasna (PrasnaReq): the chart keeps its moment; the number fixes the Prasna Lagna, a body of its own
/// or in place of the lagna; the dasas the natal ones unless compressed into `years` and `days`.
pub fn prasna(req: &Request) -> Result<Value> {
    let b = body(req)?;
    name_ok(&b)?;
    let kind = b.get("kind").and_then(Value::as_str).filter(|k| ["108", "249", "nadi"].contains(k)).ok_or_else(|| Error::Invalid("kind: 108, 249 or nadi".into()))?;
    let n = b.get("n").and_then(coerce::int).ok_or_else(|| Error::Invalid("n: a whole number".into()))?;
    let replace = field(&b, "replace", coerce::boolean, false, |_| true)?;
    let years = field(&b, "years", coerce::float, 0.0, |x| *x >= 0.0)?;
    let days = field(&b, "days", coerce::float, 0.0, |x| *x >= 0.0)?;
    // the birth without its adjust (BirthIn.data): a Prasna chart of a mode's chart starts from its moment
    let birth = crate::birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?.birth;
    Settings::from_request(b.get("settings"))?;
    found_or_overflow((|| {
        let (top, title) = match kind {
            "108" => (108, "Prasna-108"),
            "249" => (249, "Prasna-249"),
            _ => (1800, "Nadi Prasna"),
        };
        if !(1..=top).contains(&n) {
            return Err(Error::Value(format!("enter a number from 1 to {top}")));
        }
        let title = format!("{title} ({n})");
        let lon = prasna_lagna(kind, n);
        let start = when(&birth)?;
        let mut bj = crate::birth::to_json(&birth);
        bj.as_object_mut().expect("a birth").insert("adjust".into(), json!({(if replace { "lagna" } else { "prasna_lagna" }): lon}));
        let mut out = Map::new();
        out.insert("title".into(), json!(title));
        out.insert("natal_dasas".into(), json!(true));
        out.insert("start".into(), json!(start.isoformat()));
        out.insert("birth".into(), bj);
        let span = years * 365.24219 + days;
        if span > 0.0 {
            out.insert("natal_dasas".into(), json!(false));
            out.insert("end".into(), json!(start.plus(crate::pydt::days(span)?)?.isoformat()));
            out.insert("event".into(), json!({"kind": OTHER, "name": title, "span_days": span}));
        }
        Ok(Value::Object(out))
    })())
}

/// POST /api/modes/nisheka: the conception chart (BPHS 4.25-30; workflows.nisheka_moment), its dasas fitted into its count
/// of days. Days before birth = the whole degrees between Maandi and Saturn in their signs + the arc from the 1st to the
/// 9th cusp (240) + the Moon's degrees in its sign when the lagna's lord is in the invisible half + 28.5, as 360-day years.
pub fn nisheka(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let c = super::found(ctx::from_body(&b))?;
    found_or_overflow((|| {
        let mandi = c.ch.special.as_ref().and_then(|sp| sp.upagrahas.iter().find(|x| x.0 == "Mandi")).map_or(0.0, |x| x.1);
        let (saturn, moon, lagna) = (c.lon("Saturn"), c.lon("Moon"), c.ch.lagna_lon);
        let mut x = (py::rem(mandi, 30.0) - py::rem(saturn, 30.0)).trunc().abs() + 240.0;
        const SIGN_LORDS: [usize; 12] = [3, 6, 4, 2, 1, 4, 6, 3, 5, 7, 7, 5];
        let lord = SIGN_LORDS[py::index(lagna, 30.0).rem_euclid(12) as usize];
        if py::rem(c.lon(crate::api::ctx::PLANETS[lord - 1]) - lagna, 360.0) < 180.0 {
            x += py::rem(moon, 30.0);
        }
        let days = x + 28.5;
        let start = c.birth.jd_ut() - days * 360.0 / 365.0;
        chart(&c.birth, start, start + (c.birth.jd_ut() - start) * 365.0 / 360.0, "Nisheka/Adhana", OTHER)
    })())
}

/// POST /api/modes/lifecycle (LifecycleReq): the chart `n` lifecycles (144 years by default) on or back, a birth chart of
/// its own (a convention, no verse).
pub fn lifecycle(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let n = field(&b, "n", coerce::int, 1, |x| *x == 1 || *x == -1)?;
    let c = super::found(ctx::from_body(&b))?;
    found_or_overflow((|| {
        let definition = if c.s.str("lifecycle_kind").eq_ignore_ascii_case("TITHI") { 4 } else { 3 };
        let t = Clock::of(&c.birth, &c.cfg, definition, 0.0)?.date(n as f64 * c.s.float("lifecycle_years"))?;
        let moved = at(&c.birth, &t);
        Ok(json!({"title": format!("Natal Chart (cycle {})", n + 1), "birth": crate::birth::to_json(&moved), "start": when(&moved)?.isoformat()}))
    })())
}

/// POST /api/chart/move_lagna (MoveLagnaReq): "Change birthtime to move lagna to the next / previous sign", the moment
/// a minute past the lagna's sign change (charts.move_lagna).
pub fn move_lagna(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let forward = b.get("forward").and_then(coerce::boolean).ok_or_else(|| Error::Invalid("forward: a boolean".into()))?;
    let c = super::found(ctx::from_body(&b))?;
    found_or_overflow((|| {
        let (since, until) = S::varga_window(c.birth.jd_ut(), 0, 1.0, &c.cfg, Some(&c.birth))?;
        let jd = c.birth.jd_ut() + if forward { until + 1.0 / 1440.0 } else { -since - 1.0 / 1440.0 };
        let moved = local(&c.birth, jd);
        Ok(json!({"birth": crate::birth::to_json(&moved), "start": when(&moved)?.isoformat()}))
    })())
}
