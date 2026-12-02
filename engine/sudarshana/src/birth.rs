//! A request's `birth` (server/service.py BirthIn): validated as the Python validates it, a day the month doesn't have
//! refused (30 February was once cast silently as a later date). `adjust`, a mode's moved bodies, is kept as sent.

use serde_json::{json, Map, Value};

use crate::coerce;
use crate::ephemeris::Birth;
use crate::error::{Error, Result};

/// A birth and the `adjust` it carried (null when none).
pub struct BirthIn {
    pub birth: Birth,
    pub adjust: Value,
}

fn field<T>(m: &Map<String, Value>, key: &str, get: impl Fn(&Value) -> Option<T>, default: Option<T>) -> Result<T> {
    match m.get(key) {
        None => default.ok_or_else(|| Error::Invalid(format!("birth.{key}: required"))),
        Some(v) => get(v).ok_or_else(|| Error::Invalid(format!("birth.{key}: not a valid value"))),
    }
}

/// Whether `day` is a day of `month` in `year` (proleptic Gregorian or Julian).
pub fn real_day(year: i64, month: i64, day: i64, gregorian: bool) -> bool {
    let leap = year.rem_euclid(4) == 0 && (!gregorian || year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0);
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    (1..=12).contains(&month) && 1 <= day && day <= days[(month - 1) as usize]
}

pub fn parse(v: &Value) -> Result<BirthIn> {
    let m = v.as_object().ok_or_else(|| Error::Invalid("birth: an object".into()))?;
    let year = field(m, "year", coerce::int, None)?;
    let month = field(m, "month", coerce::int, None)?;
    if !(1..=12).contains(&month) {
        return Err(Error::Invalid("birth.month: 1 to 12".into()));
    }
    let day = field(m, "day", coerce::int, None)?;
    let latitude = field(m, "latitude", coerce::float, None)?;
    if !(-90.0..=90.0).contains(&latitude) {
        return Err(Error::Invalid("birth.latitude: -90 to 90".into()));
    }
    let gregorian = field(m, "gregorian", coerce::boolean, Some(true))?;
    if !real_day(year, month, day, gregorian) {
        return Err(Error::Invalid(format!("no day {day} in month {month} of {year}")));
    }
    let birth = Birth {
        year: year as i32,
        month: month as i32,
        day: day as i32,
        hour_local: field(m, "hour_local", coerce::float, None)?,
        tz_east_hours: field(m, "tz_east_hours", coerce::float, None)?,
        longitude_east: field(m, "longitude_east", coerce::float, None)?,
        latitude,
        altitude_m: field(m, "altitude_m", coerce::float, Some(0.0))?,
        gregorian,
        place: field(m, "place", |v| coerce::string(v).map(str::to_string), Some(String::new()))?,
        pressure_hpa: field(m, "pressure_hpa", coerce::float, Some(1013.25))?,
        temperature_c: field(m, "temperature_c", coerce::float, Some(20.0))?,
    };
    let adjust = m.get("adjust").cloned().unwrap_or(Value::Null);
    if !(adjust.is_null() || adjust.is_object()) {
        return Err(Error::Invalid("birth.adjust: an object".into()));
    }
    Ok(BirthIn { birth, adjust })
}

/// A birth as the Python's to_jsonable gives a BirthData (its fields in their order).
pub fn to_json(b: &Birth) -> Value {
    json!({"year": b.year, "month": b.month, "day": b.day, "hour_local": b.hour_local, "tz_east_hours": b.tz_east_hours,
           "longitude_east": b.longitude_east, "latitude": b.latitude, "altitude_m": b.altitude_m, "gregorian": b.gregorian,
           "place": b.place, "pressure_hpa": b.pressure_hpa, "temperature_c": b.temperature_c})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_as_birth_in() {
        let base = json!({"year": 1990, "month": 5, "day": 17, "hour_local": 14.5, "tz_east_hours": 5.5, "longitude_east": 77.6, "latitude": 12.9});
        let b = parse(&base).unwrap().birth;
        assert_eq!((b.altitude_m, b.gregorian, b.pressure_hpa), (0.0, true, 1013.25));
        let with = |k: &str, v: Value| { let mut x = base.clone(); x[k] = v; parse(&x) };
        assert!(with("year", json!("1990")).is_ok());
        assert!(with("year", json!(1990.5)).is_err());
        assert!(with("place", json!(5)).is_err());
        assert!(with("latitude", json!(91)).is_err());
        assert!(with("altitude_m", Value::Null).is_err());
        let mut feb = base.clone();
        feb["month"] = json!(2);
        feb["day"] = json!(29);
        feb["year"] = json!(1900);
        assert!(parse(&feb).is_err());
        feb["gregorian"] = json!(false);
        assert!(parse(&feb).is_ok());
    }
}
