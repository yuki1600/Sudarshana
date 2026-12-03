//! Remedies and the reference pages (server/remedies.py, server/app/file_routes.py): GET /api/remedies/topics (the Sri
//! Vaishnava and BPHS remedy catalogues), POST /api/remedies/chart (the birth conditions of BPHS Ch. 85-96, and which of
//! the conditional chapters apply), GET /api/calculations/topics (the Calculations tab's explainers) and GET /api/colors
//! (Preferences > Colors: the 125 colours and their groups). The files are read on each request, as the Python reads them.

use serde_json::{json, Map, Value};

use super::ctx;
use super::{body, Request};
use crate::ephemeris::{next_eclipse, panchanga};
use crate::error::{Error, Result};
use crate::py;

/// A file of webos/data, read now.
fn data(name: &str) -> Result<Value> {
    let path = std::path::Path::new(&crate::paths::get().data).join(name);
    let text = std::fs::read_to_string(&path).map_err(|e| Error::Internal(format!("{}: {e}", path.display())))?;
    serde_json::from_str(&text).map_err(|e| Error::Internal(format!("{name}: {e}")))
}

/// GET /api/remedies/topics
pub fn topics(_req: &Request) -> Result<Value> {
    Ok(json!({"vaishnava": data("remedies_vaishnava.json")?, "bphs": data("remedies_bphs.json")?}))
}

/// GET /api/calculations/topics
pub fn calculation_topics(_req: &Request) -> Result<Value> {
    data("calculations_topics.json")
}

/// GET /api/colors
pub fn colors(_req: &Request) -> Result<Value> {
    let d = data("colours.json")?;
    let get = |k: &str| d.get(k).cloned().ok_or_else(|| Error::Internal(format!("KeyError: '{k}'")));
    Ok(json!({"groups": get("groups")?, "colours": get("colours")?}))
}

/// ephemeris.panchanga's tithi 0..29: 28 Krishna Chaturdashi, 29 Amavasya; yoga 16 Vyatipata; karana 6 Vishti (Bhadra).
const AMAVASYA: i64 = 29;
const KRISHNA_CHATURDASHI: i64 = 28;
const VYATIPATA: i64 = 16;

/// The water-fire junctions: the last and first padas of Revati-Ashwini, Ashlesha-Magha, Jyeshtha-Mula.
fn moon_gandanta(lon: f64) -> bool {
    let x = py::rem(lon, 120.0);
    !(10.0 / 3.0 <= x && x < 120.0 - 10.0 / 3.0)
}

/// The last 6 ghatis of Jyeshtha and the first 8 of Mula.
fn abhukta_mula(moon: f64) -> bool {
    (240.0 - (13.3333333333 * 6.0 / 60.0) <= moon && moon < 240.0) || (240.0 <= moon && moon < 240.0 + (13.3333333333 * 8.0 / 60.0))
}

/// The Jyeshtha-Mula nakshatra gandanta: the last 2 ghatis of Jyeshtha and the first 2 of Mula.
fn jyeshtha_gandanta(moon: f64) -> bool {
    let span = 13.3333333333;
    240.0 - (span * 2.0 / 60.0) <= moon && moon < 240.0 + (span * 2.0 / 60.0)
}

/// The Sun within half a degree of a sign's edge.
fn sankranti(sun: f64) -> bool {
    let rem = py::rem(sun, 30.0);
    rem <= 0.5 || rem >= 30.0 - 0.5
}

/// An eclipse's greatest moment within 0.75 days of birth (a search that fails counts as none).
fn near_eclipse(jd: f64, cfg: &crate::ephemeris::Config) -> bool {
    let orb = 0.75;
    ["solar", "lunar"].iter().any(|kind| next_eclipse(jd - orb, kind, None, false, cfg).is_ok_and(|e| (e.max_jd - jd).abs() <= orb))
}

/// POST /api/remedies/chart: remedies.chart_flags.
pub fn chart_flags(req: &Request) -> Result<Value> {
    let c = ctx::from_body(&body(req)?)?;
    let p = panchanga(&mut swisseph::lock(), &c.birth, c.lon("Sun"), c.lon("Moon"), py::index(c.ch.lagna_lon, 30.0), &c.cfg)?;
    let (sun, moon) = (c.lon("Sun"), c.lon("Moon"));
    let int = |k: &str| p[k].as_i64().unwrap_or(0);
    let (tithi, yoga, karana) = (int("tithi"), int("yoga"), int("karana"));
    let flags: Vec<(&str, bool)> = vec![
        ("amavasya", tithi == AMAVASYA),
        ("krishna_chaturdashi", tithi == KRISHNA_CHATURDASHI),
        ("bhadra_yoga", karana == 6 || yoga == VYATIPATA), // Bhadra karana or Vyatipata (Ch. 88)
        ("vyatipata", yoga == VYATIPATA),
        ("sankranti", sankranti(sun)),
        ("gandanta", moon_gandanta(moon)),
        ("abhukta_mula", abhukta_mula(moon)),
        ("jyeshtha_gandanta", jyeshtha_gandanta(moon)),
        ("eclipse", near_eclipse(c.birth.jd_ut(), &c.cfg)),
        // not to be told from the birth alone, without the family's
        ("family_nakshatra", false),
        ("daughter_after_three_sons", false),
        ("unusual_delivery", false),
        ("inauspicious_list", true), // the overview chapter: listed when any flag is, else for browsing
    ];
    let flag = |k: &str| flags.iter().find(|(n, _)| *n == k).map(|x| x.1);
    let any = flags.iter().any(|(k, on)| *on && !["inauspicious_list", "family_nakshatra", "daughter_after_three_sons", "unusual_delivery"].contains(k));
    let bphs = data("remedies_bphs.json")?;
    let mut applicable: Vec<Value> = Vec::new();
    for e in bphs.get("conditional").and_then(Value::as_array).cloned().unwrap_or_default() {
        let cond = e.get("condition").cloned().unwrap_or(Value::Null);
        if cond == "inauspicious_list" {
            if any {
                applicable.push(e.get("id").cloned().ok_or_else(|| Error::Internal("KeyError: 'id'".into()))?);
            }
            continue;
        }
        let on = cond.as_str().and_then(flag).unwrap_or(false);
        if on {
            applicable.push(e.get("id").cloned().ok_or_else(|| Error::Internal("KeyError: 'id'".into()))?);
        }
    }
    let flags_json: Map<String, Value> = flags.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    Ok(json!({"flags": flags_json, "applicable": applicable,
              "panchanga": {"tithi": tithi, "yoga": yoga, "nakshatra": int("nakshatra"), "karana": karana}}))
}
