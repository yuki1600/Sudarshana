//! Chart files and the sample charts (server/app/file_routes.py): reading a .jhd or .vs file, writing one, and the
//! samples a new account starts with.

use serde_json::{json, Value};

use super::{body, Request};
use crate::birth;
use crate::coerce;
use crate::error::{Error, Result};
use crate::jhd::{self, JhdOut, VS_FORMAT};

fn content_of(req: &Request) -> Result<String> {
    let b = body(req)?;
    b.get("content").and_then(Value::as_str).map(str::to_string).ok_or_else(|| Error::Invalid("content: a string".into()))
}

/// POST /api/jhd/parse: a chart file, either kind: a .vs file (JSON, or an older .s) or a .jhd (lines of text).
pub fn parse(req: &Request) -> Result<Value> {
    jhd::parse_file(&content_of(req)?)
}

fn opt<T>(b: &Value, key: &str, get: impl Fn(&Value) -> Option<T>, default: T) -> Result<T> {
    match b.get(key) {
        None => Ok(default),
        Some(v) => get(v).ok_or_else(|| Error::Invalid(format!("{key}: not a valid value"))),
    }
}

/// The moment a .vs file was saved, as Python's datetime.now(timezone.utc).isoformat(timespec="seconds").
fn saved_utc() -> String {
    let (y, m, d, h, mi, s) = crate::time::utc_now();
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}+00:00")
}

/// POST /api/jhd/export: the chart as a file of the kind asked for.
pub fn export(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let birth = birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?.birth;
    let s = |k: &str| opt(&b, k, |v| coerce::string(v).map(str::to_string), String::new());
    let (city, country, name, state, notes) = (s("city")?, s("country")?, s("name")?, s("state")?, s("notes")?);
    let dst = opt(&b, "dst", coerce::boolean, false)?;
    let zone = |k: &str| match b.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => coerce::float(v).map(Some).ok_or_else(|| Error::Invalid(format!("{k}: a number"))),
    };
    let (standard, daylight) = (zone("tz_standard_east")?, zone("tz_dst_east")?);
    let gender = opt(&b, "gender", coerce::int, 0)?;
    if !(0..=2).contains(&gender) {
        return Err(Error::Invalid("gender: 0 to 2".into()));
    }
    let format = opt(&b, "format", |v| v.as_str().map(str::to_string), "jhd".to_string())?;
    let tz = birth.tz_east_hours;
    match format.as_str() {
        "vs" | "s" => {
            let doc = json!({
                "format": VS_FORMAT, "version": 1, "app": "Sudarshana", "saved_utc": saved_utc(), "name": name,
                "birth": crate::birth::to_json(&birth),
                "meta": {"city": city, "state": state, "country": country, "dst": dst, "tz_standard_east": standard.unwrap_or(tz),
                         "tz_dst_east": daylight.unwrap_or(tz), "gender": gender},
                "notes": notes,
            });
            Ok(json!({"content": serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n"}))
        }
        "jhd" => Ok(json!({"content": jhd::serialize_jhd(&JhdOut {
            birth: &birth, city: &city, country: &country, dst, tz_standard_east: standard.unwrap_or(tz),
            tz_dst_east: daylight.unwrap_or(tz), field18: gender,
        })})),
        _ => Err(Error::Invalid("format: jhd, vs or s".into())),
    }
}

fn samples_dir() -> std::path::PathBuf {
    std::path::Path::new(&crate::paths::get().data).join("sample_charts")
}

/// The sample charts' names: the .jhd files of data/sample_charts, sorted.
pub fn sample_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(samples_dir()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str().and_then(|f| f.strip_suffix(".jhd")).map(str::to_string))
        .collect();
    names.sort();
    names
}

/// GET /api/samples.
pub fn samples(_req: &Request) -> Result<Value> {
    Ok(json!(sample_names()))
}

/// A sample chart's .jhd text, or None for a name not in the listing (so no path can reach another file).
pub fn sample_text(name: &str) -> Option<String> {
    if !sample_names().iter().any(|n| n == name) {
        return None;
    }
    std::fs::read(samples_dir().join(format!("{name}.jhd"))).ok().map(|b| crate::py::read_text(&b))
}

/// GET /api/samples/{name}.
pub fn sample(req: &Request) -> Result<Value> {
    let name = req.path.strip_prefix("/api/samples/").unwrap_or("");
    let content = sample_text(name).ok_or_else(|| Error::Http(404, "no such sample chart".into()))?;
    Ok(json!({"name": name, "content": content}))
}

/// The category the sample charts are saved under, and the name each takes where its file's differs (server/auth.py).
const SAMPLE_CATEGORY: &str = "Sample charts";
const SAMPLE_NAMES: [(&str, &str); 1] = [("Author of this software", "PVR Narasimha Rao")];

/// The sample charts as (name, .vs file), as a new account gets them (auth.py `sample_charts`): the desktop app's charts
/// folder starts with them. A file it can't read is left out.
pub fn sample_charts() -> Vec<(String, String)> {
    let at = saved_utc();
    let mut out = Vec::new();
    for file in sample_names() {
        let Some(p) = sample_text(&file).and_then(|t| jhd::parse_jhd(&t).ok()) else { continue };
        let name = SAMPLE_NAMES.iter().find(|(f, _)| *f == file).map_or(file.clone(), |(_, n)| n.to_string());
        let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let field18 = p.get("field18").cloned().filter(|v| v.as_i64() != Some(0)).unwrap_or(json!(0));
        let vs = json!({
            "format": VS_FORMAT, "version": 1, "app": "Sudarshana", "saved_utc": at, "name": name,
            "birth": crate::birth::to_json(&jhd::to_birth(&p)),
            "meta": {"city": s("city"), "state": s("state"), "country": s("country"), "dst": p.get("dst").and_then(Value::as_bool).unwrap_or(false),
                     "tz_standard_east": p["tz_standard_east"], "tz_dst_east": p["tz_dst_east"], "gender": field18},
            "notes": "", "category": SAMPLE_CATEGORY,
        });
        out.push((name, serde_json::to_string_pretty(&vs).unwrap_or_default() + "\n"));
    }
    out
}
