//! POST /api/aspect_table (server/windows.py `aspect_table`, BPHS 26): the aspect of each of Sun .. Ketu on the others
//! and on the 12 houses, in chart D-d. Virupas are cut to a whole number; a planet's name is coloured by its relation to
//! the lord of its sign, a house's number by its relation to that house's lord.

use serde_json::{json, Value};

use super::ctx::{self, Ctx, PLANETS};
use super::{body, panel, Request};
use crate::coerce;
use crate::error::{Error, Result};
use crate::natal as N;
use crate::py;
use crate::shadbala::{self as SB, aspect_value, compound_relationships};
use crate::strength as SS;
use crate::vargas as V;

pub const CLASS_NAMES: [&str; 6] = ["Self", "Great friend", "Friend", "Neutral", "Enemy", "Great enemy"];
pub const ORDINAL: [&str; 12] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];
pub const PLANET_ABBR: [&str; 9] = ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
const REFS: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];

/// The table, as windows.aspect_table gives it.
pub fn table(c: &Ctx, d: i64, reference: usize) -> Result<Value> {
    let s = &c.s;
    let opt = c.varga_options();
    let nine = c.nine();
    let lons: Vec<f64> = nine.iter().map(|&x| V::varga_longitude(x, d, &opt)).collect::<Result<_>>()?;
    let signs: Vec<i64> = nine.iter().map(|&x| V::varga_sign(x, d, &opt)).collect::<Result<_>>()?;
    let compound = compound_relationships(&signs[1..]);
    let mut retro = vec![false];
    retro.extend(PLANETS.iter().map(|p| c.retrograde(p)));
    let houses: Vec<f64> = if reference == 0 && d == 1 {
        let middle = s.bool("house_cusp_in_middle");
        panel::bhavas(c, 0)?.iter().map(|x| if middle { x.1 } else { x.0 }).collect()
    } else {
        let step = if s.bool("bhava_nodes_reversed") && matches!(reference, 8 | 9) { -30.0 } else { 30.0 };
        (0..12).map(|i| py::rem(lons[reference] + i as f64 * step, 360.0)).collect()
    };
    let natures = {
        let mut sw = swisseph::lock();
        SB::chart_shadbala(&mut sw, &c.birth, &c.ch, &c.cfg)?.natures
    };
    let scale = s.float("aspect_full") / 100.0;
    let parasara = s.bool("aspect_parasara");
    let value = |target: f64, p: usize| (aspect_value(target - lons[p], p as i64, parasara) * scale).trunc() as i64;
    let mut rows = Vec::new();
    for p in 1..10 {
        let marks: Vec<&str> = if p <= 7 {
            match N::graha_dignity(PLANETS[p - 1], lons[p]) {
                "Exalted" => vec!["exalted"],
                "Debilitated" => vec!["debilitated"],
                "Moolatrikona" => vec!["moolatrikona"],
                _ => vec![],
            }
        } else {
            [("exalted", SS::exaltation(p)), ("debilitated", SS::debilitation(p)), ("moolatrikona", SS::moolatrikona(p))]
                .iter()
                .filter(|(_, t)| *t == signs[p])
                .map(|(m, _)| *m)
                .collect()
        };
        let rel = compound[p - 1][SS::SIGN_LORDS[signs[p] as usize] - 1];
        let cells: Vec<Value> = (1..10)
            .map(|q| if q == p || (p.min(q) == 8 && p.max(q) == 9) { Value::Null } else { json!(value(lons[q], p)) })
            .collect();
        let hs: Vec<i64> = houses.iter().map(|&x| value(x, p)).collect();
        let lord_class: Vec<i64> = houses
            .iter()
            .map(|&x| compound[p - 1][SS::SIGN_LORDS[py::floordiv(py::rem(x, 360.0), 30.0) as usize] - 1])
            .collect();
        rows.push(json!({"body": PLANET_ABBR[p - 1], "marks": marks, "relation": CLASS_NAMES[rel as usize],
                         "benefic": p <= 7 && natures[p - 1] > 0, "retro": retro[p],
                         "combust": N::is_combust(p, &lons, &retro, s.bool("combustion_by_motion"), s.bool("combustion_classical")),
                         "cells": cells, "houses": hs, "lord_class": lord_class}));
    }
    Ok(json!({"title": if d == 1 { "Rasi".to_string() } else { format!("D-{d}") }, "full": s.get("aspect_full"),
              "reference": REFS[reference], "bodies": PLANET_ABBR, "houses": ORDINAL, "rows": rows, "names": CLASS_NAMES}))
}

pub fn aspect_table(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let d = match b.get("division") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("division: one of the divisions".into()))?,
    };
    let reference = match b.get("ref") {
        None => 0,
        Some(v) => coerce::int(v).filter(|r| (0..=9).contains(r)).ok_or_else(|| Error::Invalid("ref: 0 to 9".into()))?,
    };
    let c = ctx::from_body(&b)?;
    table(&c, d, reference as usize)
}
