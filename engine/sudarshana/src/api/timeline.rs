//! POST /api/timeline: the Calendar tab's year of the sky (server/timeline.py): the Barhaspatya samvatsara, every
//! graha's signs, retrogressions, gandanta passages, combustion, conjunctions and eclipses (the Moon only in the signs:
//! anywhere else it would swamp the year).

use serde_json::{json, Map, Value};

use super::{body, ctx, found, Request};
use crate::coerce;
use crate::ephemeris::{jd_to_calendar, julian_day_ut, next_eclipse, Birth, Config};
use crate::error::{Error, Result};
use crate::natal::is_combust;
use crate::py;
use crate::search::Sky;

const BODIES: [&str; 11] = ["Sun", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu", "Uranus", "Neptune", "Pluto"];
/// is_combust's numbering, from 1
const POINTS: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
/// the nodes' wobble is no retrogression
const STATIONS: [&str; 8] = ["Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune", "Pluto"];
const HEAVY: [&str; 4] = ["Jupiter", "Saturn", "Rahu", "Ketu"];
const SLOW: [&str; 8] = ["Jupiter", "Saturn", "Rahu", "Ketu", "Mars", "Uranus", "Neptune", "Pluto"];
/// the last navamsa of a water sign and the first of the fire sign after it
const GANDANTA: f64 = 360.0 / 108.0;
const MINUTE: f64 = 1.0 / 1440.0;
const SIGNS: [&str; 12] = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius",
                           "Pisces"];

// Barhaspatya samvatsara: a 30 deg step of Surya Siddhanta's mean Jupiter, 364,220 revolutions in 1,577,917,828 days from
// Kali (Ujjain midnight). Offset 25 names VS 2080-2083 Nala, Pingala, Kalayukta, Siddharthi at Mesha Sankranti, as North
// India does.
const KALI: f64 = 588465.5 - 75.77 / 360.0;
const JOVIAN_YEAR: f64 = 1577917828.0 / (364220.0 * 12.0);
const OFFSET: i64 = 25;

pub(crate) fn iso(jd: f64, tz: f64) -> String {
    let (y, m, d, h) = jd_to_calendar(jd + tz / 24.0, true);
    let mi = (h * 60.0).round_ties_even() as i64;
    if mi < 1440 {
        format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}", mi / 60, mi % 60)
    } else {
        iso(jd + MINUTE, tz)
    }
}

fn samvatsaras(jd0: f64, jd1: f64, tz: f64) -> Vec<Value> {
    let mut out = Vec::new();
    let mut n = ((jd0 - KALI) / JOVIAN_YEAR).floor() as i64;
    while KALI + n as f64 * JOVIAN_YEAR < jd1 {
        let s = KALI + n as f64 * JOVIAN_YEAR;
        let k = (n + OFFSET).rem_euclid(60);
        out.push(json!({"name": crate::data::string("samvatsaras", k as usize), "number": k + 1, "start": iso(s, tz),
                        "end": iso(s + JOVIAN_YEAR, tz)}));
        n += 1;
    }
    out
}

pub(crate) fn in_gandanta(lon: f64) -> bool {
    let x = py::rem(lon, 120.0);
    x >= 120.0 - GANDANTA || x < GANDANTA
}

fn sign_of(lon: f64) -> &'static str {
    SIGNS[(py::floordiv(lon, 30.0) as i64).rem_euclid(12) as usize]
}

/// timeline.where: a longitude's sign, degrees in it and nakshatra.
fn place(lon: f64) -> Map<String, Value> {
    let nak = (py::floordiv(lon, 360.0 / 27.0) as i64).rem_euclid(27) as usize;
    let mut m = Map::new();
    m.insert("sign".into(), json!(sign_of(lon)));
    m.insert("deg".into(), json!(py::rem(lon, 30.0)));
    m.insert("nakshatra".into(), json!(crate::data::string("nakshatras", nak)));
    m
}

/// The moment in [lo, hi] where state(jd) flips, to the minute.
fn refine(mut lo: f64, mut hi: f64, state: &dyn Fn(f64) -> Result<i64>) -> Result<f64> {
    let s0 = state(lo)?;
    while hi - lo > MINUTE / 2.0 {
        let m = 0.5 * (lo + hi);
        if state(m)? == s0 {
            lo = m;
        } else {
            hi = m;
        }
    }
    Ok(hi)
}

/// Where a run of [`spans`] began: before the year, not yet, or at a moment.
#[derive(Clone, Copy)]
enum Start {
    Before,
    No,
    At(f64),
}

type Label<'a> = dyn Fn(f64, f64) -> Result<Map<String, Value>> + 'a;

struct Year<'a> {
    sky: Sky<'a>,
    days: Vec<f64>,
    jd0: f64,
    jd1: f64,
    tz: f64,
}

impl Year<'_> {
    /// Runs of days where state(jd) is true; from/to None when the run goes past the year's ends.
    fn spans(&self, state: &dyn Fn(f64) -> Result<bool>, label: &Label) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        let mut start = if state(self.jd0)? { Start::Before } else { Start::No };
        let mut prev = self.jd0;
        let from = |s: Start| match s {
            Start::At(t) => json!(iso(t, self.tz)),
            _ => Value::Null,
        };
        let begun = |s: Start| match s {
            Start::At(t) => t,
            _ => self.jd0,
        };
        for &d in &self.days[1..] {
            let (now, was) = (state(d)?, state(prev)?);
            if now != was {
                let t = refine(prev, d, &|j| Ok(i64::from(state(j)?)))?;
                if now {
                    start = Start::At(t);
                } else {
                    let mut row = label(begun(start), t)?;
                    row.insert("from".into(), from(start));
                    row.insert("to".into(), json!(iso(t, self.tz)));
                    out.push(Value::Object(row));
                    start = Start::No;
                }
            }
            prev = d;
        }
        if !matches!(start, Start::No) {
            let mut row = label(begun(start), self.jd1)?;
            row.insert("from".into(), from(start));
            row.insert("to".into(), Value::Null);
            out.push(Value::Object(row));
        }
        Ok(out)
    }

    fn combust(&self, j: f64, b: &str, classical: bool) -> Result<bool> {
        let mut lons = vec![0.0];
        let mut retro = vec![false];
        for x in POINTS {
            let p = self.sky.place(j, x)?;
            lons.push(p.lon);
            retro.push(p.speed < 0.0);
        }
        let i = POINTS.iter().position(|x| *x == b).expect("a point") + 1;
        Ok(is_combust(i, &lons, &retro, true, classical))
    }
}

/// timeline.year: one calendar year of the sky in the chart's zone.
pub fn year(birth: &Birth, cfg: &Config, y: i32, classical: bool) -> Result<Value> {
    let tz = birth.tz_east_hours;
    let jd0 = julian_day_ut(y, 1, 1, 0.0, true) - tz / 24.0;
    let jd1 = julian_day_ut(y + 1, 1, 1, 0.0, true) - tz / 24.0;
    let mut days: Vec<f64> = (0..(jd1 - jd0).ceil() as i64 + 1).map(|i| jd0 + i as f64).collect();
    *days.last_mut().expect("days") = jd1;
    let yr = Year { sky: Sky::new(cfg, Some(birth)), days, jd0, jd1, tz };
    let sky = &yr.sky;
    let days = &yr.days;

    // the Surya Siddhanta model has no Uranus, Neptune or Pluto (an engine change after the port: the Python's KeyError, 500)
    let bodies: Vec<&str> = BODIES.iter().copied().filter(|b| cfg.siddhanta != 1 || !["Uranus", "Neptune", "Pluto"].contains(b)).collect();
    let (mut signs, mut retro, mut gandanta, mut combustion) = (Map::new(), Map::new(), Map::new(), Map::new());
    for b in std::iter::once("Moon").chain(bodies.iter().copied()) {
        let lon = |j: f64| sky.lon(j, b);
        let sign = |j: f64| -> Result<i64> { Ok(py::floordiv(lon(j)?, 30.0) as i64) };
        // a sign is a run of the same sign index; retrograde: the sign was entered moving backwards (the nodes too)
        let (mut rows, mut cur, mut start, mut back) = (Vec::new(), sign(jd0)?, None::<f64>, false);
        for w in days.windows(2) {
            let (d0, d1) = (w[0], w[1]);
            if sign(d1)? != cur {
                let t = refine(d0, d1, &sign)?;
                rows.push(json!({"sign": SIGNS[cur as usize], "from": start.map(|s| iso(s, tz)), "to": iso(t, tz), "retrograde": back}));
                cur = sign(d1)?;
                start = Some(t);
                back = (STATIONS.contains(&b) || b == "Rahu" || b == "Ketu") && sky.place(t, b)?.speed < 0.0;
            }
        }
        rows.push(json!({"sign": SIGNS[cur as usize], "from": start.map(|s| iso(s, tz)), "to": null, "retrograde": back}));
        signs.insert(b.into(), Value::Array(rows));
        if b == "Moon" {
            continue;
        }
        if STATIONS.contains(&b) {
            let label = |s: f64, e: f64| -> Result<Map<String, Value>> {
                let (ps, pe) = (place(lon(s)?), place(lon(e)?));
                let mut m = Map::new();
                m.insert("sign_from".into(), ps["sign"].clone());
                m.insert("sign_to".into(), pe["sign"].clone());
                m.insert("nak_from".into(), ps["nakshatra"].clone());
                m.insert("nak_to".into(), pe["nakshatra"].clone());
                Ok(m)
            };
            retro.insert(b.into(), Value::Array(yr.spans(&|j| Ok(sky.place(j, b)?.speed < 0.0), &label)?));
        }
        let label = |s: f64, _e: f64| -> Result<Map<String, Value>> {
            let k = py::floordiv(py::rem(lon(s)? + GANDANTA, 360.0), 120.0) as i64;
            let mut m = Map::new();
            m.insert("where".into(), json!(format!("{}–{}", SIGNS[(k * 4 + 11).rem_euclid(12) as usize], SIGNS[(k * 4).rem_euclid(12) as usize])));
            Ok(m)
        };
        let g = yr.spans(&|j| Ok(in_gandanta(lon(j)?)), &label)?;
        if !g.is_empty() {
            gandanta.insert(b.into(), Value::Array(g));
        }
        if ["Mars", "Mercury", "Jupiter", "Venus", "Saturn"].contains(&b) {
            // the grahas shown combust (the Moon's monthly one would swamp the strip)
            let label = |s: f64, e: f64| -> Result<Map<String, Value>> {
                let mut m = Map::new();
                m.insert("sign_from".into(), json!(sign_of(lon(s)?)));
                m.insert("sign_to".into(), json!(sign_of(lon(e)?)));
                Ok(m)
            };
            let c = yr.spans(&|j| yr.combust(j, b, classical), &label)?;
            if !c.is_empty() {
                combustion.insert(b.into(), Value::Array(c));
            }
        }
    }

    let mut conj: Vec<(String, Value)> = Vec::new();
    for (i, &a) in bodies.iter().enumerate() {
        for &b in &bodies[i + 1..] {
            if (a == "Rahu" && b == "Ketu") || (a == "Ketu" && b == "Rahu") {
                continue;
            }
            let sep = |j: f64| -> Result<f64> { Ok(py::rem(sky.lon(j, a)? - sky.lon(j, b)? + 180.0, 360.0) - 180.0) };
            for w in days.windows(2) {
                let (d0, d1) = (w[0], w[1]);
                let (s0, s1) = (sep(d0)?, sep(d1)?);
                if (s0 < 0.0) != (s1 < 0.0) && (s0 - s1).abs() < 90.0 {
                    // through 0 deg, not the +-180 deg wrap
                    let t = refine(d0, d1, &|j| Ok(i64::from(sep(j)? < 0.0)))?;
                    let lon = sky.lon(t, a)?;
                    let at = iso(t, tz);
                    let mut m = Map::new();
                    m.insert("at".into(), json!(at));
                    m.insert("bodies".into(), json!([a, b]));
                    m.extend(place(lon));
                    m.insert("gandanta".into(), json!(in_gandanta(lon)));
                    let major = HEAVY.contains(&a) || HEAVY.contains(&b) || (SLOW.contains(&a) && SLOW.contains(&b));
                    m.insert("major".into(), json!(major));
                    conj.push((at, Value::Object(m)));
                }
            }
        }
    }
    conj.sort_by(|x, y| x.0.cmp(&y.0));

    let mut eclipses: Vec<(String, Value)> = Vec::new();
    for (jd, kind, kind_of) in eclipses_of(jd0, jd1) {
        let sun = sky.lon(jd, "Sun")?;
        let lon = if kind == "solar" { sun } else { py::rem(sun + 180.0, 360.0) };
        let node = if (py::rem(lon - sky.lon(jd, "Rahu")? + 180.0, 360.0) - 180.0).abs() < 90.0 { "Rahu" } else { "Ketu" };
        let at = iso(jd, tz);
        let mut m = Map::new();
        m.insert("at".into(), json!(at));
        m.insert("kind".into(), json!(kind));
        m.insert("type".into(), json!(kind_of));
        m.extend(place(lon));
        m.insert("gandanta".into(), json!(in_gandanta(lon)));
        m.insert("node".into(), json!(node));
        eclipses.push((at, Value::Object(m)));
    }
    eclipses.sort_by(|x, y| x.0.cmp(&y.0));

    Ok(json!({"year": y, "samvatsaras": samvatsaras(jd0, jd1, tz), "signs": signs, "retrograde": retro, "gandanta": gandanta,
              "combustion": combustion, "conjunctions": conj.into_iter().map(|c| c.1).collect::<Vec<_>>(),
              "eclipses": eclipses.into_iter().map(|e| e.1).collect::<Vec<_>>()}))
}

/// finance._eclipses' moments: every solar, then every lunar eclipse whose greatest moment is in [jd0, jd1] (the
/// Swiss Ephemeris' searches over the whole Earth; a search that fails ends its kind's list, as the Python's).
pub fn eclipses_of(jd0: f64, jd1: f64) -> Vec<(f64, &'static str, &'static str)> {
    let mut out = Vec::new();
    let cfg = Config::default();
    for kind in ["solar", "lunar"] {
        let mut j = jd0;
        for _ in 0..40 {
            let Ok(e) = next_eclipse(j, kind, None, false, &cfg) else { break };
            if e.max_jd > jd1 {
                break;
            }
            if e.max_jd >= jd0 {
                out.push((e.max_jd, e.kind, e.kind_of));
            }
            j = e.max_jd + 1.0 / 24.0;
        }
    }
    out
}

/// POST /api/timeline (TimelineReq: a chart and a year, 1800 to 2400).
pub fn timeline(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let y = b.get("year").and_then(coerce::int).filter(|y| (1800..=2400).contains(y))
        .ok_or_else(|| Error::Invalid("year: a whole number from 1800 to 2400".into()))?;
    let c = super::found(ctx::from_body(&b))?;
    found(year(&c.birth, &c.cfg, y as i32, c.s.bool("combustion_classical")))
}
