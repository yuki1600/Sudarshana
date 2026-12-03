//! The modes' forms (server/app/mode_routes.py, server/modes.py): a moment typed into a form, and the Progressions
//! form (POST /api/modes/progression).

use serde_json::{json, Map, Value};

use super::{body, ctx, Request};
use crate::coerce;
use crate::dasa::{self, catalogue, Clock, DasaChart};
use crate::ephemeris::{build_chart, Birth};
use crate::error::{Error, Result};
use crate::jchart::JChart;
use crate::pydt::{self, DateTime};
use crate::progression as P;
use crate::vargas::varga_longitude;

/// chart_routes._found: a ValueError or OverflowError (a search or a date out of range) is a 422 the form shows.
pub(crate) fn found_or_overflow<T>(r: Result<T>) -> Result<T> {
    r.map_err(|e| match e {
        Error::Value(m) => Error::Invalid(m),
        Error::Internal(m) if m.starts_with("OverflowError: ") => Error::Invalid(m["OverflowError: ".len()..].to_string()),
        e => e,
    })
}

/// MomentIn.on: the birth at the moment typed into a form's `when` (the same place), rejecting a date the calendar
/// doesn't have.
pub(crate) fn moment_on(b: &Value, birth: &Birth) -> Result<Birth> {
    let w = b.get("when").and_then(Value::as_object).ok_or_else(|| Error::Invalid("when: a moment".into()))?;
    let num = |k: &str, int: bool| -> Result<f64> {
        let v = w.get(k).ok_or_else(|| Error::Invalid(format!("when.{k}: required")))?;
        if int { coerce::int(v).map(|x| x as f64) } else { coerce::float(v) }.ok_or_else(|| Error::Invalid(format!("when.{k}: a number")))
    };
    let (year, month, day) = (num("year", true)?, num("month", true)?, num("day", true)?);
    let (hour, tz) = (num("hour_local", false)?, num("tz_east_hours", false)?);
    if !(1.0..=12.0).contains(&month) || !(1.0..=31.0).contains(&day) || !(0.0..24.0).contains(&hour) || !(-14.0..=14.0).contains(&tz) {
        return Err(Error::Invalid("when: out of range".into()));
    }
    if year.abs() > i32::MAX as f64 {
        return Err(Error::NotPorted("a year past 32 bits"));
    }
    if birth.gregorian {
        if !(1.0..=9999.0).contains(&year) {
            return Err(Error::Http(422, format!("not a date: year {year} is out of range")));
        }
        if day as i64 > pydt::days_in_month(year as i64, month as i64) {
            return Err(Error::Http(422, "not a date: day is out of range for month".into()));
        }
    }
    Ok(Birth { year: year as i32, month: month as i32, day: day as i32, hour_local: hour, tz_east_hours: tz, ..birth.clone() })
}

/// modes._when: the moment a chart's form shows.
pub(crate) fn when(b: &Birth) -> Result<DateTime> {
    pydt::when(i64::from(b.year), i64::from(b.month), i64::from(b.day), b.hour_local)
}

/// modes._at: the birth at a local moment, the same place and zone.
pub(crate) fn at(birth: &Birth, t: &DateTime) -> Birth {
    Birth { year: t.year as i32, month: t.month as i32, day: t.day as i32,
            hour_local: t.hour as f64 + t.minute as f64 / 60.0 + (t.second as f64 + t.microsecond as f64 / 1e6) / 3600.0, ..birth.clone() }
}

/// modes.SEED_OF_POINT: the nakshatra dasas' seed of each point the form offers, Lagna .. Ketu.
const SEED_OF_POINT: [i64; 10] = [4, 8, 0, 9, 10, 11, 12, 13, 14, 15];
const KINDS: [&str; 4] = ["solar", "nakshatra", "sudarsana", "bhrigu"];
const DIVISIONS: [i64; 21] = [1, 9, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 108];
const NAK_FAMILY: [&str; 11] = ["vimsottari_dasa", "ashtottari_dasa", "yogini_dasa", "dwi_saptati_sama_dasa", "shat_trimsa_sama_dasa",
                                "dwadasottari_dasa", "chaturaseeti_sama_dasa", "sataabdika_dasa", "shodasottari_dasa", "panchottari_dasa",
                                "shashti_hayani_dasa"];

/// "Progressed (n deg)", or "(n-mm deg)" when a varga's year is not whole degrees (Python's round: a half to even).
fn solar_title(division: i64) -> String {
    let deg = 30.0 / division as f64;
    if deg == deg.trunc() {
        format!("Progressed ({} deg)", deg as i64)
    } else {
        format!("Progressed ({}-{:02} deg)", deg as i64, (crate::py::rem(deg, 1.0) * 60.0).round_ties_even() as i64)
    }
}

/// POST /api/modes/progression: a button of the Progressions form to the moment `when` (in the chart's zone), in
/// D-`division` and, for the nakshatra progression, dasa `dasa` from point `seed`. The dasas stay the natal ones.
pub fn progression(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let kind = b.get("kind").and_then(coerce::string).filter(|k| KINDS.contains(k)).ok_or_else(|| Error::Invalid("kind: solar, nakshatra, sudarsana or bhrigu".into()))?;
    let division = match b.get("division") {
        None => 1,
        Some(Value::Number(n)) if n.is_i64() => n.as_i64().filter(|d| DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("division: one of the divisions".into()))?,
        Some(_) => return Err(Error::NotPorted("a division that isn't a whole number")),
    };
    let dasa_key = match b.get("dasa") {
        None => "vimsottari_dasa",
        Some(v) => coerce::string(v).filter(|k| NAK_FAMILY.contains(k)).ok_or_else(|| Error::Invalid("dasa: a nakshatra dasa".into()))?,
    };
    let seed = match b.get("seed") {
        None => 2,
        Some(v) => coerce::int(v).filter(|s| (0..=9).contains(s)).ok_or_else(|| Error::Invalid("seed: 0 to 9".into()))?,
    };
    if b.get("name").is_some_and(|n| !n.is_string()) {
        return Err(Error::Invalid("name: a string".into()));
    }
    let birth = crate::birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?.birth;
    crate::settings::Settings::from_request(b.get("settings"))?;
    // the form has no zone: its zone is the chart's
    let at_ = Birth { tz_east_hours: birth.tz_east_hours, ..moment_on(&b, &birth)? };
    found_or_overflow((|| -> Result<Value> {
        let c = ctx::from_body(&b)?;
        let pc = {
            let mut sw = swisseph::lock();
            build_chart(&mut sw, &at_, &c.cfg, "PORPHYRY", true)?
        };
        let (natal_sun, now) = (c.ch.lon("Sun"), pc.lon("Sun"));
        let (years, days) = (i64::from(at_.year) - i64::from(c.birth.year), at_.jd_ut() - c.birth.jd_ut());
        let opt = c.varga_options();
        let mut out = Map::new();
        out.insert("natal_dasas".into(), json!(true));
        out.insert("start".into(), json!(when(&at_)?.isoformat()));
        let with_adjust = |adjust: Value| {
            let mut v = crate::birth::to_json(&at_);
            v.as_object_mut().expect("a birth is an object").insert("adjust".into(), adjust);
            v
        };
        match kind {
            "solar" => {
                let y = P::solar_progression_years(natal_sun, now, years, days, division)?;
                let moved = at(&c.birth, &Clock::of(&c.birth, &c.cfg, 3, 0.0)?.date(y)?);
                out.insert("title".into(), json!(solar_title(division)));
                out.insert("birth".into(), crate::birth::to_json(&moved));
                out.insert("start".into(), json!(when(&moved)?.isoformat()));
            }
            "bhrigu" => {
                let seven: [f64; 7] = {
                    let mut s = [0.0; 7];
                    for (i, p) in ctx::PLANETS[..7].iter().enumerate() {
                        s[i] = varga_longitude(c.lon(p), division, &opt)?;
                    }
                    s
                };
                let lons = P::bhrigu(&seven, natal_sun, now, years, days)?;
                let lons: Map<String, Value> = ctx::PLANETS[..7].iter().zip(lons).map(|(p, x)| (p.to_string(), json!(x))).collect();
                out.insert("title".into(), json!("Progressed (Bhrigu)"));
                out.insert("birth".into(), with_adjust(json!({"lons": lons})));
            }
            _ => {
                let (arc, title) = if kind == "sudarsana" {
                    (P::sudarsana_arc(natal_sun, now, years, days)?, "Progressed (SCD)")
                } else {
                    // the natal chart's own schemes and no nakshatra correction (dasa_systems.JChart)
                    let mut jc = JChart::new(&c.ch);
                    let point: Vec<f64> = jc.lons.iter().map(|&x| varga_longitude(x, division, &opt)).collect::<Result<_>>()?;
                    if division != 1 {
                        // the seed's longitude in the chosen varga
                        jc.lons = std::array::from_fn(|i| point[i]);
                    }
                    let dc = DasaChart::new(jc, &c.ch, Value::Null, 0.0);
                    let clock = Clock::of(&c.birth, &c.cfg, 3, 0.0)?;
                    let kw: Map<String, Value> = [("seed".to_string(), json!(SEED_OF_POINT[seed as usize]))].into_iter().collect();
                    let mds = catalogue::build(dasa_key, &dc, &clock, &kw)?;
                    (dasa::nakshatra_progression_arc(&mds, &clock, when(&at_)?, point[seed as usize])?, "Prog (NaksDasa)")
                };
                out.insert("title".into(), json!(title));
                out.insert("birth".into(), with_adjust(json!({"base": crate::birth::to_json(&c.birth), "arc": arc})));
            }
        }
        Ok(Value::Object(out))
    })())
}
