//! POST /api/ashtakavarga: the Ashtakavarga view of a division (server/strengths.py `ashtakavarga_view`): BAV and SAV,
//! the reduced rows, the prastara of each row, the pindas and the signs and stars they give ("by multiplying the sodhya
//! pinda of a planet and the score in its ashtakavarga in a rasi, we get a number; dividing it by 27 and 12 gives a
//! nakshatra or rasi").

use serde_json::{json, Value};

use super::ctx::{self, Ctx, PLANETS, SIGNS};
use super::{body, Request};
use crate::ashtakavarga as A;
use crate::coerce;
use crate::error::{Error, Result};
use crate::settings::Settings;
use crate::vargas as V;

/// The settings' ashtakavarga options (server/settings.py `ashtakavarga_kw`): the six Parasara cells, the definition and
/// the bhava-driven SAV.
pub fn options(s: &Settings) -> ([bool; 6], i64, bool) {
    (std::array::from_fn(|k| s.bool(&format!("av_parasara_{k}"))), s.int("av_definition"), s.bool("av_bhava_driven_sav"))
}

pub fn view(c: &Ctx, d: i64, lagna: Option<i64>) -> Result<Value> {
    let opt = c.varga_options();
    let mut signs = vec![V::varga_sign(c.ch.lagna_lon, d, &opt)?];
    for p in &PLANETS[..7] {
        signs.push(V::varga_sign(c.lon(p), d, &opt)?);
    }
    if let Some(l) = lagna {
        signs[0] = l;
    }
    let (parasara, definition, bhava_driven) = options(&c.s);
    let r = A::ashtakavarga_tables(&signs, &parasara, definition, bhava_driven, false);
    let points: Vec<Vec<Value>> = r.pindas.iter().enumerate().map(|(i, p)| {
        r.bav[i].iter().map(|&n| {
            let x = p.0 * n - 1;
            json!({"rasi": SIGNS[x.rem_euclid(12) as usize], "nakshatra": crate::data::string("nakshatras", x.rem_euclid(27) as usize),
                   "star": x.rem_euclid(27), "sign": x.rem_euclid(12)})
        }).collect()
    }).collect();
    Ok(json!({"signs": signs, "bav": r.bav, "reduced": r.reduced, "pindas": r.pindas, "sav": r.sav,
              "pav": A::prastara_tables(&signs, &parasara, definition), "pinda_points": points}))
}

pub fn ashtakavarga(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let d = match b.get("division") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("division: one of the divisions".into()))?,
    };
    let lagna = match b.get("lagna") {
        None | Some(Value::Null) => None,
        Some(v) => Some(coerce::int(v).filter(|l| (0..12).contains(l)).ok_or_else(|| Error::Invalid("lagna: 0 to 11".into()))?),
    };
    let c = ctx::from_body(&b)?;
    view(&c, d, lagna)
}
