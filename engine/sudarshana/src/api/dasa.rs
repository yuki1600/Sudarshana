//! The Dasas tab (server/app/dasa_routes.py, server/service.py `dasa`): GET /api/dasas (the 49 dasas) and POST
//! /api/dasa (a level of one dasa's periods). A derived chart's dasa (`event` and `natal`: fitted to the event's span)
//! is still the Python's.

use serde_json::{json, Map, Value};

use super::{body, ctx, found, Request};
use crate::coerce;
use crate::dasa::{catalogue, Clock, DasaChart};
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
fn dasa_chart(c: &ctx::Ctx) -> Result<DasaChart> {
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

/// POST /api/dasa: the periods at `path` (indices from the mahadasa down) of dasa `key`, dated by the user's dasa
/// years and moved by `shift_minutes`.
pub fn dasa(req: &Request) -> Result<Value> {
    let b = body(req)?;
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
    if b.get("event").is_some_and(|v| !v.is_null()) || b.get("natal").is_some_and(|v| !v.is_null()) {
        return Err(Error::NotPorted("a derived chart's dasa (fitted to its event)"));
    }
    // the body is valid (as pydantic checks it) before the key is looked up
    crate::birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?;
    crate::settings::Settings::from_request(b.get("settings"))?;
    if !catalogue::exists(key) {
        return Err(Error::Http(404, format!("no such dasa: {key}")));
    }
    // a ValueError anywhere (the chart, the clock, a period) is a 422, as _on_dasa catches it
    let (lv, definition) = found((|| -> Result<(Value, i64)> {
        let c = ctx::from_body(&b)?;
        let dc = dasa_chart(&c)?;
        let definition = c.s.int("year_definition");
        let clock = Clock::of(&c.birth, &c.cfg, definition, c.s.float("year_length"))?;
        let kw: Map<String, Value> = catalogue::options(key, &c.s);
        let t = typed(&c.s, key)?;
        let lv = strength::with_typed(t, || -> Result<Value> {
            let mds = catalogue::build(key, &dc, &clock, &kw)?;
            catalogue::level(key, &dc, &clock, &mds, &path, false, &kw, shift_minutes)
        })?;
        Ok((lv, definition))
    })())?;
    let mut out = match lv {
        Value::Object(m) => m,
        _ => unreachable!("a level is an object"),
    };
    out.insert("years".into(), json!(year_name(definition)));
    Ok(Value::Object(out))
}
