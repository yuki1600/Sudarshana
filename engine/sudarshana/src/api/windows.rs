//! The windows off the main tree (server/windows.py) that the engine answers: POST /api/seeds, the Vimsottari seed
//! comparison (core_logic/dashas.py `compare_vimshottari_seeds`): the grahas in the quadrants from each candidate star.

use serde_json::{json, Value};

use super::ctx::{self, PLANETS};
use super::{body, Request};
use crate::coerce;
use crate::error::{Error, Result};
use crate::py;

const NAK: f64 = 360.0 / 27.0;
/// The seed, and its NakshatraDasaStartPoint
const SEED_ROWS: [(&str, usize); 9] = [("Janma nakshatra (Moonstar)", 0), ("Lagna nakshatra", 4), ("Sun's nakshatra", 8),
                                       ("Utpanna nakshatra (5th from Moonstar)", 1), ("Kshema nakshatra (4th from Moonstar)", 2),
                                       ("Aadhaana nakshatra (8th from Moonstar)", 3), ("Trisphuta (sookshma) nakshatra", 7), ("Mandi nakshatra", 5),
                                       ("Gulika nakshatra", 6)];

/// dashas.compare_vimshottari_seeds: the grahas in houses 1, 4, 7 and 10 from a seed; houses are signs, or with
/// `pada_houses` blocks of nine padas from the seed's pada.
fn quadrant_grahas(seed: f64, lons: &[(&'static str, f64)], pada_houses: bool) -> Vec<&'static str> {
    let pada = 360.0 / 108.0;
    lons.iter().filter(|(_, lon)| {
        let house = if pada_houses {
            py::floordiv(py::rem(lon - (py::norm360(seed) / pada).floor() * pada, 360.0), 30.0) as i64 + 1
        } else {
            (py::floordiv(py::norm360(*lon), 30.0) as i64 - py::floordiv(py::norm360(seed), 30.0) as i64).rem_euclid(12) + 1
        };
        [1, 4, 7, 10].contains(&house)
    }).map(|(p, _)| *p).collect()
}

/// POST /api/seeds: windows.seeds.
pub fn seeds(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let pada_houses = match b.get("pada_houses") {
        None => false,
        Some(v) => coerce::boolean(v).ok_or_else(|| Error::Invalid("pada_houses: true or false".into()))?,
    };
    let c = ctx::from_body(&b)?;
    let sp = c.ch.special.as_ref().ok_or_else(|| Error::Internal("a chart without its special points".into()))?;
    let up = |k: &str| sp.upagrahas.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
    let moon = c.lon("Moon");
    let of = |k: usize| match k {
        0 => moon,
        4 => c.ch.lagna_lon,
        8 => c.lon("Sun"),
        1 => moon + 4.0 * NAK,
        2 => moon + 3.0 * NAK,
        3 => moon + 7.0 * NAK,
        7 => sp.sphutas.iter().find(|x| x.0 == "sookshma_trisphuta").map_or(0.0, |x| x.1),
        5 => up("Mandi"),
        _ => up("Gulika"),
    };
    let lons: Vec<(&'static str, f64)> = PLANETS.iter().map(|p| (*p, c.lon(p))).collect();
    let rows = SEED_ROWS.iter().map(|&(n, k)| {
        let hits = quadrant_grahas(of(k), &lons, pada_houses);
        let star = crate::data::string_tables()["nakshatras"].get((py::rem(of(k), 360.0) / NAK) as usize).and_then(Value::as_str)
            .ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?;
        Ok(json!({"seed": n, "index": k, "star": star, "planets": hits, "count": hits.len()}))
    }).collect::<Result<Vec<_>>>()?;
    Ok(Value::Array(rows))
}

/// POST /api/matching: View > Horoscope Matching Score, the native's Moon against a partner's nakshatra and pada, and the
/// score against every pada beside it (windows.matching; the table's row is the bride's part).
pub fn matching(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let bride = match b.get("bride") {
        None => true,
        Some(v) => coerce::boolean(v).ok_or_else(|| Error::Invalid("bride: true or false".into()))?,
    };
    let int = |k: &str, hi: i64| -> Result<usize> {
        match b.get(k) {
            None => Ok(0),
            Some(v) => coerce::int(v).filter(|x| (0..=hi).contains(x)).map(|x| x as usize).ok_or_else(|| Error::Invalid(format!("{k}: 0 to {hi}"))),
        }
    };
    let (nak, pada) = (int("nakshatra", 26)?, int("pada", 3)?);
    let c = ctx::from_body(&b)?;
    let moon = c.lon("Moon");
    let me = ((moon / NAK) as usize, ((moon / (10.0 / 3.0)) as i64).rem_euclid(4) as usize);
    let score = |n: usize, p: usize| {
        if bride { crate::compat::pada_match_points(me.0, me.1, n, p, true) } else { crate::compat::pada_match_points(n, p, me.0, me.1, true) }
    };
    let star = |n: usize| crate::data::string("nakshatras", n);
    let rows: Vec<Value> = (0..27).flat_map(|n| (0..4).map(move |p| (n, p))).map(|(n, p)| {
        let s = score(n, p);
        json!({"nakshatra": star(n), "pada": p + 1, "score": s, "level": crate::compat::pada_match_level(s)})
    }).collect();
    let pick = &rows[nak * 4 + pada];
    Ok(json!({"native": format!("{}, pada {}", star(me.0), me.1 + 1), "partner": if bride { "Bride" } else { "Bridegroom" }, "score": pick["score"],
              "level": pick["level"], "rows": rows, "native_nak": me.0, "native_pada": me.1}))
}

/// GET /api/matching/matrix: every bride x groom part of the pada matching table.
pub fn matching_matrix(_req: &Request) -> Result<Value> {
    Ok(crate::compat::match_matrix())
}

/// POST /api/matching/detail: the Ashta Kuta for a bride's and groom's Moon padas (no charts).
pub fn matching_detail(req: &Request) -> Result<Value> {
    let b = body(req)?;
    if !b.is_object() {
        return Err(Error::Invalid("the body: an object".into()));
    }
    let int = |k: &str, hi: i64| -> Result<usize> {
        match b.get(k) {
            None => Ok(0),
            Some(v) => coerce::int(v).filter(|x| (0..=hi).contains(x)).map(|x| x as usize).ok_or_else(|| Error::Invalid(format!("{k}: 0 to {hi}"))),
        }
    };
    let (bn, bp, gn, gp) = (int("bride_nakshatra", 26)?, int("bride_pada", 3)?, int("groom_nakshatra", 26)?, int("groom_pada", 3)?);
    Ok(crate::compat::match_from_padas(bn, bp, gn, gp))
}
