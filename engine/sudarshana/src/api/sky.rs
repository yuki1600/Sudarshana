//! GET /api/sky: the nine grahas at this moment, for the sign-in page (server/app/file_routes.py `sky`). Public, since
//! the sky is no one's data; the app's own defaults (Pushya-paksha ayanamsa), so the sign-in chart agrees with a new
//! chart made now.

use serde_json::{json, Map, Value};

use super::Request;
use crate::ephemeris::{julian_day_ut, planet_positions};
use crate::error::Result;
use crate::settings::Settings;

pub fn sky(_req: &Request) -> Result<Value> {
    let (y, m, d, h, mi, s) = crate::time::utc_now();
    let jd = julian_day_ut(y, m, d, h as f64 + mi as f64 / 60.0 + s as f64 / 3600.0, true);
    at(jd)
}

/// The sky at `jd` (UT), as /api/sky answers it.
pub fn at(jd: f64) -> Result<Value> {
    let cfg = Settings::default().with(&[("ayanamsa", json!("PUSHYA_PAKSHA")), ("house_type", json!(3))])?.config();
    let mut out = Map::new();
    for (name, p) in planet_positions(jd, &cfg, None, false)? {
        out.insert(name.to_string(), json!({"lon": p.lon, "retrograde": p.retrograde}));
    }
    Ok(Value::Object(out))
}
