//! Basics > Houses and KP (server/houses.py): POST /api/houses, each bhava's start, cusp, end and occupants in the
//! chosen system, from the lagna or a graha; POST /api/kp, the star lord and five levels of Vimsottari sub lords of
//! each body and each bhava's cusp (core_logic/kp_astrology.py `get_kp_sub_levels`).

use serde_json::{json, Value};

use super::ctx::{self, Ctx, PLANETS};
use super::panel::bhavas;
use super::{body, Request};
use crate::coerce;
use crate::error::{Error, Result};
use crate::houses::house_of;
use crate::py;

const ORDINAL: [&str; 12] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];

fn abbr(name: &str) -> &'static str {
    match name {
        "Sun" => "Su",
        "Moon" => "Mo",
        "Mars" => "Ma",
        "Mercury" => "Me",
        "Jupiter" => "Ju",
        "Venus" => "Ve",
        "Saturn" => "Sa",
        "Rahu" => "Ra",
        "Ketu" => "Ke",
        "Uranus" => "Ur",
        "Neptune" => "Ne",
        _ => "Pl",
    }
}

/// houses._bodies: the lagna, the nine grahas and the outer planets by their abbreviations (an adjusted chart's own
/// positions).
fn bodies(c: &Ctx) -> Vec<(String, f64)> {
    let mut out = vec![("As".to_string(), c.ch.lagna_lon)];
    out.extend(PLANETS.iter().map(|p| (abbr(p).to_string(), c.lon(p))));
    out.extend(c.outer.iter().map(|(n, x)| (abbr(n).to_string(), *x)));
    out
}

/// The `ref` of a HousesReq: the reference for the houses, 0 (the lagna) .. 9 (Ketu).
fn reference(b: &Value) -> Result<usize> {
    match b.get("ref") {
        None => Ok(0),
        Some(v) => coerce::int(v).filter(|r| (0..=9).contains(r)).map(|r| r as usize).ok_or_else(|| Error::Invalid("ref: 0 to 9".into())),
    }
}

/// POST /api/houses: houses.houses.
pub fn houses(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let r = reference(&b)?;
    let c = ctx::from_body(&b)?;
    let bh = bhavas(&c, r)?;
    let mut occupants: Vec<Vec<String>> = vec![Vec::new(); 12];
    for (label, lon) in bodies(&c) {
        occupants[house_of(lon, &bh)].push(label);
    }
    Ok(Value::Array(bh.iter().zip(occupants).enumerate().map(|(i, (&(s, m, e), occ))| {
        json!({"house": ORDINAL[i], "start": s, "cusp": m, "end": e, "occupants": occ})
    }).collect()))
}

/// The Vimsottari order of the lords and their years (kp_astrology VIMSHOTTARI_CYCLE, KP_DASA_YEARS).
const CYCLE: [&str; 9] = ["Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury"];
const YEARS: [f64; 9] = [7.0, 20.0, 6.0, 10.0, 7.0, 18.0, 16.0, 19.0, 17.0];

/// kp_astrology.get_kp_sub_levels: the star lord, then `levels` nested Vimsottari sub lords, each level dividing its
/// parent's span in the dasa's proportions from the parent's lord.
pub fn kp_sub_levels(longitude: f64, levels: usize) -> Result<Vec<&'static str>> {
    let span0 = 360.0 / 27.0;
    let lon = py::norm360(longitude);
    let nak = py::index(lon, span0);
    let mut lord = *CYCLE.get(nak.rem_euclid(9) as usize).filter(|_| (0..27).contains(&nak))
        .ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?;
    let (mut start, mut span) = (nak as f64 * span0, span0);
    let mut out = vec![lord];
    for _ in 0..levels {
        let first = CYCLE.iter().position(|&p| p == lord).unwrap_or(0);
        let offset = lon - start;
        let mut accum = 0.0;
        let (mut chosen, mut chosen_span, mut chosen_start) = (lord, span, start);
        for step in 0..9 {
            let k = (first + step) % 9;
            let seg = YEARS[k] / 120.0 * span;
            if accum + seg > offset || step == 8 {
                (chosen, chosen_span, chosen_start) = (CYCLE[k], seg, start + accum);
                break;
            }
            accum += seg;
        }
        out.push(chosen);
        (lord, start, span) = (chosen, chosen_start, chosen_span);
    }
    Ok(out)
}

/// POST /api/kp: houses.kp.
pub fn kp(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let r = reference(&b)?;
    let c = ctx::from_body(&b)?;
    let mut rows = bodies(&c);
    let bh = bhavas(&c, r)?;
    // the house's cusp: its middle, or its start when the ascendant starts the first house
    let middle = c.s.bool("house_cusp_in_middle");
    rows.extend(bh.iter().enumerate().map(|(i, &(s, m, _))| (format!("{} bhava", ORDINAL[i]), if middle { m } else { s })));
    let out: Vec<Value> = rows.into_iter().map(|(label, lon)| -> Result<Value> {
        let lords: Vec<&str> = kp_sub_levels(lon, 5)?.into_iter().map(abbr).collect();
        Ok(json!({"label": label, "lon": lon, "lords": lords}))
    }).collect::<Result<_>>()?;
    Ok(Value::Array(out))
}
