//! The Mundane tab's databases (server/mundane_data.py; data/mundane): GET /api/mundane/data/{name}, a set cleaned as
//! its Research tab is sent it, made the first time and kept as its JSON text; GET /api/mundane/summary, each set's
//! Overview card, made once; POST /api/mundane/patterns, the signs, nakshatras, tithis, weekdays, houses and eclipse
//! distances of the chosen events and of a control sample: random moments over the same years at the events' own
//! places, drawn with Python's random.Random seeded as the Python seeds it (`pyrandom`), so the sample is the same.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{json, Map, Value};

use super::{body, Request};
use crate::ephemeris::{julian_day_ut, lagna_at, next_eclipse, planet_positions, Birth, Config};
use crate::error::{Error, Result};
use crate::py;
use crate::pyrandom::Random;
use crate::settings::Settings;

/// each set's files; events has none of its own: all of it is the Rodden library's (rodden_events.json, laid over every
/// set by raw_dataset)
const SETS: [(&str, &[&str]); 6] = [
    ("disasters", &["earthquakes", "tsunamis", "volcanoes", "disasters"]),
    ("nations", &["nations"]),
    ("elections", &["elections", "oaths"]),
    ("sports", &["sports"]),
    ("events", &[]),
    ("finance", &["finance"]),
];
/// the field each set's Overview counts as its kinds
const KIND: [(&str, &str); 6] = [("disasters", "type"), ("events", "type"), ("sports", "sport"), ("elections", "office"), ("nations", "event"), ("finance", "sector")];
const BODIES: [&str; 9] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
/// a time good enough for the Lagna and houses
const TIMED: [&str; 3] = ["exact", "reported", "approx"];
const MAX_EVENTS: usize = 5000;
const CONTROL: usize = 1000;
/// what a record's chart is made from (birth_of, _event_factors): all the index keeps of a record
const CHART_KEYS: [&str; 8] = ["date", "time", "tz_east", "lon", "lat", "gregorian", "place", "time_confidence"];

type Rec = Map<String, Value>;

fn internal(m: impl Into<String>) -> Error {
    Error::Internal(m.into())
}

/// `r[k]`: a KeyError where the record has no such field
fn key<'a>(r: &'a Rec, k: &str) -> Result<&'a Value> {
    r.get(k).ok_or_else(|| internal(format!("KeyError: {}", py::repr_str(k))))
}

/// `r[k]` where the Python calls a str method on it
fn text<'a>(r: &'a Rec, k: &str) -> Result<&'a str> {
    key(r, k)?.as_str().ok_or_else(|| internal(format!("AttributeError: {k} isn't a str")))
}

fn truthy(v: Option<&Value>) -> bool {
    v.is_some_and(py::truthy)
}

/// `s[:n]`, by characters
fn head(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}

/// `int(s)`
fn int(s: &str) -> Result<i64> {
    if !s.is_ascii() {
        return Err(Error::NotPorted("a mundane date written with other digits"));
    }
    match py::parse_int(s) {
        Some(Some(n)) => Ok(n),
        Some(None) => Err(Error::NotPorted("a mundane date past 64 bits")),
        None => Err(internal(format!("ValueError: invalid literal for int() with base 10: {}", py::repr_str(s)))),
    }
}

/// `float(v)` of a field
fn float(v: &Value) -> Result<f64> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| internal("a number")),
        Value::Bool(b) => Ok(f64::from(u8::from(*b))),
        Value::String(s) if s.is_ascii() => py::parse_float(s).ok_or_else(|| internal(format!("ValueError: could not convert string to float: {}", py::repr_str(s)))),
        Value::String(_) => Err(Error::NotPorted("a mundane number written with other digits")),
        _ => Err(internal("TypeError: float() argument must be a string or a real number")),
    }
}

/// a number where the Python compares or negates one
fn number(v: &Value) -> Result<f64> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| internal("a number")),
        Value::Bool(b) => Ok(f64::from(u8::from(*b))),
        _ => Err(internal("TypeError: not a number")),
    }
}

/// a dict key the Python hashes: the set's ids and same_as links are text
fn hashed(v: &Value) -> Result<String> {
    v.as_str().map(str::to_string).ok_or(Error::NotPorted("a mundane id that isn't text"))
}

fn set_files(name: &str) -> Option<&'static [&'static str]> {
    SETS.iter().find(|s| s.0 == name).map(|s| s.1)
}

/// A data file (_file): read each time, the parsed records not kept; a missing one is empty.
fn file(name: &str) -> Result<Value> {
    let path = Path::new(&crate::paths::get().data).join("mundane").join(format!("{name}.json"));
    if !path.exists() {
        return Ok(json!({"_about": "", "records": []}));
    }
    let bytes = std::fs::read(&path).map_err(|e| internal(format!("{}: {e}", path.display())))?;
    serde_json::from_slice(&bytes).map_err(|e| internal(format!("JSONDecodeError: {e}")))
}

/// A file's records, taken out of it.
fn take_records(files: &mut [(String, Value)], name: &str) -> Result<Vec<Rec>> {
    let f = files.iter_mut().find(|f| f.0 == name).ok_or_else(|| internal(format!("KeyError: {name}")))?;
    let Some(Value::Array(rs)) = f.1.get_mut("records").map(Value::take) else { return Err(internal("KeyError: 'records'")) };
    rs.into_iter().map(|r| match r {
        Value::Object(m) => Ok(m),
        _ => Err(internal("TypeError: a record that isn't an object")),
    }).collect()
}

/// A set's records before cleaning (raw_dataset). A curated record that is the same event as an NCEI one (same_as)
/// lends it its name and article; the Rodden library's charts are laid over them: one of an event the set has lends it
/// its time where it has none to the minute, one of an event it lacks joins it.
fn raw_dataset(name: &str, files: &mut [(String, Value)]) -> Result<Vec<Rec>> {
    let mut records = Vec::new();
    for f in set_files(name).unwrap_or(&[]) {
        records.extend(take_records(files, f)?);
    }
    // id -> the record that is the same event (a later one over an earlier)
    let mut same: HashMap<String, usize> = HashMap::new();
    for (i, r) in records.iter().enumerate() {
        if let Some(s) = r.get("same_as").filter(|v| py::truthy(v)) {
            same.insert(hashed(s)?, i);
        }
    }
    if !same.is_empty() {
        let lent: HashMap<usize, (Option<Value>, Option<Value>)> =
            same.values().map(|&i| (i, (records[i].get("name").cloned(), records[i].get("source").cloned()))).collect();
        records = records
            .into_iter()
            .filter(|r| !truthy(r.get("same_as")))
            .map(|mut r| {
                if let Some(i) = key(&r, "id")?.as_str().and_then(|id| same.get(id)) {
                    let (n, s) = &lent[i];
                    r.insert("name".into(), n.clone().ok_or_else(|| internal("KeyError: 'name'"))?);
                    r.insert("article".into(), s.clone().ok_or_else(|| internal("KeyError: 'source'"))?);
                    r.insert("landmark".into(), json!(true));
                }
                Ok(r)
            })
            .collect::<Result<_>>()?;
    }
    let ro = take_records(files, &format!("rodden_{name}"))?;
    let mut lend: HashMap<String, usize> = HashMap::new();
    for (i, r) in ro.iter().enumerate() {
        if truthy(r.get("same_as")) && truthy(r.get("time")) {
            lend.insert(hashed(&r["same_as"])?, i);
        }
    }
    let mut out: Vec<Rec> = records
        .into_iter()
        .map(|mut r| {
            let lender = key(&r, "id")?.as_str().and_then(|id| lend.get(id)).copied();
            if let Some(i) = lender.filter(|_| r.get("time_confidence").and_then(Value::as_str) != Some("exact")) {
                let l = &ro[i];
                let given = ["date", "time", "tz_east", "gregorian", "time_source"].map(|k| key(l, k).map(|v| (k, v.clone())));
                for g in given {
                    let (k, v) = g?;
                    r.insert(k.into(), v);
                }
                r.insert("time_confidence".into(), json!("exact"));
                r.insert("rodden_source".into(), key(l, "source")?.clone());
            }
            Ok(r)
        })
        .collect::<Result<_>>()?;
    out.extend(ro.into_iter().filter(|r| !truthy(r.get("same_as"))));
    Ok(out)
}

/// The year of a record's date, BCE negative (_year).
fn year(r: &Rec) -> Result<i64> {
    let d = text(r, "date")?;
    match d.strip_prefix('-') {
        Some(rest) => Ok(-int(rest.split('-').next().unwrap_or(""))?),
        None => int(d.split('-').next().unwrap_or("")),
    }
}

/// The earthquakes' (date, minute), which a tsunami at the same moment repeats (quake_moments).
fn quake_moments(records: &[Rec]) -> Result<HashSet<(String, String)>> {
    let mut out = HashSet::new();
    for r in records {
        if text(r, "id")?.starts_with("ea") && truthy(r.get("time")) {
            out.insert((text(r, "date")?.to_string(), head(text(r, "time")?, 5).to_string()));
        }
    }
    Ok(out)
}

/// Why a record is left out of the databases, or None to keep it (dropped): only events whose time is recorded exactly,
/// with their date and place, stay.
fn dropped(r: &Rec, moments: &HashSet<(String, String)>) -> Result<Option<&'static str>> {
    let id = text(r, "id")?;
    if id.starts_with("fi-") {
        return Ok(None);
    }
    if !truthy(r.get("time")) {
        return Ok(Some(if id.starts_with("el-") { "no oath time" } else { "no time" }));
    }
    let conf = r.get("time_confidence").and_then(Value::as_str);
    if conf != Some("exact") && !(id.starts_with("el-") && conf.is_some_and(|c| TIMED.contains(&c))) {
        return Ok(Some("time not exact"));
    }
    if !truthy(r.get("place")) {
        return Ok(Some("no place"));
    }
    if r.get("gregorian") == Some(&Value::Bool(false)) {
        return Ok(Some("julian date"));
    }
    let quake = matches!(r.get("type").and_then(Value::as_str), Some("earthquake" | "tsunami"));
    if (["ea", "ts"].contains(&head(id, 2)) || (id.starts_with("ro-") && quake)) && year(r)? < 1900 {
        return Ok(Some("before 1900"));
    }
    if id.starts_with("ts") && r.get("validity").map_or(Ok(4.0), number)? < 3.0 {
        return Ok(Some("doubtful tsunami"));
    }
    if id.starts_with("ts") && moments.contains(&(text(r, "date")?.to_string(), head(text(r, "time")?, 5).to_string())) {
        return Ok(Some("same as an earthquake"));
    }
    if id.starts_with("el-") && !truthy(r.get("oath_known")) {
        return Ok(Some("no oath time"));
    }
    Ok(None)
}

/// A set, cleaned (dataset): its files' notes, the records kept and how many were left out for each reason.
struct Dataset {
    about: Map<String, Value>,
    records: Vec<Rec>,
    removed: Map<String, Value>,
}

fn dataset(name: &str) -> Result<Dataset> {
    let mut files: Vec<(String, Value)> = Vec::new();
    for f in set_files(name).unwrap_or(&[]).iter().map(|f| f.to_string()).chain([format!("rodden_{name}")]) {
        let d = file(&f)?;
        files.push((f, d));
    }
    let mut about = Map::new();
    for (f, d) in &files {
        let a = d.get("_about").ok_or_else(|| internal("KeyError: '_about'"))?;
        if py::truthy(a) {
            about.insert(f.clone(), a.clone());
        }
    }
    let raw = raw_dataset(name, &mut files)?;
    let moments = quake_moments(&raw)?;
    let (mut records, mut removed) = (Vec::new(), Map::new());
    for r in raw {
        match dropped(&r, &moments)? {
            Some(why) => {
                let n = removed.get(why).and_then(Value::as_i64).unwrap_or(0);
                removed.insert(why.into(), json!(n + 1));
            }
            None => records.push(r),
        }
    }
    if name == "nations" {
        // a country whose primary chart was untimed: its earliest timed alternate becomes primary
        let iso = |r: &Rec| key(r, "iso2").map(Value::to_string);
        let mut has = HashSet::new();
        for r in &records {
            if py::truthy(key(r, "primary")?) {
                has.insert(iso(r)?);
            }
        }
        let years = records.iter().map(year).collect::<Result<Vec<i64>>>()?;
        let mut order: Vec<usize> = (0..records.len()).collect();
        order.sort_by_key(|&i| years[i]);
        // records.index(r) is r's own place: one equal to it and before it would have come first in the sort
        for i in order {
            let k = iso(&records[i])?;
            if !has.contains(&k) {
                records[i].insert("primary".into(), json!(true));
                has.insert(k);
            }
        }
    }
    Ok(Dataset { about, records, removed })
}

/// A set as its Research tab is sent it (payload), made the first time and kept as its text.
fn payload(name: &'static str) -> Result<Arc<String>> {
    static KEPT: OnceLock<Mutex<HashMap<&'static str, Arc<String>>>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    if let Some(t) = kept.lock().unwrap_or_else(|e| e.into_inner()).get(name) {
        return Ok(t.clone());
    }
    let d = dataset(name)?;
    let v = json!({"name": name, "about": d.about, "records": d.records, "removed": d.removed});
    let t = Arc::new(serde_json::to_string(&v).map_err(|e| internal(e.to_string()))?);
    Ok(kept.lock().unwrap_or_else(|e| e.into_inner()).entry(name).or_insert(t).clone())
}

/// GET /api/mundane/data/{name}: one of the Research tab's databases, as JSON text.
pub fn data(req: &Request) -> Result<String> {
    let seg = req.path.rsplit('/').next().unwrap_or("");
    let Some(&(name, _)) = SETS.iter().find(|s| s.0 == seg) else { return Err(Error::Http(404, "no such mundane database".into())) };
    Ok(payload(name)?.as_str().to_string())
}

/// The web's date order (_when): year (BCE negative), month, day, then the hour, an untimed day at noon.
fn when(r: &Rec) -> Result<(i64, i64, i64, i64)> {
    let d = text(r, "date")?;
    let parts: Vec<&str> = d.trim_start_matches('-').split('-').take(3).collect();
    let [y, m, dd] = parts[..] else { return Err(internal("ValueError: not enough values to unpack")) };
    let y = if d.starts_with('-') { -int(y)? } else { int(y)? };
    let h = if truthy(r.get("time")) { int(head(text(r, "time")?, 2))? } else { 12 };
    Ok((y, int(m)?, int(dd)?, h))
}

/// [value, count], most first, then a to z, an empty value as '—' (_top: the web's countBy).
fn top(values: Vec<String>) -> Vec<(String, usize)> {
    let mut count: HashMap<String, usize> = HashMap::new();
    for v in values {
        *count.entry(if v.is_empty() { "—".into() } else { v }).or_default() += 1;
    }
    let mut out: Vec<(String, usize)> = count.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

fn pairs(v: &[(String, usize)]) -> Value {
    Value::Array(v.iter().map(|(k, n)| json!([k, n])).collect())
}

/// The records sorted by a number, most first, ties in their order (`sorted(key=lambda r: -x)`), the first five.
fn most(mut v: Vec<(&Rec, f64)>) -> Vec<&Rec> {
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
    v.into_iter().take(5).map(|x| x.0).collect()
}

/// GET /api/mundane/summary: each set's Overview card without its records (summary): its size, span and country count,
/// its five top kinds and countries, and five notable records (the deadliest disasters, the most valuable companies,
/// else the latest), whole so that they open. Made once.
pub fn summary(_req: &Request) -> Result<Value> {
    static KEPT: OnceLock<Value> = OnceLock::new();
    if let Some(v) = KEPT.get() {
        return Ok(v.clone());
    }
    let mut out = Map::new();
    for (name, _) in SETS {
        let recs = dataset(name)?.records;
        let mut dated = recs.iter().filter(|r| truthy(r.get("date"))).map(|r| Ok((r, when(r)?))).collect::<Result<Vec<_>>>()?;
        dated.sort_by_key(|x| x.1);
        let notable: Vec<&Rec> = match name {
            "disasters" => {
                let dead = |r: &&Rec| matches!(r.get("deaths"), Some(v @ (Value::Number(_) | Value::Bool(_))) if py::truthy(v));
                most(recs.iter().filter(dead).map(|r| Ok((r, number(&r["deaths"])?))).collect::<Result<_>>()?)
            }
            "finance" => {
                // market_cap or valuation or 0
                let worth = |r| ["market_cap", "valuation"].iter().find_map(|k| Rec::get(r, *k).filter(|v| py::truthy(v)));
                most(recs.iter().filter_map(|r| worth(r).map(|w| Ok((r, number(w)?)))).collect::<Result<_>>()?)
            }
            _ => dated.iter().rev().take(5).map(|x| x.0).collect(),
        };
        let mut country = Vec::new();
        for r in recs.iter().filter(|r| truthy(r.get("country"))) {
            country.push(text(r, "country")?.to_string());
        }
        let countries = top(country);
        let kind_key = KIND.iter().find(|k| k.0 == name).map_or("type", |k| k.1);
        let mut kinds = Vec::new();
        for r in &recs {
            kinds.push(match r.get(kind_key) {
                Some(v) if py::truthy(v) => v.as_str().ok_or(Error::NotPorted("a kind that isn't text"))?.to_string(),
                _ => String::new(),
            });
        }
        let status = if name == "finance" {
            let mut m = Map::new();
            for r in &recs {
                let s = text(r, "status")?;
                let n = m.get(s).and_then(Value::as_i64).unwrap_or(0);
                m.insert(s.to_string(), json!(n + 1));
            }
            Value::Object(m)
        } else {
            Value::Null
        };
        out.insert(name.into(), json!({
            "count": recs.len(), "countries": countries.len(), "top_countries": pairs(&countries[..countries.len().min(5)]),
            "kinds": pairs(&top(kinds).into_iter().take(5).collect::<Vec<_>>()),
            "first": dated.first().map_or(Value::Null, |x| x.0["date"].clone()), "last": dated.last().map_or(Value::Null, |x| x.0["date"].clone()),
            "notable": notable, "status": status,
        }));
    }
    Ok(KEPT.get_or_init(|| Value::Object(out)).clone())
}

/// Every set's dated records by id (_index), each as much of it as makes its chart. Made once.
fn index() -> Result<&'static HashMap<String, Rec>> {
    static INDEX: OnceLock<HashMap<String, Rec>> = OnceLock::new();
    if let Some(i) = INDEX.get() {
        return Ok(i);
    }
    let mut idx = HashMap::new();
    for (name, _) in SETS {
        for r in dataset(name)?.records {
            if truthy(r.get("date")) {
                let slim: Rec = CHART_KEYS.iter().filter_map(|k| r.get(*k).map(|v| (k.to_string(), v.clone()))).collect();
                idx.insert(hashed(key(&r, "id")?)?, slim);
            }
        }
    }
    Ok(INDEX.get_or_init(|| idx))
}

/// A record's moment as birth data; a record without a time is its local noon (birth_of).
fn birth_of(r: &Rec) -> Result<Birth> {
    let date = text(r, "date")?;
    let parts = date.trim_start_matches('-').split('-').map(int).collect::<Result<Vec<i64>>>()?;
    let [y, m, d] = parts[..] else { return Err(internal("ValueError: a date of three parts")) };
    let y = if date.starts_with('-') { -y } else { y };
    let mut hh = 12.0;
    if truthy(r.get("time")) {
        let parts = text(r, "time")?.split(':').map(|x| float(&json!(x))).collect::<Result<Vec<f64>>>()?;
        let minutes = *parts.get(1).ok_or_else(|| internal("IndexError: list index out of range"))?;
        hh = parts[0] + minutes / 60.0 + parts.get(2).copied().unwrap_or(0.0) / 3600.0;
    }
    let small = |n: i64| i32::try_from(n).map_err(|_| Error::NotPorted("a mundane date past 32 bits"));
    Ok(Birth {
        year: small(y)?,
        month: small(m)?,
        day: small(d)?,
        hour_local: hh,
        tz_east_hours: float(key(r, "tz_east")?)?,
        longitude_east: float(key(r, "lon")?)?,
        latitude: float(key(r, "lat")?)?,
        altitude_m: 0.0,
        gregorian: r.get("gregorian").map_or(true, py::truthy),
        place: r.get("place").map_or_else(String::new, |v| v.as_str().map_or_else(|| v.to_string(), str::to_string)),
        pressure_hpa: 1013.25,
        temperature_c: 20.0,
    })
}

/// (max_jd, kind) of every solar and lunar eclipse in a century (_eclipses), kept.
fn eclipses(century: i64) -> Result<Arc<Vec<(f64, &'static str)>>> {
    static KEPT: OnceLock<Mutex<HashMap<i64, Arc<Vec<(f64, &'static str)>>>>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    if let Some(v) = kept.lock().unwrap_or_else(|e| e.into_inner()).get(&century) {
        return Ok(v.clone());
    }
    let year = |c: i64| i32::try_from(c * 100).map_err(|_| Error::NotPorted("an eclipse past 32-bit years"));
    let (y0, y1) = (year(century)?, year(century + 1)?);
    let (jd0, jd1) = (julian_day_ut(y0, 1, 1, 0.0, y0 >= 1583), julian_day_ut(y1, 1, 1, 0.0, y1 >= 1583));
    let cfg = Config::default();
    let mut out = Vec::new();
    for kind in ["solar", "lunar"] {
        let mut j = jd0;
        loop {
            let e = next_eclipse(j, kind, None, false, &cfg)?;
            if e.max_jd > jd1 {
                break;
            }
            out.push((e.max_jd, kind));
            j = e.max_jd + 1.0;
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal).then_with(|| a.1.cmp(b.1)));
    let v = Arc::new(out);
    Ok(kept.lock().unwrap_or_else(|e| e.into_inner()).entry(century).or_insert(v).clone())
}

/// Signed days from the nearest eclipse of this kind, negative when the eclipse comes after (_nearest_eclipse).
fn nearest_eclipse(jd: f64, kind: &str) -> Result<Value> {
    // the century of the moment, near enough at the edges
    let c = py::trunc(py::floordiv(jd - 1_721_425.5, 36_524.25)).ok_or_else(|| internal("OverflowError"))?;
    let mut best: Option<f64> = None;
    for cc in [c - 1, c, c + 1] {
        for &(ejd, k) in eclipses(cc)?.iter() {
            if k == kind && best.is_none_or(|b| (jd - ejd).abs() < b.abs()) {
                best = Some(jd - ejd);
            }
        }
    }
    Ok(best.map_or(Value::Null, |b| json!(py::round(b, 2))))
}

/// A moment's factors (_factors): each graha's sign, nakshatra, retrogression and house from the Lagna (when timed),
/// the Lagna's sign, the local weekday, the tithi and phase (when the day is known), the nearest eclipses.
fn factors(jd: f64, b: &Birth, cfg: &Config, timed: bool, moon_ok: bool, with_eclipses: bool) -> Result<Map<String, Value>> {
    let pos = planet_positions(jd, cfg, Some(b), false)?;
    let lon = |n: &str| pos.iter().find(|p| p.0 == n).map(|p| &p.1).ok_or_else(|| internal(format!("KeyError: {}", py::repr_str(n))));
    let lagna = if timed { Some(lagna_at(&mut swisseph::lock(), jd, b, cfg)?) } else { None };
    let sign = |x: f64| py::floordiv(x, 30.0) as i64;
    let mut rows = Map::new();
    for n in BODIES {
        if n == "Moon" && !moon_ok {
            continue;
        }
        let p = lon(n)?;
        let retro = i64::from(p.retrograde && n != "Rahu" && n != "Ketu");
        let house = lagna.map_or(Value::Null, |l| json!((sign(p.lon) - sign(l)).rem_euclid(12) + 1));
        rows.insert(n.into(), json!([sign(p.lon), py::floordiv(p.lon * 3.0, 40.0) as i64, retro, house]));
    }
    let weekday = py::trunc(jd + b.tz_east_hours / 24.0 + 1.5).ok_or_else(|| internal("OverflowError"))?.rem_euclid(7);
    let mut out = Map::new();
    out.insert("p".into(), Value::Object(rows));
    out.insert("lagna".into(), lagna.map_or(Value::Null, |l| json!(sign(l))));
    out.insert("weekday".into(), json!(weekday));
    if moon_ok {
        let el = py::rem(lon("Moon")?.lon - lon("Sun")?.lon, 360.0);
        out.insert("tithi".into(), json!(py::floordiv(el, 12.0) as i64 + 1));
        out.insert("phase".into(), json!(py::round(el, 1)));
    }
    if with_eclipses {
        out.insert("solar".into(), nearest_eclipse(jd, "solar")?);
        out.insert("lunar".into(), nearest_eclipse(jd, "lunar")?);
    }
    Ok(out)
}

/// One chosen event's factors (_event_factors).
fn event_factors(id: &str, r: &Rec, cfg: &Config) -> Result<Map<String, Value>> {
    let b = birth_of(r)?;
    let conf = match r.get("time_confidence") {
        None => Some("date"),
        Some(v) => v.as_str(),
    };
    let timed = conf.is_some_and(|c| TIMED.contains(&c));
    let jd = b.jd_ut();
    let year = b.year;
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    out.insert("jd".into(), json!(py::round(jd, 4)));
    out.insert("year".into(), json!(year));
    out.insert("timed".into(), json!(timed));
    out.extend(factors(jd, &b, cfg, timed, conf != Some("month"), (-2000..=2200).contains(&year))?);
    Ok(out)
}

/// POST /api/mundane/patterns: the chosen events' factors and a control sample's, random moments over the same years
/// at the events' own places (patterns).
pub fn patterns(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let Some(obj) = b.as_object() else { return Err(Error::Invalid("the body: an object".into())) };
    let Some(Value::Array(given)) = obj.get("ids") else { return Err(Error::Invalid("ids: a list".into())) };
    if given.len() > 20_000 {
        return Err(Error::Invalid("ids: at most 20000 items".into()));
    }
    let ids = given.iter().map(|v| v.as_str().ok_or_else(|| Error::Invalid("ids: strings".into()))).collect::<Result<Vec<&str>>>()?;
    let s = Settings::from_request(obj.get("settings"))?;
    let index = index()?;
    let mut seen = HashSet::new();
    let mut known: Vec<&str> = ids.iter().copied().filter(|i| seen.insert(*i) && index.contains_key(*i)).collect();
    let capped = known.len() > MAX_EVENTS;
    known.truncate(MAX_EVENTS);
    let cfg = s.config();
    let events = known.iter().map(|i| event_factors(i, &index[*i], &cfg)).collect::<Result<Vec<_>>>()?;
    let mut control = Vec::new();
    if !events.is_empty() {
        let jds: Vec<f64> = events.iter().map(|e| e["jd"].as_f64().unwrap_or(0.0)).collect();
        let (mut lo, mut hi) = (jds.iter().copied().fold(f64::INFINITY, f64::min), jds.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        if hi - lo < 365.25 {
            // one season is no baseline for the slow planets: widen to a year either side
            (lo, hi) = (lo - 365.25, hi + 365.25);
        }
        let mut rng = Random::from_text(&format!("{}:{lo:.3}:{hi:.3}", events.len()));
        let recs: Vec<&Rec> = known.iter().map(|i| &index[*i]).collect();
        let timed_share = events.iter().filter(|e| e["timed"] == json!(true)).count() as f64 / events.len() as f64;
        for _ in 0..CONTROL {
            let jd = rng.uniform(lo, hi);
            let r = recs[rng.below(recs.len())];
            let place = Birth {
                year: 2000,
                month: 1,
                day: 1,
                hour_local: 12.0,
                tz_east_hours: 0.0,
                longitude_east: float(key(r, "lon")?)?,
                latitude: float(key(r, "lat")?)?,
                altitude_m: 0.0,
                gregorian: true,
                place: String::new(),
                pressure_hpa: 1013.25,
                temperature_c: 20.0,
            };
            let timed = rng.random() < timed_share;
            let mut c = Map::new();
            c.insert("jd".into(), json!(py::round(jd, 4)));
            c.insert("timed".into(), json!(timed));
            c.extend(factors(jd, &place, &cfg, timed, true, true)?);
            control.push(Value::Object(c));
        }
    }
    let unknown: HashSet<&str> = ids.iter().copied().filter(|i| !index.contains_key(*i)).collect();
    Ok(json!({"events": events, "control": control, "capped": capped, "unknown": unknown.len()}))
}
