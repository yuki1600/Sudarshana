//! Chart files: `.jhd` (lines of text) and Sudarshana's own `.vs` (JSON). A port of core_logic/jhd_io.py, whose
//! docstring documents the `.jhd` layouts line by line; the parsed chart comes out key for key as the Python's dict.

use serde_json::{json, Map, Value};

use crate::birth;
use crate::ephemeris::Birth;
use crate::error::{Error, Result};
use crate::py;

const LEGACY_PLANET_ORDER: [&str; 8] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu"];

/// The "format" key of a .vs file (.s before 2026-11-26).
pub const VS_FORMAT: &str = "sudarshana-chart";

fn bad(msg: String) -> Error {
    Error::Value(msg)
}

fn float(s: &str) -> Result<f64> {
    py::parse_float(s).ok_or_else(|| bad(format!("could not convert string to float: '{s}'")))
}

/// `int(float(s))`.
fn int_of(s: &str) -> Result<i64> {
    py::trunc(float(s)?).ok_or_else(|| bad(format!("cannot convert {s} to an integer")))
}

/// `H.MM` (or `D.MM`) text -> decimal hours or degrees; the fraction's digits are minutes/100.
pub fn decode_hm(value: &str) -> Result<f64> {
    let v = float(value)?;
    let sign = if v < 0.0 || py::strip(value).starts_with('-') { -1.0 } else { 1.0 };
    let v = v.abs();
    let whole = py::trunc(v).ok_or_else(|| bad(format!("{value} is not a time")))? as f64;
    let minutes = py::round((v - whole) * 100.0, 6);
    Ok(sign * (whole + minutes / 60.0))
}

/// The inverse of [`decode_hm`].
pub fn encode_hm(value: f64) -> f64 {
    let sign = if value < 0.0 { -1.0 } else { 1.0 };
    let v = value.abs();
    let mut whole = v.trunc();
    let mut minutes = (v - whole) * 60.0;
    if minutes >= 59.9999995 {
        // rounding guard
        whole += 1.0;
        minutes = 0.0;
    }
    sign * (whole + minutes / 100.0)
}

fn is_mask(s: &str) -> bool {
    s.len() == 9 && s.bytes().all(|b| b == b'0' || b == b'1')
}

/// A parsed .jhd file, as jhd_io.parse_jhd_string's dict.
pub fn parse_jhd(content: &str) -> Result<Map<String, Value>> {
    let mut lines: Vec<&str> = Vec::new();
    let text = content.replace('\r', "");
    for ln in text.split('\n') {
        lines.push(py::strip(ln));
    }
    while lines.last() == Some(&"") {
        lines.pop();
    }
    if lines.len() < 7 {
        return Err(bad(format!("Invalid JHD format: need at least 7 lines, got {}", lines.len())));
    }
    let header = || -> Result<_> {
        Ok((int_of(lines[0])?, int_of(lines[1])?, int_of(lines[2])?, float(lines[3])?, float(lines[4])?, float(lines[5])?, float(lines[6])?))
    };
    let (month, day, year, raw_time, raw_tz, raw_lon, raw_lat) = header().map_err(|e| bad(format!("Error parsing JHD header: {e}")))?;
    let hour_local = decode_hm(lines[3])?;
    let tz_east = -decode_hm(lines[4])?;
    let lon_east = -decode_hm(lines[5])?;
    let lat = decode_hm(lines[6])?;

    let mut out = Map::new();
    for (k, v) in [
        ("year", json!(year)), ("month", json!(month)), ("day", json!(day)), ("hour_local", json!(hour_local)),
        ("tz_east_hours", json!(tz_east)), ("longitude_east", json!(lon_east)), ("latitude", json!(lat)), ("altitude_m", json!(0.0)),
        ("city", json!("")), ("country", json!("")), ("country_index", Value::Null), ("tz_standard_east", json!(tz_east)),
        ("tz_dst_east", json!(tz_east)), ("dst", json!(false)), ("gregorian", json!(true)), ("field18", json!(0)),
        ("atmosphere", Value::Null), ("cached_longitudes", Value::Null), ("legacy_flags", Value::Null), ("layout", json!("basic")),
        ("raw_header", json!({"time": raw_time, "tz": raw_tz, "lon": raw_lon, "lat": raw_lat})),
    ] {
        out.insert(k.into(), v);
    }

    let n = lines.len();
    if n >= 18 && is_mask(lines[n - 1]) {
        out.insert("layout".into(), json!("legacy_ephemeris"));
        let vals: Vec<f64> = lines[8..17].iter().map(|x| float(x)).collect::<Result<_>>()?;
        let cached: Map<String, Value> = LEGACY_PLANET_ORDER.iter().zip(&vals).map(|(k, v)| (k.to_string(), json!(v))).collect();
        out.insert("cached_longitudes".into(), Value::Object(cached));
        out.insert("cached_lagna".into(), json!(vals[8]));
        out.insert("legacy_flags".into(), json!(lines[n - 1]));
        out.insert("legacy_fraction".into(), json!(float(lines[7])?));
    } else {
        if n >= 8 {
            out.insert("altitude_m".into(), json!(float(lines[7])?));
            out.insert("layout".into(), json!("v8"));
        }
        if n >= 10 {
            // lines 9/10: standard and DST zone, decimal hours, east negative
            out.insert("tz_standard_east".into(), json!(-float(lines[8])?));
            out.insert("tz_dst_east".into(), json!(-float(lines[9])?));
            out.insert("layout".into(), json!("v14"));
        }
        if n >= 11 {
            out.insert("dst".into(), json!(int_of(lines[10])? != 0));
        }
        if n >= 12 {
            out.insert("country_index".into(), json!(int_of(lines[11])?));
        }
        if n >= 14 {
            out.insert("city".into(), json!(lines[12].replace('^', " ")));
            out.insert("country".into(), json!(lines[13].replace('^', " ")));
        }
        if n >= 15 {
            out.insert("layout".into(), json!("v15"));
            out.insert("gregorian".into(), json!(int_of(lines[14])? != 0));
        }
        if n >= 17 {
            out.insert("layout".into(), json!("v17"));
            out.insert("atmosphere".into(), json!({"pressure": float(lines[15])?, "temperature": float(lines[16])?}));
        }
        if n >= 18 {
            out.insert("layout".into(), json!("v18"));
            out.insert("field18".into(), json!(int_of(lines[17])?));
        }
    }
    let rating = out["country_index"].clone();
    out.insert("rating".into(), rating); // the old name of line 12

    // backwards-compatible aliases
    out.insert("birth_time_hours".into(), json!(hour_local));
    let h = py::trunc(hour_local).unwrap_or(0);
    let m = py::trunc((hour_local - h as f64) * 60.0).unwrap_or(0);
    let s = py::round(((hour_local - h as f64) * 60.0 - m as f64) * 60.0, 2);
    out.insert("birth_time_hms".into(), json!([h, m, s]));
    out.insert("timezone_offset".into(), json!(tz_east));
    out.insert("longitude".into(), json!(lon_east));
    out.insert("name".into(), json!(""));
    let layout = out["layout"].as_str().unwrap_or("").to_string();
    out.insert("format".into(), json!(format!(".jhd ({layout})")));
    Ok(out)
}

/// The birth a parsed chart describes (jhd_io.to_birth_data).
pub fn to_birth(chart: &Map<String, Value>) -> Birth {
    let f = |k: &str, d: f64| chart.get(k).and_then(Value::as_f64).unwrap_or(d);
    let s = |k: &str| chart.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let atm = chart.get("atmosphere").filter(|a| a.get("pressure").is_some());
    Birth {
        year: chart["year"].as_i64().unwrap_or(0) as i32,
        month: chart["month"].as_i64().unwrap_or(1) as i32,
        day: chart["day"].as_i64().unwrap_or(1) as i32,
        hour_local: f("hour_local", 0.0),
        tz_east_hours: f("tz_east_hours", 0.0),
        longitude_east: f("longitude_east", 0.0),
        latitude: f("latitude", 0.0),
        altitude_m: f("altitude_m", 0.0),
        gregorian: chart.get("gregorian").and_then(Value::as_bool).unwrap_or(true),
        place: [s("city"), s("country")].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", "),
        pressure_hpa: atm.and_then(|a| a["pressure"].as_f64()).unwrap_or(1013.25),
        temperature_c: atm.and_then(|a| a["temperature"].as_f64()).unwrap_or(20.0),
    }
}

/// The modern 18-line layout (jhd_io.serialize_to_jhd): from a birth and what a .jhd keeps beside it.
pub struct JhdOut<'a> {
    pub birth: &'a Birth,
    pub city: &'a str,
    pub country: &'a str,
    pub dst: bool,
    pub tz_standard_east: f64,
    pub tz_dst_east: f64,
    pub field18: i64,
}

pub fn serialize_jhd(c: &JhdOut) -> String {
    let b = c.birth;
    let or_unknown = |s: &str| if s.is_empty() { "Unknown".to_string() } else { s.replace(' ', "^") };
    let lines = [
        b.month.to_string(), b.day.to_string(), b.year.to_string(),
        format!("{:.6}", encode_hm(b.hour_local)),
        format!("{:.6}", encode_hm(-b.tz_east_hours)),
        format!("{:.6}", encode_hm(-b.longitude_east)),
        format!("{:.6}", encode_hm(b.latitude)),
        format!("{:.6}", b.altitude_m),
        format!("{:.6}", -c.tz_standard_east), format!("{:.6}", -c.tz_dst_east),
        if c.dst { "1" } else { "0" }.to_string(), "0".to_string(),
        or_unknown(c.city), or_unknown(c.country),
        if b.gregorian { "1" } else { "0" }.to_string(),
        format!("{:.6}", b.pressure_hpa), format!("{:.6}", b.temperature_c),
        c.field18.to_string(),
    ];
    lines.join("\n") + "\n"
}

/// What `str(d.get(key) or "")` gives for a .vs file's name and notes.
fn text_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) if n.as_f64() == Some(0.0) => String::new(),
        Some(Value::Bool(true)) => "True".into(),
        Some(v) => v.to_string(),
    }
}

/// POST /api/jhd/parse's answer for a chart file of either kind: {birth, parsed}.
pub fn parse_file(content: &str) -> Result<Value> {
    if content.trim_start().starts_with('{') {
        let read = || -> std::result::Result<Value, String> {
            let d: Value = serde_json::from_str(content).map_err(|e| e.to_string())?;
            if d.get("format").and_then(Value::as_str) != Some(VS_FORMAT) {
                return Err(format!("no \"format\": \"{VS_FORMAT}\""));
            }
            let b = birth::parse(d.get("birth").ok_or("birth")?).map_err(|e| e.to_string())?.birth;
            let meta = match d.get("meta") {
                None | Some(Value::Null) => Map::new(),
                Some(Value::Object(m)) => m.clone(),
                // `d.get("meta") or {}`: anything falsy is no meta
                Some(v) if v.as_bool() == Some(false) || v.as_array().is_some_and(Vec::is_empty) || v.as_str() == Some("")
                    || v.as_f64() == Some(0.0) => Map::new(),
                Some(_) => return Err("meta is not an object".into()),
            };
            let mut parsed = meta;
            parsed.insert("name".into(), json!(text_of(d.get("name"))));
            parsed.insert("notes".into(), json!(text_of(d.get("notes"))));
            Ok(json!({"birth": birth::to_json(&b), "parsed": parsed}))
        };
        return read().map_err(|e| Error::Invalid(format!("not a readable .vs file: {e}")));
    }
    let parsed = parse_jhd(content).map_err(|e| Error::Invalid(format!("not a readable .jhd file: {e}")))?;
    let b = to_birth(&parsed);
    let mut p = parsed.clone();
    p.insert("gender".into(), parsed["field18"].clone());
    Ok(json!({"birth": birth::to_json(&b), "parsed": p}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hm_round_trips() {
        assert!((decode_hm("7.200000").unwrap() - (7.0 + 20.0 / 60.0)).abs() < 1e-12);
        assert!((decode_hm("-5.30").unwrap() + 5.5).abs() < 1e-12);
        assert!((decode_hm("-0.30").unwrap() + 0.5).abs() < 1e-12); // the sign from the text when the value is -0
        assert!((encode_hm(5.5) - 5.30).abs() < 1e-12);
    }

    #[test]
    fn modern_file() {
        let jhd = "10\n2\n1869\n7.115200\n-4.392667\n-69.36\n21.38\n0.000000\n-4.392667\n-4.392667\n0\n105\nPorbandar\nIndia\n1\n1013.250000\n20.000000\n0\n";
        let p = parse_jhd(jhd).unwrap();
        assert_eq!(p["layout"], json!("v18"));
        assert_eq!(p["city"], json!("Porbandar"));
        assert_eq!(p["format"], json!(".jhd (v18)"));
        let b = to_birth(&p);
        assert_eq!(b.place, "Porbandar, India");
        assert!(parse_jhd("1\n2\n3").is_err());
    }
}
