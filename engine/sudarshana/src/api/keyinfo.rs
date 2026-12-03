//! POST /api/key_info: the Key Info list (server/basics.py `points_table`, `extra_points`, `body_group`): every point
//! of the chart in D-`division` with its nakshatra, pada, sign, navamsa, chara karaka and the box of "Select the bodies
//! to show" it answers to, then the outer grahas and the arudhas.

use serde_json::{json, Value};

use super::ctx::{self, Ctx, PLANETS, PLANET_ABBR};
use super::{body, Request};
use crate::coerce;
use crate::error::{Error, Result};
use crate::strength as SS;
use crate::vargas as V;

/// The order of the Body table (basics.py POINT_ORDER).
pub fn point_order() -> Vec<String> {
    let mut o: Vec<String> = ["Lagna"].iter().chain(PLANETS.iter()).map(|s| s.to_string()).collect();
    o.extend(
        ["Maandi", "Gulika", "Bhava Lagna", "Hora Lagna", "Ghati Lagna", "Vighati Lagna", "Varnada Lagna", "Sree Lagna", "Pranapada Lagna",
         "Indu Lagna", "Bhrigu Bindu", "Dhooma", "Vyatipata", "Parivesha", "Indra Chapa", "Upaketu", "Kaala", "Mrityu", "Artha Prahara",
         "Yama Ghantaka", "Prana Sphuta", "Deha Sphuta", "Mrityu Sphuta", "Sookshma TriSphuta", "Tithi Sphuta", "Yoga Sphuta (Sun-Moon)",
         "Rahu Tithi Sphuta", "Kshetra Sphuta", "Beeja Sphuta", "TriSphuta", "ChatusSphuta", "PanchaSphuta"]
            .iter()
            .map(|s| s.to_string()),
    );
    o.extend((2..13).map(|i| format!("V{i}")));
    o.extend(["Kunda", "Yoga Sphuta", "Avayoga Sphuta"].iter().map(|s| s.to_string()));
    o
}

/// Which box of "Select the bodies to show" a row answers to.
pub fn body_group(name: &str) -> &'static str {
    if PLANETS.contains(&name) || ["Lagna", "Prasna Lagna", "Muntha"].contains(&name) {
        return "planets";
    }
    if ["Uranus", "Neptune", "Pluto"].contains(&name) {
        return "outer";
    }
    let fixed = match name {
        "Bhava Lagna" | "Hora Lagna" | "Ghati Lagna" => Some("lagnas"),
        "Vighati Lagna" => Some("vighati"),
        "Varnada Lagna" => Some("varnada"),
        "Sree Lagna" => Some("sree"),
        "Pranapada Lagna" => Some("pranapada"),
        "Indu Lagna" => Some("indu"),
        "Bhrigu Bindu" => Some("bb"),
        "Maandi" => Some("mandi"),
        "Gulika" => Some("gulika"),
        "Kunda" => Some("kunda"),
        "Yoga Sphuta" | "Avayoga Sphuta" => Some("yoga"),
        "Yoga Sphuta (Sun-Moon)" => Some("sphutas"),
        "AL" => Some("al"),
        _ => None,
    };
    if let Some(g) = fixed {
        return g;
    }
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if name.starts_with('V') && digits(&name[1..]) {
        "varnadas"
    } else if ["Dhooma", "Vyatipata", "Parivesha", "Indra Chapa", "Upaketu", "Kaala", "Mrityu", "Artha Prahara", "Yama Ghantaka"].contains(&name) {
        "upagrahas"
    } else if (name.starts_with('A') || name.starts_with('U')) && (name == "UL" || digits(&name[1..])) {
        "bhava_arudhas"
    } else if name.starts_with("Arudha of") {
        "graha_arudhas"
    } else if name.starts_with("User:") {
        "user"
    } else {
        "sphutas"
    }
}

/// Uranus, Neptune or Pluto in `sign`: exalted where the settings put it, debilitated opposite, or in its own sign.
fn outer_dignity(name: &str, sign: i64, c: &Ctx) -> Value {
    let ex = c.s.int(&format!("{}_exalted", name.to_lowercase()));
    let own = c.s.int(&format!("{}_own", name.to_lowercase()));
    if sign == ex {
        json!("Exalted")
    } else if ex >= 0 && sign == (ex + 6).rem_euclid(12) {
        json!("Debilitated")
    } else if sign == own {
        json!("Own")
    } else {
        Value::Null
    }
}

/// The user's special point and graha special lagna, by their symbols (basics.py `user_points`; Settings > Special
/// points): a point at an offset from a graha, the start of a sign or the mid-point of two grahas, and a graha's
/// longitude at its last rise by the ecliptic moving some circles a day since (time_search).
pub fn user_points(c: &Ctx) -> Result<Vec<(String, f64)>> {
    use crate::search::{self as S, PointFrom};
    let s = &c.s;
    let mut out: Vec<(String, f64)> = Vec::new();
    let mut put = |k: String, x: f64| match out.iter_mut().find(|(n, _)| *n == k) {
        Some(e) => e.1 = x, // a dict's key set again keeps its place
        None => out.push((k, x)),
    };
    let nine = c.nine();
    if s.bool("special_point_on") {
        // the Python builds every kind's argument, the sahama's too (a day or night birth by day_lords)
        let is_day = crate::ephemeris::day_lords(&mut swisseph::lock(), &c.birth, &c.cfg, true, 0, 1)?["is_day"].as_bool().unwrap_or(true);
        let saham = *crate::sahams::saham_longitudes(&nine[..8], is_day).get(s.int("special_point_saham") as usize)
            .ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?;
        let (p1, p2) = (s.int("special_point_planet") as usize, s.int("special_point_planet2") as usize);
        let from = match s.str("special_point_kind") {
            "planet" => PointFrom::Planet(p1),
            "sign" => PointFrom::Sign(s.int("special_point_sign")),
            "midpoint" => PointFrom::Midpoint(p1, p2),
            _ => PointFrom::Saham(saham),
        };
        let x = S::special_point(&nine, s.float("special_point_offset"), 0.0, 0.0, s.bool("special_point_after"), from);
        put(s.str("special_point_symbol").to_string(), crate::py::rem(x, 360.0));
    }
    if s.bool("special_lagna_on") {
        let (planet, speed) = (s.int("special_lagna_planet"), s.int("special_lagna_speed"));
        let lon = S::special_lagna(&c.birth, planet as usize, speed as f64, s.bool("special_lagna_nodes_reverse"), s.int("sunrise_definition"), &c.cfg)?;
        put(format!("{}{}", PLANET_ABBR[(planet - 1) as usize], speed), lon);
    }
    Ok(out)
}

/// The outer grahas and the house and graha arudhas as the charts draw them (basics.py `extra_points`).
pub fn extra_points(c: &Ctx, d: i64) -> Result<Vec<(String, f64)>> {
    let mut out: Vec<(String, f64)> = c.outer.iter().map(|(n, x)| (n.to_string(), *x)).collect();
    let opt = c.varga_options();
    let nine = c.nine();
    let signs: Vec<i64> = nine.iter().map(|&x| V::varga_sign(x, d, &opt)).collect::<Result<_>>()?;
    let names = ["AL", "A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9", "A10", "A11", "UL"];
    for (n, g) in names.iter().zip(SS::bhava_arudhas(&signs, &nine, c.s.bool("arudha_exceptions_bhava"), c.s.bool("arudha_nodes"))) {
        out.push((n.to_string(), g as f64 * 30.0));
    }
    for p in 1..10 {
        out.push((format!("Arudha of {}", PLANETS[p - 1]), SS::graha_arudha(p, &signs, &nine, c.s.bool("arudha_exceptions_graha")) as f64 * 30.0));
    }
    Ok(out)
}

/// The Key Info list; in D-`d` the same bodies at their longitudes in that chart (basics.py `points_table`).
pub fn points_table(c: &Ctx, d: i64, users: &[(String, f64)], extras: &[(String, f64)]) -> Result<Vec<Value>> {
    let lons = c.points();
    let opt = c.varga_options();
    let corr = c.nakshatra_correction;
    let star = |x: f64| crate::py::rem(x + corr, 360.0);
    let mut nine = c.nine().to_vec();
    if d != 1 {
        // the chara karakas by the degrees the grahas have in this varga
        nine = nine.iter().map(|&x| V::varga_longitude(x, d, &opt)).collect::<Result<_>>()?;
    }
    let signs: Vec<i64> = nine.iter().map(|&x| crate::py::index(x, 30.0)).collect();
    let mut karaka_of: Vec<(String, String)> = Vec::new();
    for (slot, i) in crate::natal::KARAKA_SLOTS.iter().zip(crate::natal::chara_karaka_slots(&nine, &signs, c.s.int("chara_karakas"))) {
        if i == 0 {
            continue;
        }
        let name = PLANETS[i - 1];
        match karaka_of.iter_mut().find(|(n, _)| n == name) {
            Some(k) => k.1 = format!("{}/{}", k.1, slot), // a planet can hold two (PK merged with MK)
            None => karaka_of.push((name.to_string(), slot.to_string())),
        }
    }
    let nav_of = |lon: f64| V::varga_sign(lon, 9, &opt);
    let hora = c.ch.special.as_ref().map_or(0.0, |sp| sp.special_lagnas.iter().find(|x| x.0 == "Hora_Lagna").map_or(0.0, |x| x.1));
    let nav_lagna = nav_of(c.ch.lagna_lon)? as f64 * 30.0;
    let nav_hora = nav_of(hora)? as f64 * 30.0;
    let varnadas = crate::lagnas::varnada_lagnas(nav_lagna, nav_hora); // per-varga lagnas
    let mut rows: Vec<Value> = Vec::new();
    let row = |name: &str, lon: f64, nav: i64, retro: bool, karaka: Option<&str>, already_varga: bool| -> Result<Value> {
        let x = if d == 1 || already_varga { lon } else { V::varga_longitude(lon, d, &opt)? };
        Ok(json!({
            "name": name, "lon": x, "nakshatra": crate::data::string("nakshatra_abbr", (star(x) * 0.075) as usize),
            "pada": ((star(x) * 0.3) as i64).rem_euclid(4) + 1, "rasi": crate::py::index(x, 30.0),
            "navamsa": if d == 1 { nav } else { nav_of(x)? }, "retrograde": retro, "karaka": karaka, "group": body_group(name),
        }))
    };
    for name in point_order() {
        let lon = lons.iter().find(|(n, _)| *n == name).map_or(0.0, |x| x.1);
        let nav = if name == "Varnada Lagna" || (name.starts_with('V') && name[1..].chars().all(|ch| ch.is_ascii_digit())) {
            let house = if name == "Varnada Lagna" { 0 } else { name[1..].parse::<usize>().unwrap_or(1) - 1 };
            crate::py::index(varnadas[house], 30.0)
        } else {
            nav_of(lon)?
        };
        let karaka = karaka_of.iter().find(|(n, _)| *n == name).map(|(_, k)| k.as_str());
        rows.push(row(&name, lon, nav, c.retrograde(&name), karaka, false)?);
    }
    if let Some(a) = &c.adjusted {
        if let Some(pl) = a.prasna_lagna {
            rows.push(row("Prasna Lagna", pl, nav_of(pl)?, false, None, false)?);
        }
        if let Some(m) = a.muntha {
            // the last row of a Tajaka chart
            rows.push(row("Muntha", m, nav_of(m)?, false, None, false)?);
        }
    }
    for (name, lon) in users {
        rows.push(row(&format!("User: {name}"), *lon, nav_of(*lon)?, false, None, false)?);
    }
    for (name, lon) in extras {
        let outer = ["Uranus", "Neptune", "Pluto"].contains(&name.as_str());
        let mut r = row(name, *lon, nav_of(*lon)?, false, None, !outer)?;
        if outer {
            let sign = r["rasi"].as_i64().unwrap_or(0);
            r["dignity"] = outer_dignity(name, sign, c);
        }
        rows.push(r);
    }
    Ok(rows)
}

pub fn key_info(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let d = match b.get("division") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("division: one of the divisions".into()))?,
    };
    if let Some(n) = b.get("name") {
        coerce::string(n).ok_or_else(|| Error::Invalid("name: a string".into()))?;
    }
    let c = ctx::from_body(&b)?;
    let users = user_points(&c)?;
    let extras = extra_points(&c, d)?;
    Ok(json!(points_table(&c, d, &users, &extras)?))
}
