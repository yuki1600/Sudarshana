//! The birth form's place search and zone (server/app/file_routes.py: /api/countries, /api/states, /api/places,
//! /api/zone), and moving a chart's clock (mode_routes.py: /api/timezone, /api/step; server/service.py).

use serde_json::{json, Value};

use super::{body, query, Request};
use crate::ephemeris::{jd_to_calendar, julian_day_ut, Birth};
use crate::error::{Error, Result};
use crate::{birth, coerce, places, pydt, settings::Settings};

pub fn countries(_req: &Request) -> Result<Value> {
    places::countries()
}

pub fn states(req: &Request) -> Result<Value> {
    let country = query(req, "country").ok_or_else(|| Error::Invalid("country: required".into()))?;
    places::states(&country)
}

pub fn search(req: &Request) -> Result<Value> {
    let q = query(req, "q").ok_or_else(|| Error::Invalid("q: required".into()))?;
    let limit = match query(req, "limit") {
        None => 20,
        Some(s) => coerce::int(&Value::String(s)).ok_or_else(|| Error::Invalid("limit: a whole number".into()))?,
    };
    // the typeahead asks for 20; no one gets the whole atlas
    places::search(&q, limit.clamp(1, 100), query(req, "country").as_deref(), query(req, "state").as_deref())
}

fn required<T>(b: &Value, key: &str, get: impl Fn(&Value) -> Option<T>) -> Result<T> {
    let v = b.get(key).ok_or_else(|| Error::Invalid(format!("{key}: required")))?;
    get(v).ok_or_else(|| Error::Invalid(format!("{key}: not a valid value")))
}

/// POST /api/zone: a place's zone (east positive) and DST flag on a local date.
pub fn zone(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let place = required(&b, "place", |v| v.as_object().cloned())?;
    let (year, month, day) = (required(&b, "year", coerce::int)?, required(&b, "month", coerce::int)?, required(&b, "day", coerce::int)?);
    let hour = required(&b, "hour", coerce::float)?;
    match places::zone_at(&place, year, month, day, hour) {
        Ok((tz, dst)) => Ok(json!({"tz_east_hours": tz, "dst": dst})),
        Err(Error::Value(m)) => Err(Error::Invalid(format!("not a place: {m}"))),
        Err(e) => Err(e),
    }
}

/// The birth of a request that moves a chart's clock: a mode's moved bodies (adjust) are validated, then left behind
/// (service.step and timezone read `birth.data()`).
fn birth_of(b: &Value) -> Result<Birth> {
    let bi = birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?;
    if !bi.adjust.is_null() {
        super::ctx::adjust_in(&bi.adjust)?;
    }
    Ok(bi.birth)
}

/// modes._local: the birth's clock at a UT moment, in its zone.
fn local(b: &Birth, jd: f64) -> Birth {
    let (year, month, day, hour_local) = jd_to_calendar(jd + b.tz_east_hours / 24.0, b.gregorian);
    Birth { year, month, day, hour_local, ..b.clone() }
}

fn moved(b: &Birth) -> Result<Value> {
    let start = pydt::when(i64::from(b.year), i64::from(b.month), i64::from(b.day), b.hour_local)?;
    Ok(json!({"birth": birth::to_json(b), "start": start.isoformat()}))
}

/// POST /api/timezone: the same moment on another clock.
pub fn timezone(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let birth = birth_of(&b)?;
    let zone = required(&b, "zone", coerce::float)?;
    if !(-14.0..=14.0).contains(&zone) {
        return Err(Error::Invalid("zone: -14 to 14".into()));
    }
    let jd = birth.jd_ut();
    super::modes::found_or_overflow(moved(&local(&Birth { tz_east_hours: zone, ..birth }, jd)))
}

/// modes.add_months: the same day and time so many calendar months on (the day cut to the month's end).
fn add_months(b: &Birth, months: i64) -> Result<Birth> {
    let total = i64::from(b.year) * 12 + i64::from(b.month) - 1 + months;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let y32 = i32::try_from(y + i64::from(m == 12)).map_err(|_| Error::Internal("OverflowError: signed integer is greater than maximum".into()))?;
    let last = jd_to_calendar(julian_day_ut(y32, (m % 12 + 1) as i32, 1, 0.0, b.gregorian) - 1.0, b.gregorian).2;
    Ok(Birth { year: y as i32, month: m as i32, day: b.day.min(last), ..b.clone() })
}

/// POST /api/step: the same chart so many seconds (or calendar months) on, in its zone.
pub fn step(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let birth = birth_of(&b)?;
    Settings::from_request(b.get("settings"))?;
    if let Some(n) = b.get("name") {
        coerce::string(n).ok_or_else(|| Error::Invalid("name: a string".into()))?;
    }
    let seconds = match b.get("seconds") {
        None => 0.0,
        Some(v) => coerce::float(v).ok_or_else(|| Error::Invalid("seconds: a number".into()))?,
    };
    let months = match b.get("months") {
        None => 0,
        Some(v) => coerce::int(v).ok_or_else(|| Error::Invalid("months: a whole number".into()))?,
    };
    let next = if months != 0 { add_months(&birth, months)? } else { local(&birth, birth.jd_ut() + seconds / 86_400.0) };
    super::modes::found_or_overflow(moved(&next))
}
