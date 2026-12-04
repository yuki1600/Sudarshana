//! The Dasas tab (server/app/dasa_routes.py, server/service.py `dasa`): GET /api/dasas (the 49 dasas) and POST
//! /api/dasa (a level of one dasa's periods), and the dasa commands; the dasa of a derived chart (`event`, `natal`) is
//! fitted to the event's span.

use serde_json::{json, Map, Value};

use super::{body, ctx, found, Request};
use crate::coerce;
use crate::dasa::events::{self, Event};
use crate::dasa::{catalogue, transit, Clock, DasaChart, SIGN_ABBR};
use crate::ephemeris::{jd_to_calendar, julian_day_ut};
use crate::pydt::DateTime;
use crate::error::{Error, Result};
use crate::jchart::JChart;
use crate::strength::{self, Typed};

/// server/settings.py YEARS: the year definitions as the answer names them.
fn year_name(definition: i64) -> &'static str {
    match definition {
        0 => "Mean tropical solar year (365.24219 days)",
        7 => "True tropical solar year (Sun traversing 360 deg tropically)",
        6 => "Mean sidereal solar year (365.256364 days)",
        3 => "True sidereal solar year (Sun traversing 360 deg sidereally)",
        1 => "Savana year (360 days)",
        4 => "Year with 360 tithis",
        _ => "User defined year (n days)",
    }
}

/// The chart the dasas read (service._dasa: settings.jchart with the day's lords by the settings' day definitions).
pub(super) fn dasa_chart(c: &ctx::Ctx) -> Result<DasaChart> {
    let jc = JChart::with_options(&c.ch, &c.varga_options())?;
    let day = {
        let mut sw = swisseph::lock();
        crate::ephemeris::day_lords(&mut sw, &c.birth, &c.cfg, c.s.bool("kaala_day_night_separate"), c.s.int("weekday_definition"),
                                    c.s.int("mahakala_definition"))?
    };
    Ok(DasaChart::new(jc, &c.ch, day, c.nakshatra_correction))
}

/// POST /api/dasa/best: the nakshatra dasa that suits the chart best (service.best_dasa).
pub fn best(req: &Request) -> Result<Value> {
    let c = ctx::from_body(&body(req)?)?;
    let dc = dasa_chart(&c)?;
    let sb = {
        let mut sw = swisseph::lock();
        crate::shadbala::chart_shadbala(&mut sw, &c.birth, &c.ch, &c.cfg)?
    };
    let mut retrograde = vec![false];
    retrograde.extend(ctx::PLANETS.iter().map(|p| c.retrograde(p)));
    let mut percent = vec![0.0];
    percent.extend(sb.planets[..7].iter().map(|(_, m)| m["percent"].as_f64().unwrap_or(0.0)));
    Ok(crate::dasa::conditional::best_dasa(&dc, &retrograde, c.s.bool("combustion_by_motion"), &percent, c.s.bool("combustion_classical")))
}

/// GET /api/dasas
pub fn dasas(_req: &Request) -> Result<Value> {
    Ok(catalogue::listing())
}

/// An optional whole number of a typed strength (None as Python's `is not None` reads it); anything else is the Python's.
fn typed_int(v: Option<&Value>) -> Result<Option<i64>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) if n.is_i64() => Ok(n.as_i64()),
        Some(_) => Err(Error::NotPorted("a typed strength that isn't a whole number")),
    }
}

/// The six per-pair entries of `stronger` and `exception` (an empty list counts as none, as Python's truthiness).
fn typed_six(v: Option<&Value>) -> Result<Option<[Option<i64>; 6]>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) if a.is_empty() => Ok(None),
        Some(Value::Array(a)) if a.len() == 6 => {
            let mut out = [None; 6];
            for (o, x) in out.iter_mut().zip(a) {
                *o = typed_int(Some(x))?;
            }
            Ok(Some(out))
        }
        Some(_) => Err(Error::NotPorted("typed strengths that aren't six entries")),
    }
}

/// What a rasi dasa's Options typed over the strengths (`per_dasa[key].typed`, sign_strength `typed_strengths`).
fn typed_of(v: Option<&Value>) -> Result<Option<Typed>> {
    let o = match v {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Object(o)) if o.is_empty() => return Ok(None),
        Some(Value::Object(o)) => o,
        Some(_) => return Err(Error::NotPorted("typed strengths that aren't an object")),
    };
    let lord = |k: &str| -> Result<Option<usize>> {
        match typed_int(o.get(k))? {
            None => Ok(None),
            Some(l @ 0..=9) => Ok(Some(l as usize)),
            Some(_) => Err(Error::NotPorted("a typed co-lord that isn't a point")),
        }
    };
    Ok(Some(Typed {
        aq: lord("aq")?,
        sc: lord("sc")?,
        start: typed_int(o.get("start"))?,
        start_exception: typed_int(o.get("start_exception"))?,
        stronger: typed_six(o.get("stronger"))?,
        exception: typed_six(o.get("exception"))?,
    }))
}

/// service._typed: the dasa's typed strengths; its Ayur Narayana (option 3) has Rahu exalted in Taurus and Ketu in
/// Leo (debilitated in Scorpio and Aquarius) for the rest of the request.
fn typed(s: &crate::settings::Settings, key: &str) -> Result<Option<Typed>> {
    let per = s.per_dasa.get(key).and_then(Value::as_object);
    let get = |k: &str| per.and_then(|p| p.get(k));
    if get("option").is_some_and(|o| !o.is_boolean() && o.as_f64() == Some(3.0)) {
        strength::set_node_rows((1, 4), (7, 10));
    }
    typed_of(get("typed"))
}

/// A DasaReq's fields (server/app/dasa_routes.py): the dasa's key, the path to a period and the dates' shift, the
/// body valid as pydantic checks it. A derived chart's dasa (`event`, `natal`) is left to the Python.
fn dasa_req(b: &Value) -> Result<(String, Vec<i64>, f64)> {
    let (key, path, shift, _) = dasa_req_event(b)?;
    Ok((key, path, shift))
}

/// service.EventIn: kind 1 (Tajaka), 2 (pravesha) or 5 (other), a name, the span in days (over 0), Tajaka's counts.
fn event_in(v: &Value) -> Result<Event> {
    let o = v.as_object().ok_or_else(|| Error::Invalid("event: an object".into()))?;
    let kind = match o.get("kind") {
        None => return Err(Error::Invalid("event.kind: required".into())),
        Some(Value::Number(n)) if n.is_i64() => n.as_i64().filter(|k| [1, 2, 5].contains(k)).ok_or_else(|| Error::Invalid("event.kind: 1, 2 or 5".into()))?,
        Some(_) => return Err(Error::NotPorted("an event kind that isn't a whole number")),
    };
    let name = match o.get("name") {
        None => String::new(),
        Some(v) => coerce::string(v).ok_or_else(|| Error::Invalid("event.name: a string".into()))?.to_string(),
    };
    let span_days = o.get("span_days").and_then(coerce::float).filter(|x| *x > 0.0).ok_or_else(|| Error::Invalid("event.span_days: over 0".into()))?;
    let counts = match o.get("counts") {
        None => Vec::new(),
        Some(Value::Array(a)) => a.iter().map(|x| coerce::int(x).ok_or_else(|| Error::Invalid("event.counts: whole numbers".into()))).collect::<Result<_>>()?,
        Some(_) => return Err(Error::Invalid("event.counts: a list".into())),
    };
    Ok(Event { kind, name, span_days, counts })
}

/// [`dasa_req`] with the derived chart's `event` (the natal chart, `natal` or the body's own `birth`, is the body's to
/// read).
fn dasa_req_event(b: &Value) -> Result<(String, Vec<i64>, f64, Option<Event>)> {
    let key = match b.get("key") {
        None => "vimsottari_dasa",
        Some(v) => coerce::string(v).ok_or_else(|| Error::Invalid("key: a string".into()))?,
    };
    let path: Vec<i64> = match b.get("path") {
        None => Vec::new(),
        Some(Value::Array(a)) => a.iter().map(|x| coerce::int(x).ok_or_else(|| Error::Invalid("path: whole numbers".into()))).collect::<Result<_>>()?,
        Some(_) => return Err(Error::Invalid("path: a list".into())),
    };
    let shift_minutes = match b.get("shift_minutes") {
        None => 0.0,
        Some(v) => coerce::float(v).ok_or_else(|| Error::Invalid("shift_minutes: a number".into()))?,
    };
    let event = match b.get("event") {
        None | Some(Value::Null) => None,
        Some(v) => Some(event_in(v)?),
    };
    crate::birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?;
    if let Some(n) = b.get("natal").filter(|v| !v.is_null()) {
        crate::birth::parse(n)?;
    }
    crate::settings::Settings::from_request(b.get("settings"))?;
    Ok((key.to_string(), path, shift_minutes, event))
}

/// One dasa of the request's chart, built.
struct Built {
    c: ctx::Ctx,
    dc: DasaChart,
    clock: Clock,
    kw: Map<String, Value>,
    mds: Vec<crate::dasa::Period>,
    definition: i64,
    event: Option<Event>,
}

/// service._on_dasa: dasa `key` of the body's chart built, and `f` run on it, with the dasa's typed strengths in
/// force; an unknown key is a 404, a ValueError anywhere (the chart, the clock, a period) a 422.
fn on_dasa<T>(b: &Value, key: &str, f: impl FnOnce(&Built) -> Result<T>) -> Result<T> {
    if !catalogue::exists(key) {
        return Err(Error::Http(404, format!("no such dasa: {key}")));
    }
    let event = match b.get("event") {
        None | Some(Value::Null) => None,
        Some(v) => Some(event_in(v)?),
    };
    found((|| -> Result<T> {
        let c = ctx::from_body(b)?;
        let Some(ev) = event else {
            let (dc, mds) = natal_dasa(&c, key)?;
            let t = typed(&c.s, key)?;
            let definition = c.s.int("year_definition");
            let clock = Clock::of(&c.birth, &c.cfg, definition, c.s.float("year_length"))?;
            let kw: Map<String, Value> = catalogue::options(key, &c.s);
            return strength::with_typed(t, || f(&Built { c, dc, clock, kw, mds, definition, event: None }));
        };
        let dc = dasa_chart(&c)?;
        // the derived chart `birth` of the natal chart `natal` (the birth itself when there is none): its dasa fitted
        // to the event's span
        let natal_birth = b.get("natal").filter(|v| !v.is_null()).or_else(|| b.get("birth")).expect("a validated body");
        let nc = ctx::raw(natal_birth, b.get("settings"))?;
        let natal = dasa_chart(&nc)?;
        let t = typed(&c.s, key)?; // after both charts: Ayur Narayana's nodes stay for the rest of the request
        strength::with_typed(t, || {
            let (clock, mds, definition, kw) = events::fit_dasa(key, &dc, &natal, &c.birth, &c.cfg, &c.s, &ev)?;
            f(&Built { c, dc, clock, kw, mds, definition, event: Some(ev) })
        })
    })())
}

/// A dasa built: its chart and its mahadasas.
type NatalDasa = (DasaChart, Vec<crate::dasa::Period>);

/// A natal dasa of the request's chart, as the Dasas tab builds it (service._dasa): its chart and its mahadasas, kept for
/// the next request of the same chart, settings and dasa (128 of them, as service._dasa's lru_cache keeps): dating the
/// periods is the slow part, a Sun search per boundary (about 20 ms a dasa under a star's ayanamsa), so the Dasas tab's
/// levels, Matching, Longevity and the pinda transits build each dasa once.
pub(crate) fn natal_dasa(c: &ctx::Ctx, key: &str) -> Result<NatalDasa> {
    // everything a build reads: the chart (its bodies moved by an `adjust` too), the settings with their defaults, and
    // the strength tables in force (an Ayur Narayana dasa earlier in the request moves the nodes' rows)
    let id = format!("{key}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}", c.birth, c.s, c.cfg, c.ch, c.adjusted, strength::tables(),
                     c.nakshatra_correction);
    type Kept = Vec<(String, std::sync::Arc<NatalDasa>)>;
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Kept>> = std::sync::OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    let hit = {
        let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
        k.iter().position(|(x, _)| *x == id).map(|i| {
            let e = k.remove(i);
            let d = e.1.clone();
            k.push(e);
            d
        })
    };
    if let Some(d) = hit {
        typed(&c.s, key)?; // the nodes' rows for the rest of the request, as a build sets them
        return Ok((*d).clone());
    }
    let dc = dasa_chart(c)?;
    let clock = Clock::of(&c.birth, &c.cfg, c.s.int("year_definition"), c.s.float("year_length"))?;
    let kw: Map<String, Value> = catalogue::options(key, &c.s);
    let t = typed(&c.s, key)?;
    let mds = strength::with_typed(t, || catalogue::build(key, &dc, &clock, &kw))?;
    let d = std::sync::Arc::new((dc, mds));
    let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
    k.push((id, d.clone()));
    if k.len() > 128 {
        k.remove(0);
    }
    Ok((*d).clone())
}

/// POST /api/dasa: the periods at `path` (indices from the mahadasa down) of dasa `key`, dated by the user's dasa
/// years and moved by `shift_minutes`.
pub fn dasa(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let (key, path, shift_minutes) = dasa_req(&b)?;
    on_dasa(&b, &key, |d| {
        let tajaka = d.event.as_ref().is_some_and(|e| e.kind == events::TAJAKA);
        let mut out = match catalogue::level(&key, &d.dc, &d.clock, &d.mds, &path, tajaka, &d.kw, shift_minutes)? {
            Value::Object(m) => m,
            _ => unreachable!("a level is an object"),
        };
        out.insert("years".into(), json!(year_name(d.definition)));
        Ok(Value::Object(out))
    })
}

/// POST /api/dasa/sum_of_longitudes
pub fn sum_of_longitudes(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let (key, path, _) = dasa_req(&b)?;
    on_dasa(&b, &key, |d| Ok(json!({"text": catalogue::sum_longitudes(&key, &d.dc, &d.clock, &d.mds, &path, &d.kw)?})))
}

const LEVEL_ABBR: [&str; 6] = ["MD", "AD", "PD", "SD", "PAD", "DAD"];
const ORDINAL: [&str; 12] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];
/// modes.OTHER: the event kind of a chart that is neither a Tajaka nor a pravesha chart
const OTHER: i64 = 5;

/// POST /api/dasa/entry_chart: the chart at the period's start, its dasas fitted into the period (modes.entry_chart).
pub fn entry_chart(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let (key, path, _) = dasa_req(&b)?;
    on_dasa(&b, &key, |d| {
        let trail = catalogue::period_at(&key, &d.dc, &d.clock, &d.mds, &path, &d.kw)?;
        let p = trail.last().expect("a path leads to a period");
        let title = format!("Entry {} {}", catalogue::dasa_label(&key, p)?, LEVEL_ABBR[path.len() - 1]);
        let span_days = p.end.minus(&p.start) as f64 / 1e6 / 86400.0;
        Ok(json!({"title": title, "birth": crate::birth::to_json(&super::modes::at(&d.c.birth, &p.start)), "start": p.start.isoformat(),
                  "end": p.end.isoformat(), "event": {"kind": OTHER, "name": title, "span_days": span_days}}))
    })
}

/// POST /api/dasa/transit_correlation: for the chosen period, when Jupiter, Saturn, Rahu and Ketu are in each house
/// from its lord's sign; dates in the chart's zone (windows.dasa_transit).
pub fn transit_correlation(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let (key, path, _) = dasa_req(&b)?;
    on_dasa(&b, &key, |d| {
        let trail = catalogue::period_at(&key, &d.dc, &d.clock, &d.mds, &path, &d.kw)?;
        let period = trail.last().expect("a path leads to a period");
        let r = catalogue::lord_sign(&key, &d.dc, period)?;
        let birth = &d.c.birth;
        let jd = |t: &DateTime| {
            let h = t.hour as f64 + t.minute as f64 / 60.0 + (t.second as f64 + t.microsecond as f64 / 1e6) / 3600.0 - birth.tz_east_hours;
            julian_day_ut(t.year as i32, t.month as i32, t.day as i32, h, birth.gregorian)
        };
        let day = |x: f64| {
            let (y, m, dd, _) = jd_to_calendar(x + birth.tz_east_hours / 24.0, birth.gregorian);
            format!("{y:04}-{m:02}-{dd:02}")
        };
        let found = transit::dasa_transit_correlation(birth, jd(&period.start), jd(&period.end), r, &d.c.cfg)?;
        let title = format!("{} {}", catalogue::dasa_label(&key, period)?, LEVEL_ABBR[path.len() - 1]);
        let sign = *crate::dasa::py_index(&SIGN_ABBR, r).ok_or_else(|| Error::Value("list index out of range".into()))?;
        let rows: Vec<Value> = found
            .iter()
            .enumerate()
            .map(|(h, spans)| {
                let cells: Map<String, Value> = transit::BODIES
                    .iter()
                    .zip(spans)
                    .map(|(n, sp)| (n.to_string(), json!(sp.iter().map(|&(a, b)| format!("From {} to {}", day(a), day(b))).collect::<Vec<_>>())))
                    .collect();
                json!({"house": format!("{} bhava from {sign}", ORDINAL[h]), "cells": cells})
            })
            .collect();
        Ok(json!({"title": title, "rows": rows}))
    })
}

/// POST /api/dasa/locate: Locate an event, the path of the periods running at `when` down to level `depth` and their
/// labels; none outside the dasa (windows.locate).
pub fn locate(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let (key, _, _) = dasa_req(&b)?;
    let depth = match b.get("depth") {
        None => 2,
        Some(v) => coerce::int(v).filter(|d| (1..=6).contains(d)).ok_or_else(|| Error::Invalid("depth: 1 to 6".into()))?,
    };
    let birth = crate::birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?.birth;
    let moment = super::modes::moment_on(&b, &birth)?;
    // the event's moment, on the clock of the dasa's dates
    let (y, m, dd, h) = jd_to_calendar(moment.jd_ut() + birth.tz_east_hours / 24.0, birth.gregorian);
    let when = crate::pydt::when(i64::from(y), i64::from(m), i64::from(dd), h).map_err(|e| match e {
        Error::Value(m) => Error::Internal(m),
        e => e,
    })?;
    on_dasa(&b, &key, |d| {
        let (mut path, mut labels) = (Vec::new(), Vec::new());
        for _ in 0..depth {
            let level = match catalogue::level_periods(&key, &d.dc, &d.clock, &d.mds, &path, false, &d.kw) {
                Ok((_, rows)) => rows,
                Err(Error::Value(_)) => break, // no level this deep here: some of rasi-bhukta's antardasas
                Err(e) => return Err(e),
            };
            let Some(i) = level.iter().position(|(_, p)| p.start <= when && when <= p.end) else { break };
            path.push(i as i64);
            labels.push(level[i].0.clone());
        }
        Ok(json!({"path": path, "labels": labels}))
    })
}
