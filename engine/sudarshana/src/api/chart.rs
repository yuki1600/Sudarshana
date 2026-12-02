//! POST /api/chart: the chart itself, as the engines read it (server/service.py `_raw` and `build_chart`): the build, the
//! outer grahas, and the nakshatra correction of a tropical chart read with sidereal nakshatras.

use serde_json::{json, Value};

use super::{body, Request};
use crate::birth;
use crate::ephemeris::{ayanamsa_value, build_chart, planet_positions_with, Config};
use crate::error::{Error, Result};
use crate::settings::Settings;

/// The chart of a request's birth and settings as service._raw builds it (no `adjust` yet: a mode's moved bodies are the
/// Python's until the modes are ported).
pub fn chart_of(b: &Value) -> Result<serde_json::Map<String, Value>> {
    let bi = birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?;
    if !bi.adjust.is_null() {
        return Err(Error::NotPorted("a mode's moved bodies (adjust)"));
    }
    let settings = Settings::from_request(b.get("settings"))?;
    let cfg = settings.config();
    let birth = bi.birth;
    let mut s = swisseph::lock();
    let ch = build_chart(&mut s, &birth, &cfg, "PORPHYRY", true)?;
    let mut out = ch.to_json();
    let all = planet_positions_with(&mut s, birth.jd_ut(), &cfg, Some(&birth), true)?;
    let outer: serde_json::Map<String, Value> =
        all.iter().filter(|(n, _)| ["Uranus", "Neptune", "Pluto"].contains(n)).map(|(n, p)| (n.to_string(), json!(p.lon))).collect();
    out.insert("outer".into(), Value::Object(outer));
    let correction = if settings.bool("sidereal_nakshatras_in_tropical") && settings.str("ayanamsa") == "TROPICAL" {
        // Spica fixed in the middle of Chitra
        let spica = Config { ayanamsa: "CUSTOM_STAR".into(), custom_star: Some(",alVir".into()), custom_star_longitude: 180.0,
                             custom_star_fixed_plane: false, ..cfg.clone() };
        -ayanamsa_value(&mut s, birth.jd_ut(), &spica, None)?
    } else {
        0.0
    };
    out.insert("nakshatra_correction".into(), json!(correction));
    Ok(out)
}

pub fn chart(req: &Request) -> Result<Value> {
    Ok(Value::Object(chart_of(&body(req)?)?))
}
