//! The Traditions tab (server/traditions.py; docs/SOURCES.md section 19): POST /api/traditions, one sub tab's
//! calculations for the chart. The techniques are the `traditions` crate's (XALEN Ephemeris), as the Python calls them;
//! the positions are the app's own, under the chosen ephemeris and the user's position settings.
//!
//! Western: tropical places, houses, aspects, patterns, dignities, lots, midpoints, declinations, antiscia, harmonics,
//! fixed stars, the Uranian points, Hellenistic time lords, secondary progressions, solar arc, and the solar and lunar
//! returns (by the app's own root finder). Chinese: BaZi, Zi Wei Dou Shu (on the lunar date, `chinese_calendar`), Flying
//! Stars, Ba Zhai, Qi Men Dun Jia. World: Korean Saju, Nine Star Ki, Mahabote, the Tibetan year, the Mayan and Aztec
//! calendars, the Egyptian decans, the Celtic tree, the Persian Jarbakhtar. Then I Ching, numerology and Lal Kitab.
//! The Python keeps an answer for its request (its "now" with it); the engine reckons from the clock each time.

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx};
use super::{body, found, Request};
use crate::chinese_calendar::lunar_date;
use crate::coerce;
use crate::ephemeris::{jd_to_calendar, julian_day_ut, lagna_at, planet_positions, Birth, Config};
use crate::error::{Error, Result};
use crate::py;
use crate::pydt;
use crate::search::{self as S, Mode};

const PARTS: [&str; 6] = ["western", "chinese", "world", "iching", "numerology", "lalkitab"];
const WESTERN: [&str; 10] = ["Sun", "Moon", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune", "Pluto"];
const YEAR: f64 = 365.2422;

/// A technique's ValueError: the form's to show (422).
fn tr<T>(r: traditions::R<T>) -> Result<T> {
    r.map_err(Error::Value)
}

fn parse(s: &str) -> Result<Value> {
    serde_json::from_str(s).map_err(|e| Error::Internal(e.to_string()))
}

fn text(v: &Value) -> Result<String> {
    serde_json::to_string(v).map_err(|e| Error::Internal(e.to_string()))
}

fn num(v: &Value) -> Result<f64> {
    v.as_f64().ok_or_else(|| Error::Internal(format!("TypeError: {v} isn't a number")))
}

/// An int passed where the techniques take a u32 or an i32: past it, PyO3's OverflowError (the form's, 422).
fn overflow(n: i64) -> Error {
    Error::Value(format!("number too {} to fit in target type", if n < 0 { "small" } else { "large" }))
}

fn unsigned(n: i64) -> Result<u32> {
    u32::try_from(n).map_err(|_| overflow(n))
}

fn signed(n: i64) -> Result<i32> {
    i32::try_from(n).map_err(|_| overflow(n))
}

/// The birth's local civil moment as a Julian day (the day pillar, the Mayan and Aztec days turn at local midnight).
fn local(b: &Birth) -> f64 {
    b.jd_ut() + b.tz_east_hours / 24.0
}

/// "YYYY-MM-DDTHH:MM" in the birth's zone.
fn date(jd_ut: f64, tz: f64) -> String {
    let (y, m, d, h) = jd_to_calendar(jd_ut + tz / 24.0, true);
    let hh = h.trunc();
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}", hh as i64, ((h - hh) * 60.0) as i64)
}

/// Now, as a Julian day (UT), to the second.
fn now_jd() -> Result<f64> {
    let n = pydt::now_utc()?;
    Ok(julian_day_ut(n.year as i32, n.month as i32, n.day as i32, n.hour as f64 + n.minute as f64 / 60.0 + n.second as f64 / 3600.0, true))
}

fn tropical(cfg: &Config) -> Config {
    Config { ayanamsa: "TROPICAL".into(), ayanamsa_offset_deg: 0.0, siddhanta: 0, ..cfg.clone() }
}

fn obliquity(jd_ut: f64) -> Result<f64> {
    let mut s = swisseph::lock();
    Ok(s.calc_ut(jd_ut, swisseph::ECL_NUT, swisseph::FLG_SWIEPH | swisseph::FLG_SPEED).map_err(|e| Error::Swe(e.0))?.0[0])
}

fn declination(lon: f64, lat: f64, eps: f64) -> f64 {
    let (l, b, e) = (lon.to_radians(), lat.to_radians(), eps.to_radians());
    (py::sin(b) * py::cos(e) + py::cos(b) * py::sin(e) * py::sin(l)).asin().to_degrees()
}

fn house_of(lon: f64, cusps: &[f64]) -> i64 {
    for i in 0..12 {
        let (a, b) = (cusps[i], cusps[(i + 1) % 12]);
        if py::rem(lon - a, 360.0) < py::rem(b - a, 360.0) {
            return i as i64 + 1;
        }
    }
    12
}

/// A body's tropical place: (name, lon, lat, speed).
type Place = (String, f64, f64, f64);

/// The tropical places of the ten planets, the node (North Node), Chiron and Lilith.
fn places(jd_ut: f64, cfg: &Config, b: &Birth) -> Result<Vec<Place>> {
    let pos = planet_positions(jd_ut, &tropical(cfg), Some(b), true)?;
    let get = |n: &str| pos.iter().find(|p| p.0 == n).map(|p| &p.1).ok_or_else(|| Error::Internal(format!("KeyError: {}", py::repr_str(n))));
    let mut out = Vec::new();
    for n in WESTERN {
        let p = get(n)?;
        out.push((n.to_string(), p.lon, p.lat, p.speed));
    }
    let rahu = get("Rahu")?;
    out.push(("North Node".into(), rahu.lon, 0.0, rahu.speed));
    let tt = {
        let mut s = swisseph::lock();
        jd_ut + s.deltat_ex(jd_ut, swisseph::ephe_flag(jd_ut)).map_err(|e| Error::Swe(e.0))?
    };
    let extra = parse(&tr(traditions::extra_bodies(tt))?)?;
    let later = parse(&tr(traditions::extra_bodies(tt + 1.0))?)?;
    for name in ["Chiron", "Lilith"] {
        let at = extra.get(name).ok_or_else(|| Error::Internal(format!("KeyError: '{name}'")))?;
        if !at.is_null() {
            let (a, b) = (num(at)?, num(&later[name])?);
            out.push((name.into(), a, 0.0, py::rem(b - a + 180.0, 360.0) - 180.0));
        }
    }
    Ok(out)
}

fn lon_of(places: &[Place], name: &str) -> Result<f64> {
    places.iter().find(|p| p.0 == name).map(|p| p.1).ok_or_else(|| Error::Internal(format!("KeyError: '{name}'")))
}

/// Rows with their start and end as dates in the birth's zone.
fn dated(rows: &Value, tz: f64) -> Result<Value> {
    let rows = rows.as_array().ok_or_else(|| Error::Internal("TypeError: not a list".into()))?;
    let mut out = Vec::new();
    for r in rows {
        let mut m = r.as_object().cloned().ok_or_else(|| Error::Internal("TypeError: not a dict".into()))?;
        m.insert("start".into(), json!(date(num(&r["start_jd"])?, tz)));
        m.insert("end".into(), json!(date(num(&r["end_jd"])?, tz)));
        out.push(Value::Object(m));
    }
    Ok(Value::Array(out))
}

fn western(c: &Ctx, system: &str) -> Result<Map<String, Value>> {
    let (b, cfg) = (&c.birth, &c.cfg);
    let (jd, now) = (b.jd_ut(), now_jd()?);
    let eps = obliquity(jd)?;
    let h = parse(&tr(traditions::houses(jd, b.latitude, b.longitude_east, eps, system))?)?;
    let natal = places(jd, cfg, b)?;
    let age = py::trunc(py::floordiv(now - jd, YEAR)).ok_or_else(|| Error::Internal("OverflowError".into()))?.max(0);
    let input = json!({
        "bodies": natal.iter().map(|p| json!({"name": p.0, "lon": p.1, "lat": p.2, "speed": p.3})).collect::<Vec<_>>(),
        "asc": h["ascendant"], "mc": h["mc"], "obliquity": eps, "birth_jd": jd, "now_jd": now, "age": age,
    });
    let mut w = parse(&tr(traditions::western(&text(&input)?))?)?;
    let cusps = h["cusps"].as_array().map(|a| a.iter().map(num).collect::<Result<Vec<f64>>>()).transpose()?.unwrap_or_default();
    if cusps.len() < 12 {
        return Err(Error::Internal("IndexError: list index out of range".into()));
    }
    let bodies: Vec<Value> = natal
        .iter()
        .map(|p| json!({"name": p.0, "lon": p.1, "speed": p.3, "retrograde": p.3 < 0.0, "house": house_of(p.1, &cusps), "declination": declination(p.1, p.2, eps)}))
        .collect();
    // secondary progressions to now, and the solar arc they give
    let pjd = traditions::progressed_jd(jd, now);
    let prog = places(pjd, cfg, b)?;
    let pairs: Vec<Value> = natal.iter().map(|p| json!([p.0, p.1])).chain([json!(["Asc", h["ascendant"]]), json!(["MC", h["mc"]])]).collect();
    let arc = parse(&tr(traditions::solar_arc(lon_of(&natal, "Sun")?, lon_of(&prog, "Sun")?, &text(&Value::Array(pairs))?))?)?;
    // this year's solar return and the next lunar return, by the app's own root finder (tropical)
    let trop = tropical(cfg);
    let y = jd_to_calendar(now, true).0;
    let start = julian_day_ut(y, b.month, b.day.clamp(1, 28), 0.0, true) - 5.0;
    let solar = S::longitude_event(start, 1, lon_of(&natal, "Sun")?, None, Mode::Diff, false, &trop, None, None)?;
    let lunar = S::longitude_event(now, 2, lon_of(&natal, "Moon")?, None, Mode::Diff, false, &trop, None, None)?;
    let tz = b.tz_east_hours;
    let hel = w.get_mut("hellenistic").and_then(Value::as_object_mut).ok_or_else(|| Error::Internal("KeyError: 'hellenistic'".into()))?;
    for k in ["zr_spirit", "zr_fortune"] {
        // the major periods, and the sub periods of the one running now
        let rows = hel.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        let level1 = |p: &Value| p["level"].as_f64() == Some(1.0);
        let now_l1 = rows.iter().find(|p| level1(p) && p["start_jd"].as_f64().is_some_and(|s| s <= now) && p["end_jd"].as_f64().is_some_and(|e| now < e)).cloned();
        let kept: Vec<Value> = rows
            .into_iter()
            .filter(|p| {
                level1(p)
                    || now_l1.as_ref().is_some_and(|l| {
                        let s = p["start_jd"].as_f64().unwrap_or(f64::NAN);
                        l["start_jd"].as_f64().is_some_and(|a| a <= s) && l["end_jd"].as_f64().is_some_and(|e| s < e)
                    })
            })
            .collect();
        hel.insert(k.into(), dated(&Value::Array(kept), tz)?);
    }
    let firdaria = dated(&hel["firdaria"], tz)?;
    hel.insert("firdaria".into(), firdaria);
    let mut decennials = Vec::new();
    for d in hel.get("decennials").and_then(Value::as_array).into_iter().flatten() {
        let mut m = d.as_object().cloned().unwrap_or_default();
        m.insert("start".into(), json!(date(num(&d["start_jd"])?, tz)));
        m.insert("end".into(), json!(date(num(&d["end_jd"])?, tz)));
        m.insert("sub_periods".into(), dated(&d["sub_periods"], tz)?);
        decennials.push(Value::Object(m));
    }
    hel.insert("decennials".into(), Value::Array(decennials));
    let w = w.as_object_mut().ok_or_else(|| Error::Internal("not a dict".into()))?;
    // XALEN ships the Sabian symbols' degrees without their text; the pictures are what the page shows of cosmobiology
    w.shift_remove("sabian");
    if let Some(cb) = w.get_mut("cosmobiology").and_then(Value::as_object_mut) {
        cb.shift_remove("midpoints");
    }
    let mut out = Map::new();
    out.insert("system".into(), json!(system));
    out.insert("systems".into(), json!(traditions::house_systems()));
    out.insert("houses".into(), h);
    out.insert("bodies".into(), Value::Array(bodies));
    out.insert("age".into(), json!(age));
    out.insert("obliquity".into(), json!(eps));
    for (k, v) in std::mem::take(w) {
        out.insert(k, v);
    }
    out.insert("progressed".into(), json!({"moment": date(pjd, tz),
        "bodies": prog.iter().map(|p| json!({"name": p.0, "lon": p.1, "retrograde": p.3 < 0.0})).collect::<Vec<_>>()}));
    out.insert("solar_arc".into(), arc);
    out.insert("returns".into(), json!({"solar": date(solar, tz), "lunar": date(lunar, tz)}));
    Ok(out)
}

fn chinese(c: &Ctx, male: bool) -> Result<Value> {
    let (b, cfg) = (&c.birth, &c.cfg);
    // the BaZi solar year and month (1 = the Yin month from Li Chun, the apparent Sun at 315 degrees)
    let apparent = Config { true_positions: false, no_nutation: false, topocentric: false, ..tropical(cfg) };
    let pos = planet_positions(b.jd_ut(), &apparent, Some(b), false)?;
    let sun = pos.iter().find(|p| p.0 == "Sun").map(|p| p.1.lon).ok_or_else(|| Error::Internal("KeyError: 'Sun'".into()))?;
    let month = py::floordiv(py::rem(sun - 315.0, 360.0), 30.0) as i64 + 1;
    let year = i64::from(b.year) - i64::from(b.month <= 2 && month >= 11);
    let jd_local = local(b);
    let ld = lunar_date((jd_local + 0.5).floor() as i64, cfg)?;
    let hour = py::rem(b.hour_local, 24.0);
    let mut out = parse(&tr(traditions::chinese(signed(year)?, month as usize, jd_local, hour, signed(ld.year)?, unsigned(ld.month)?, unsigned(ld.day)?,
                                                male, b.year, unsigned(i64::from(b.month))?, unsigned(i64::from(b.day))?))?)?;
    let o = out.as_object_mut().ok_or_else(|| Error::Internal("not a dict".into()))?;
    o.insert("lunar_date".into(), json!({"year": ld.year, "month": ld.month, "leap": ld.leap, "day": ld.day}));
    o.insert("solar_month".into(), json!(month));
    Ok(out)
}

/// The hour of the local day, as `int(hour_local % 24)`.
fn hour_of(b: &Birth) -> Result<u32> {
    unsigned(py::rem(b.hour_local, 24.0) as i64)
}

fn world(c: &Ctx, male: bool) -> Result<Value> {
    let b = &c.birth;
    let w = western(c, "placidus")?;
    let bodies = w["bodies"].as_array().cloned().unwrap_or_default();
    let sun = num(&bodies.iter().find(|x| x["name"] == "Sun").ok_or_else(|| Error::Internal("StopIteration".into()))?["lon"])?;
    // the first of the highest scores, as max() keeps it
    let mut almuten: Option<&Value> = None;
    for d in w["dignities"].as_array().into_iter().flatten() {
        if almuten.is_none_or(|a| num(&d["score"]).unwrap_or(f64::NAN) > num(&a["score"]).unwrap_or(f64::NAN)) {
            almuten = Some(d);
        }
    }
    let almuten = almuten.ok_or_else(|| Error::Value("max() arg is an empty sequence".into()))?["body"].as_str().unwrap_or("").to_string();
    let birth_year = f64::from(b.year) + (b.jd_ut() - julian_day_ut(b.year, 1, 1, 0.0, true)) / YEAR;
    let asc = num(&w["houses"]["ascendant"])?;
    let mut out = parse(&tr(traditions::world(b.year, unsigned(i64::from(b.month))?, unsigned(i64::from(b.day))?, hour_of(b)?, local(b), male, sun, asc,
                                              birth_year, &almuten))?)?;
    let o = out.as_object_mut().ok_or_else(|| Error::Internal("not a dict".into()))?;
    o.insert("sun".into(), json!(sun));
    o.insert("asc".into(), json!(asc));
    Ok(out)
}

fn iching(b: &Birth) -> Result<Value> {
    parse(&tr(traditions::iching(b.year, unsigned(i64::from(b.month))?, unsigned(i64::from(b.day))?, hour_of(b)?))?)
}

fn numerology(b: &Birth, name: &str, chaldean: bool) -> Result<Value> {
    let year = jd_to_calendar(now_jd()?, true).0;
    let mut out = parse(&tr(traditions::numerology(name, unsigned(i64::from(b.year))?, unsigned(i64::from(b.month))?, unsigned(i64::from(b.day))?,
                                                   chaldean, unsigned(i64::from(year))?))?)?;
    let o = out.as_object_mut().ok_or_else(|| Error::Internal("not a dict".into()))?;
    o.insert("name".into(), json!(name));
    o.insert("system".into(), json!(if chaldean { "chaldean" } else { "pythagorean" }));
    o.insert("year".into(), json!(year));
    Ok(out)
}

fn lalkitab(c: &Ctx) -> Result<Value> {
    let (b, cfg) = (&c.birth, &c.cfg);
    let jd = b.jd_ut();
    let age = py::trunc(py::floordiv(now_jd()? - jd, YEAR)).ok_or_else(|| Error::Internal("OverflowError".into()))?.max(0);
    // each graha's house counted from the lagna's sign (Lal Kitab's chart, the lagna always the first house)
    let pos = planet_positions(jd, cfg, Some(b), false)?;
    let lagna = py::floordiv(lagna_at(&mut swisseph::lock(), jd, b, cfg)?, 30.0) as i64;
    let mut houses = Map::new();
    for n in ctx::PLANETS {
        let lon = pos.iter().find(|p| p.0 == n).map(|p| p.1.lon).ok_or_else(|| Error::Internal(format!("KeyError: '{n}'")))?;
        houses.insert(n.into(), json!((py::floordiv(lon, 30.0) as i64 - lagna).rem_euclid(12) + 1));
    }
    let mut out = parse(&tr(traditions::lalkitab(&text(&Value::Object(houses))?, unsigned(age + 1)?))?)?;
    out.as_object_mut().ok_or_else(|| Error::Internal("not a dict".into()))?.insert("age".into(), json!(age));
    Ok(out)
}

/// A string field of the request (pydantic's str with a max_length), or its default.
fn field<'a>(b: &'a Value, key: &str, default: &'a str, max: usize) -> Result<&'a str> {
    match b.get(key) {
        None => Ok(default),
        Some(v) => coerce::string(v).filter(|s| s.chars().count() <= max).ok_or_else(|| Error::Invalid(format!("{key}: a string of at most {max} characters"))),
    }
}

fn flag(b: &Value, key: &str, default: bool) -> Result<bool> {
    b.get(key).map_or(Ok(default), |v| coerce::boolean(v).ok_or_else(|| Error::Invalid(format!("{key}: a boolean"))))
}

/// POST /api/traditions: Traditions > one sub tab's calculations for the chart (`part`).
pub fn traditions(req: &Request) -> Result<Value> {
    let b = body(req)?;
    if !b.is_object() {
        return Err(Error::Invalid("the body: an object".into()));
    }
    let part = b.get("part").and_then(Value::as_str).filter(|p| PARTS.contains(p)).ok_or_else(|| Error::Invalid(format!("part: one of {PARTS:?}")))?;
    let system = field(&b, "house_system", "placidus", 20)?;
    let male = flag(&b, "male", true)?;
    let person = field(&b, "person", "", 120)?;
    let chaldean = flag(&b, "chaldean", false)?;
    let c = super::found(ctx::from_body(&b))?;
    found(match part {
        "western" if !traditions::house_systems().contains(&system) => Err(Error::Value(format!("unknown house system {}", py::repr_str(system)))),
        "western" => western(&c, system).map(Value::Object),
        "chinese" => chinese(&c, male),
        "world" => world(&c, male),
        "iching" => iching(&c.birth),
        "numerology" => numerology(&c.birth, person, chaldean),
        _ => lalkitab(&c),
    })
}
