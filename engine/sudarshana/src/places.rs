//! The place typeahead (server/places.py): GeoNames' populated places in databases/places.db, each with its zone's
//! standard and DST offsets, the countries and states that have places, and a place's zone on a local date.

use std::path::Path;
use std::sync::{Mutex, OnceLock};

use rusqlite::types::Value as Sql;
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Map, Value};

use crate::error::{Error, Result};
use crate::{paths, py, pydt, zones};

/// An SQLite URI for a file path: '/' separators, everything but unreserved characters percent-encoded.
pub(crate) fn uri(path: &Path) -> String {
    let p = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if p.starts_with('/') { "file://" } else { "file:///" });
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The places database, read-only and immutable (a desktop app's bundle can't hold the files a WAL journal needs).
fn connect() -> Option<&'static Mutex<Connection>> {
    static DB: OnceLock<Option<Mutex<Connection>>> = OnceLock::new();
    DB.get_or_init(|| {
        let path = Path::new(&paths::get().databases).join("places.db");
        if !path.is_file() {
            return None;
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        Connection::open_with_flags(format!("{}?immutable=1", uri(&path)), flags).ok().map(Mutex::new)
    })
    .as_ref()
}

fn sql_err(e: rusqlite::Error) -> Error {
    Error::Internal(format!("sqlite3: {e}"))
}

/// A column's value as Python's sqlite3 gives it, then as JSON.
pub(crate) fn json_of(v: Sql) -> Value {
    match v {
        Sql::Null => Value::Null,
        Sql::Integer(i) => json!(i),
        Sql::Real(f) => json!(f),
        Sql::Text(s) => json!(s),
        Sql::Blob(b) => json!(String::from_utf8_lossy(&b)),
    }
}

fn text(v: &Sql) -> String {
    match v {
        Sql::Text(s) => s.clone(),
        Sql::Integer(i) => i.to_string(),
        Sql::Real(f) => f.to_string(),
        _ => String::new(),
    }
}

fn truthy_text(v: &Sql) -> Option<String> {
    match v {
        Sql::Null => None,
        Sql::Text(s) if s.is_empty() => None,
        v => Some(text(v)),
    }
}

/// _tz_offsets: (standard, DST) hours east of a zone, from 15 January and 15 July 2024; (0, 0) for a zone not there.
pub fn tz_offsets(name: &str) -> Result<(f64, f64)> {
    let Some(z) = zones::get(name)? else { return Ok((0.0, 0.0)) };
    let jan = z.find(2024, 1, 15, 0, 0, 0, false)?.utcoff as f64 / 3600.0;
    let jul = z.find(2024, 7, 15, 0, 0, 0, false)?.utcoff as f64 / 3600.0;
    Ok((jan.min(jul), jan.max(jul)))
}

#[allow(clippy::too_many_arguments)]
fn place(name: String, lat: Value, lon: Value, country: String, tz: Option<String>, a1: String, a1n: String, altitude: Value) -> Result<Value> {
    let (std, dst) = match &tz {
        Some(t) => tz_offsets(t)?,
        None => (0.0, 0.0),
    };
    Ok(json!({"country_code": country, "name": name, "latitude": lat, "longitude": lon, "tz_standard": std, "tz_dst": dst,
              "a": 0, "b": 0, "admin1_code": a1, "admin1_name": a1n, "timezone": tz.unwrap_or_default(), "altitude": altitude}))
}

/// The ISO countries that have places, by name.
pub fn countries() -> Result<Value> {
    let Some(db) = connect() else { return Ok(json!([])) };
    let con = db.lock().unwrap_or_else(|e| e.into_inner());
    let mut st = con
        .prepare(
            "SELECT c.iso2 AS code, c.name FROM countries AS c
             WHERE EXISTS (SELECT 1 FROM places p WHERE p.country_iso2 = c.iso2)
             ORDER BY c.name COLLATE NOCASE, c.iso2",
        )
        .map_err(sql_err)?;
    let rows = st.query_map([], |r| Ok(json!({"code": json_of(r.get(0)?), "name": json_of(r.get(1)?)}))).map_err(sql_err)?;
    rows.collect::<std::result::Result<Vec<_>, _>>().map(Value::Array).map_err(sql_err)
}

/// A country's states (GeoNames admin1) that have places.
pub fn states(country: &str) -> Result<Value> {
    let cc = py::strip(country).to_uppercase();
    if cc.is_empty() {
        return Ok(json!([]));
    }
    let Some(db) = connect() else { return Ok(json!([])) };
    let con = db.lock().unwrap_or_else(|e| e.into_inner());
    let mut st = con
        .prepare(
            "SELECT a.key, a.name, substr(a.key, length(?1) + 2) AS code FROM admin1 AS a
             WHERE a.key LIKE ?1 || '.%'
               AND EXISTS (SELECT 1 FROM places p WHERE p.country_iso2 = ?1 AND p.admin1_code = substr(a.key, length(?1) + 2))
             ORDER BY a.name COLLATE NOCASE, a.key",
        )
        .map_err(sql_err)?;
    let rows = st.query_map([&cc], |r| Ok((r.get::<_, Sql>(2)?, r.get::<_, Sql>(1)?))).map_err(sql_err)?;
    let mut out = Vec::new();
    for row in rows {
        let (code, name) = row.map_err(sql_err)?;
        if truthy_text(&code).is_some() {
            out.push(json!({"code": json_of(code), "name": json_of(name)}));
        }
    }
    Ok(Value::Array(out))
}

/// The typeahead: places whose name (or ASCII name, or another name) starts with the text or has a word that does;
/// a country (and state) only lifts its own places to the top.
pub fn search(prefix: &str, limit: i64, country: Option<&str>, state: Option<&str>) -> Result<Value> {
    let p = py::strip(prefix);
    if p.chars().count() < 2 {
        return Ok(json!([]));
    }
    let Some(db) = connect() else { return Ok(json!([])) };
    let (like, word, alt) = (format!("{p}%"), format!("% {p}%"), format!("%,{p}%"));
    let cc = py::strip(country.unwrap_or("")).to_uppercase();
    let stt = py::strip(state.unwrap_or("")).to_string();
    let (prefer, mut args): (&str, Vec<String>) = if !cc.is_empty() && !stt.is_empty() {
        (
            "CASE WHEN p.country_iso2 = ? AND p.admin1_code = ? THEN 0 WHEN p.country_iso2 = ? THEN 1 ELSE 2 END",
            vec![cc.clone(), stt.clone(), cc.clone()],
        )
    } else if !cc.is_empty() {
        ("CASE WHEN p.country_iso2 = ? THEN 0 ELSE 1 END", vec![cc.clone()])
    } else {
        ("2", vec![])
    };
    let con = db.lock().unwrap_or_else(|e| e.into_inner());
    let elevation = {
        let mut st = con.prepare("PRAGMA table_info(places)").map_err(sql_err)?;
        let names = st.query_map([], |r| r.get::<_, String>(1)).map_err(sql_err)?;
        let mut has = false;
        for n in names {
            has |= n.map_err(sql_err)? == "elevation";
        }
        if has { "p.elevation" } else { "NULL" }
    };
    let sql = format!(
        "SELECT p.name, p.lat, p.lon, p.country_iso2, p.timezone, p.population, {elevation} AS elevation,
                p.admin1_code, COALESCE(a.name, '') AS admin1_name,
                {prefer} AS prefer,
                CASE
                  WHEN p.name LIKE ? COLLATE NOCASE OR p.asciiname LIKE ? COLLATE NOCASE THEN 0
                  WHEN p.name LIKE ? COLLATE NOCASE OR p.asciiname LIKE ? COLLATE NOCASE THEN 1
                  ELSE 2
                END AS rank
         FROM places AS p
         LEFT JOIN admin1 AS a ON a.key = p.country_iso2 || '.' || p.admin1_code
         WHERE p.name LIKE ? COLLATE NOCASE OR p.asciiname LIKE ? COLLATE NOCASE
            OR p.name LIKE ? COLLATE NOCASE OR p.asciiname LIKE ? COLLATE NOCASE
            OR p.alternatenames LIKE ? COLLATE NOCASE OR p.alternatenames LIKE ? COLLATE NOCASE
         ORDER BY prefer, rank, p.population DESC, p.name COLLATE NOCASE, p.geonameid
         LIMIT ?"
    );
    args.extend([&like, &like, &word, &word, &like, &like, &word, &word, &like, &alt].map(String::clone));
    let mut st = con.prepare(&sql).map_err(sql_err)?;
    let mut params: Vec<Sql> = args.into_iter().map(Sql::Text).collect();
    params.push(Sql::Integer(limit));
    let mut rows = st.query(rusqlite::params_from_iter(params)).map_err(sql_err)?;
    let mut out = Vec::new();
    while let Some(r) = rows.next().map_err(sql_err)? {
        let g = |i: usize| r.get::<_, Sql>(i).map_err(sql_err);
        out.push(place(
            text(&g(0)?),
            json_of(g(1)?),
            json_of(g(2)?),
            truthy_text(&g(3)?).unwrap_or_default(),
            truthy_text(&g(4)?),
            truthy_text(&g(7)?).unwrap_or_default(),
            truthy_text(&g(8)?).unwrap_or_default(),
            json_of(g(6)?),
        )?);
    }
    Ok(Value::Array(out))
}

/// Python's truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// float(x) for a JSON value, with Python's TypeError and ValueError as Error::Value (the route answers both 422).
fn float_of(v: &Value) -> Result<f64> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| Error::Internal("OverflowError: int too large to convert to float".into())),
        Value::Bool(b) => Ok(f64::from(u8::from(*b))),
        Value::String(s) => py::parse_float(s).ok_or_else(|| Error::Value(format!("could not convert string to float: {}", py::repr_str(s)))),
        _ => Err(Error::Value(format!("float() argument must be a string or a real number, not '{}'", type_name(v)))),
    }
}

/// zone_at: a place's zone (east positive) and DST flag on a local date, from its IANA zone (fold 0: the first of a
/// repeated hour); a place with only hour offsets keeps its standard zone. Errors are the Python's: a ValueError,
/// TypeError or KeyError (the route's 422) as Error::Value, anything else Error::Internal.
pub fn zone_at(place: &Map<String, Value>, year: i64, month: i64, day: i64, hour: f64) -> Result<(f64, bool)> {
    let tz = place.get("timezone").filter(|v| truthy(v));
    let iana = match tz {
        None => "",
        Some(Value::String(s)) => py::strip(s),
        Some(v) => return Err(Error::Internal(format!("AttributeError: '{}' object has no attribute 'strip'", type_name(v)))),
    };
    if !iana.is_empty() {
        if let Some(z) = zones::get(iana)? {
            if hour.is_nan() {
                return Err(Error::Value("cannot convert float NaN to integer".into()));
            }
            if hour.is_infinite() {
                return Err(Error::Internal("OverflowError: cannot convert float infinity to integer".into()));
            }
            let h = hour.trunc();
            let m = (((hour - h) * 60.0).round_ties_even() as i64).rem_euclid(60);
            let c_int = |x: f64| x.abs() <= f64::from(i32::MAX);
            if ![year as f64, month as f64, day as f64, h].iter().all(|&x| c_int(x)) {
                return Err(Error::Internal("OverflowError: signed integer is greater than maximum".into()));
            }
            let h = h as i64;
            pydt::DateTime::new(year, month, day, h, m, 0, 0)?;
            let t = z.find(year, month, day, h, m, 0, false)?;
            return Ok((t.utcoff as f64 / 3600.0, t.dstoff != 0));
        }
    }
    let std = place.get("tz_standard").ok_or_else(|| Error::Value("'tz_standard'".into()))?;
    Ok((float_of(std)?, false))
}
