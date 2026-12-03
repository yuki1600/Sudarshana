//! The Astrocartography tab (server/astrocarto.py, core_logic/astrocartography.py; the app's own view): POST
//! /api/astrocartography, the sign and bhava bands and the grahas' lines of a moment over the world map. Zodiacal: a
//! point's ecliptic latitude is ignored, as the charts ignore it, so on a Lagna curve the relocated chart's Lagna is
//! exactly that longitude.

use std::f64::consts::PI;

use serde_json::{json, Value};

use super::ctx::{self, Ctx, PLANETS};
use super::panel::{bhavas_in, SYSTEMS};
use super::{body, found, Request};
use crate::coerce;
use crate::ephemeris::{ayanamsa_value, house_cusps, sun::HOUSE_SYSTEMS};
use crate::error::{Error, Result};
use crate::houses::{bhava_spans, house_of, Span};
use crate::py;

const ABBR: [&str; 9] = ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
const REFS: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];

type Curve = Vec<[f64; 2]>;

fn radians(x: f64) -> f64 {
    x * (PI / 180.0)
}

fn degrees(x: f64) -> f64 {
    x * (180.0 / PI)
}

/// astrocartography.Frame: the moment's ayanamsa, true obliquity and Greenwich ARMC.
struct Frame {
    ayanamsa: f64,
    obliquity: f64,
    greenwich_armc: f64,
}

fn frame(c: &Ctx) -> Result<Frame> {
    let jd = c.birth.jd_ut();
    let mut sw = swisseph::lock();
    let obliquity = sw.calc_ut(jd, swisseph::ECL_NUT, swisseph::FLG_SWIEPH | swisseph::FLG_SPEED).map_err(|e| Error::Swe(e.0))?.0[0];
    let ayanamsa = ayanamsa_value(&mut sw, jd, &c.cfg, None)?;
    let armc = house_cusps(&mut sw, jd, 0.0, 0.0, "RASI", &c.cfg)?.armc;
    Ok(Frame { ayanamsa, obliquity, greenwich_armc: armc })
}

/// Right ascension in degrees, declination in radians.
fn equatorial(sid_lon: f64, f: &Frame) -> (f64, f64) {
    let (lon, eps) = (radians(sid_lon + f.ayanamsa), radians(f.obliquity));
    (degrees((py::sin(lon) * py::cos(eps)).atan2(py::cos(lon))), (py::sin(eps) * py::sin(lon)).asin())
}

fn wrap(lon: f64) -> f64 {
    py::rem(lon + 180.0, 360.0) - 180.0
}

/// The longitude where `sid_lon` is on the MC; the IC is the same at `sid_lon + 180`.
fn meridian_lon(sid_lon: f64, f: &Frame) -> f64 {
    wrap(equatorial(sid_lon, f).0 - f.greenwich_armc)
}

/// The places with the ecliptic poles overhead, where every Lagna curve's circle passes.
fn ecliptic_poles(f: &Frame) -> Value {
    json!([[wrap(270.0 - f.greenwich_armc), 90.0 - f.obliquity], [wrap(90.0 - f.greenwich_armc), f.obliquity - 90.0]])
}

/// Where the Lagna is `sid_lon`: the rising half of its horizon circle, a row every `step` degrees along it.
fn lagna_curve(sid_lon: f64, f: &Frame, step: usize) -> Curve {
    let (ra, dec) = equatorial(sid_lon, f);
    let equator = wrap(ra - f.greenwich_armc - 90.0); // that row stays inside the map
    (-90i64..=90).step_by(step).map(|t| {
        let a = radians(t as f64);
        // -180 to 0: east of the meridian, so rising
        let hour_angle = degrees((-py::cos(a)).atan2(-py::sin(a) * py::sin(dec)));
        [equator + 90.0 + hour_angle, degrees((py::sin(a) * py::cos(dec)).asin())]
    }).collect()
}

/// The curves each moved by whole turns to lie east of the one before at the middle row.
fn shift_after(prev: &Curve, c: Curve) -> Curve {
    let mid = c.len() / 2;
    let shift = prev[mid][0] + py::rem(c[mid][0] - prev[mid][0], 360.0) - c[mid][0];
    c.into_iter().map(|[lon, lat]| [lon + shift, lat]).collect()
}

/// The Lagna curves of ascending longitudes, each east of the one before at the equator, closed by the first again.
fn bands(sid_lons: &[f64], f: &Frame, step: usize) -> Vec<Curve> {
    let mut out: Vec<Curve> = Vec::new();
    for &x in sid_lons.iter().chain(std::iter::once(&sid_lons[0])) {
        let c = lagna_curve(x, f, step);
        let c = match out.last() {
            Some(prev) => shift_after(prev, c),
            None => c,
        };
        out.push(c);
    }
    out
}

/// Each band's outline: its two curves joined along the ends of the curves between them.
fn band_areas(sid_lons: &[f64], f: &Frame, curves: &[Curve]) -> Vec<Curve> {
    let n_lons = sid_lons.len();
    (0..n_lons).map(|i| {
        let x = sid_lons[i];
        let span = py::rem(sid_lons[(i + 1) % n_lons] - x, 360.0);
        let n = (span / 3.0).ceil() as usize;
        let pts: Vec<f64> = (0..=n).map(|k| x + span * k as f64 / n as f64).collect();
        let mut rows = bands(&pts, f, 90);
        rows.pop(); // south end, equator, north end
        let shift = curves[i][0][0] - rows[0][0][0];
        let inner = &rows[1..rows.len() - 1];
        let south: Curve = inner.iter().map(|r| [r[0][0] + shift, r[0][1]]).collect();
        let north: Curve = inner.iter().map(|r| [r[2][0] + shift, r[2][1]]).collect();
        let mut area = curves[i].clone();
        area.extend(north);
        area.extend(curves[i + 1].iter().rev().cloned());
        area.extend(south.into_iter().rev());
        area
    }).collect()
}

/// astro._zones: each band between two curves, its area, and with `cusps` the Lagna curve of each cusp.
fn zones(key: &str, ids: &[i64], lons: &[f64], f: &Frame, cusps: &[f64]) -> Vec<Value> {
    let curves = bands(lons, f, 2);
    let areas = band_areas(lons, f, &curves);
    ids.iter().zip(&curves).enumerate().map(|(i, (id, c))| {
        let mut z = json!({key: id, "curve": c, "area": areas.get(i)});
        if let Some(&cusp) = cusps.get(i) {
            z["cusp"] = json!(lagna_curve(cusp, f, 2));
        }
        z
    }).collect()
}

/// astrocartography.crossings: as x goes once round from 0, where `lon` enters another bhava (x, that bhava from 1), and
/// where it is on a bhava's middle (x, that bhava). `bhavas_at(x)` gives the 12.
#[allow(clippy::type_complexity)]
fn crossings(bhavas_at: &mut dyn FnMut(f64) -> Result<Vec<Span>>, lon: f64) -> Result<(Vec<(f64, i64)>, Vec<(f64, i64)>)> {
    let (step, iters) = (2.0, 30);
    let mut at = |x: f64| -> Result<(usize, bool)> {
        let bh = bhavas_at(py::rem(x, 360.0))?;
        let h = house_of(lon, &bh);
        Ok((h, wrap(lon - bh[h].1) >= 0.0))
    };
    let (mut borders, mut middles) = (Vec::new(), Vec::new());
    let (mut x, mut s) = (0.0, at(0.0)?);
    while x < 360.0 {
        let y = x + step;
        let t = at(y)?;
        // bisected from the low end: the first x that is like `hi`
        let edge = |at: &mut dyn FnMut(f64) -> Result<(usize, bool)>, same: &dyn Fn((usize, bool)) -> bool| -> Result<f64> {
            let (mut lo, mut hi) = (x, y);
            for _ in 0..iters {
                let mid = lo + (hi - lo) * 0.5;
                if same(at(mid)?) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            Ok(py::rem(hi, 360.0))
        };
        if t.0 != s.0 {
            borders.push((edge(&mut at, &|u| u.0 == t.0)?, t.0 as i64 + 1));
        } else if t.1 != s.1 {
            middles.push((edge(&mut at, &|u| u.1 == t.1)?, t.0 as i64 + 1));
        }
        (x, s) = (y, t);
    }
    Ok((borders, middles))
}

/// astrocartography.armc_curves: where `lon` enters each bhava, and where it is on each bhava's middle, when the houses
/// depend on the latitude: {bhava: curve}, a row every 2 degrees of latitude from -64 to 64.
#[allow(clippy::type_complexity)]
fn armc_curves(bhavas_at: &mut dyn FnMut(f64, f64) -> Result<Vec<Span>>, lon: f64, f: &Frame) -> Result<(Vec<(i64, Curve)>, Vec<(i64, Curve)>)> {
    let (mut borders, mut middles): (Vec<(i64, Curve)>, Vec<(i64, Curve)>) = (Vec::new(), Vec::new());
    for lat in (-64i64..=64).step_by(2) {
        let (b, m) = crossings(&mut |a| bhavas_at(a, lat as f64), lon)?;
        for (found, out) in [(b, &mut borders), (m, &mut middles)] {
            for (armc, h) in found {
                let x = armc - f.greenwich_armc;
                let row = match out.iter_mut().position(|(k, _)| *k == h) {
                    Some(i) => &mut out[i].1,
                    None => {
                        out.push((h, Vec::new()));
                        &mut out.last_mut().expect("just pushed").1
                    }
                };
                let v = match row.last() {
                    Some(last) => last[0] + wrap(x - last[0]),
                    None => wrap(x),
                };
                row.push([v, lat as f64]);
            }
        }
    }
    Ok((borders, middles))
}

/// astrocartography.ordered: each curve moved by whole turns to lie east of the one before, closed by the first a turn on.
fn ordered(curves: Vec<Curve>) -> Vec<Curve> {
    let mut out: Vec<Curve> = Vec::new();
    for c in curves {
        let c = match out.last() {
            Some(prev) => shift_after(prev, c),
            None => c,
        };
        out.push(c);
    }
    let first: Curve = out[0].iter().map(|[x, lat]| [x + 360.0, *lat]).collect();
    out.push(first);
    out
}

fn system_letter(t: i64) -> Result<u8> {
    let name = SYSTEMS.get((t - 3) as usize).filter(|_| t >= 3).ok_or_else(|| Error::Internal(format!("KeyError: {t}")))?;
    Ok(HOUSE_SYSTEMS.iter().find(|(k, _)| k == name).and_then(|(_, l)| *l).unwrap_or(b'E'))
}

/// astro._bhavas: which bhava lies east of each curve, in system `t`: the Lagna's, the natal bhava the relocated Lagna
/// falls in; a graha's, its bhava in the relocated chart. With the cusp in the middle each bhava's cusp has its own curve.
fn bhava_zones(c: &Ctx, of: &str, t: i64, f: &Frame) -> Result<Vec<Value>> {
    let cim = c.s.bool("house_cusp_in_middle");
    if of == "Lagna" {
        let bh = bhavas_in(c, 0, t)?;
        let mut ids: Vec<i64> = (1..13).collect();
        ids.push(1);
        let mids: Vec<f64> = if cim { bh.iter().map(|b| b.1).collect() } else { Vec::new() };
        return Ok(zones("house", &ids, &bh.iter().map(|b| b.0).collect::<Vec<_>>(), f, &mids));
    }
    let x = c.lon(of);
    if t < 3 {
        // the houses go with the relocated Lagna alone, so each border is a Lagna curve
        let (borders, middles) = crossings(&mut |lagna: f64| -> Result<Vec<Span>> {
            Ok(bhava_spans(lagna, t, &(0..12).map(|i| lagna + 30.0 * i as f64).collect::<Vec<_>>(), cim))
        }, x)?;
        let first = borders.iter().position(|(_, h)| *h == 12).ok_or_else(|| Error::Internal("StopIteration".into()))?;
        let borders: Vec<(f64, i64)> = borders[first..].iter().chain(&borders[..first]).copied().collect();
        let mut ids: Vec<i64> = borders.iter().map(|b| b.1).collect();
        ids.push(12);
        // dict((h, lagna) for lagna, h in middles): the last of a bhava's
        let cusp_of = |h: i64| middles.iter().rev().find(|(_, k)| *k == h).map(|x| x.0);
        let cusps: Vec<f64> = if cim {
            borders.iter().map(|(_, h)| cusp_of(*h).ok_or_else(|| Error::Internal(format!("KeyError: {h}")))).collect::<Result<_>>()?
        } else {
            Vec::new()
        };
        return Ok(zones("house", &ids, &borders.iter().map(|b| b.0).collect::<Vec<_>>(), f, &cusps));
    }
    let letter = system_letter(t)?;
    let (ay, eps) = (f.ayanamsa, f.obliquity);
    let mut sw = swisseph::lock();
    let mut bhavas_at = |armc: f64, lat: f64| -> Result<Vec<Span>> {
        let (cusps, ascmc) = sw.houses_armc(armc, lat, eps, letter).map_err(|e| Error::Swe(e.0))?;
        Ok(bhava_spans(py::rem(ascmc[0] - ay, 360.0), t, &cusps.iter().map(|y| py::rem(y - ay, 360.0)).collect::<Vec<_>>(), cim))
    };
    let (mut borders, middles) = armc_curves(&mut bhavas_at, x, f)?;
    drop(sw);
    borders.sort_by_key(|(h, _)| *h);
    let keys: Vec<i64> = borders.iter().map(|(h, _)| *h).collect();
    let lens: std::collections::BTreeSet<usize> = borders.iter().map(|(_, c)| c.len()).collect();
    if keys != (1..13).collect::<Vec<_>>() || lens.len() != 1 {
        return Err(Error::Value("These bhavas could not be traced for this graha. Choose another system.".into()));
    }
    // east, the sky turns west: a graha goes back a house at a time
    let houses: Vec<i64> = (1..13).rev().collect();
    let curves = ordered(houses.iter().map(|h| borders.iter().find(|(k, _)| k == h).expect("each bhava").1.clone()).collect());
    let mut ids = houses.clone();
    ids.push(12);
    let mut out = Vec::new();
    for (i, (h, cv)) in ids.iter().zip(&curves).enumerate() {
        let area: Value = match curves.get(i + 1) {
            Some(n) => json!(cv.iter().cloned().chain(n.iter().rev().cloned()).collect::<Vec<_>>()),
            None => Value::Null,
        };
        let mut z = json!({"house": h, "curve": cv, "area": area});
        if cim && i < 12 {
            let m = &middles.iter().find(|(k, _)| k == h).ok_or_else(|| Error::Internal(format!("KeyError: {h}")))?.1;
            let mid = m.len() / 2;
            let cm = cv.get(mid).ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?;
            let shift = cm[0] + py::rem(m[mid][0] - cm[0], 360.0) - m[mid][0];
            z["cusp"] = json!(m.iter().map(|[lon, lat]| [lon + shift, *lat]).collect::<Vec<_>>());
        }
        out.push(z);
    }
    Ok(out)
}

fn astrocartography_of(c: &Ctx, bhava_of: Option<&str>, bhava_system: Option<i64>) -> Result<Value> {
    let f = frame(c)?;
    let mut lines = Vec::new();
    for (name, ab) in PLANETS.iter().zip(ABBR) {
        let x = c.lon(name);
        let (mc, ic) = (meridian_lon(x, &f), meridian_lon(x + 180.0, &f));
        lines.push(json!({"body": ab, "angle": "ASC", "curve": lagna_curve(x, &f, 2)}));
        lines.push(json!({"body": ab, "angle": "DSC", "curve": lagna_curve(x + 180.0, &f, 2)}));
        lines.push(json!({"body": ab, "angle": "MC", "curve": [[mc, -90], [mc, 90]]}));
        lines.push(json!({"body": ab, "angle": "IC", "curve": [[ic, -90], [ic, 90]]}));
    }
    let sign_ids: Vec<i64> = (0..13).map(|i| i % 12).collect();
    let sign_lons: Vec<f64> = (0..12).map(|i| 30.0 * i as f64).collect();
    let bhavas = match bhava_of {
        None => Value::Null,
        Some(of) => {
            let t = bhava_system.unwrap_or(if of == "Lagna" { 3 } else { 1 });
            json!(bhava_zones(c, of, t, &f)?)
        }
    };
    Ok(json!({"poles": ecliptic_poles(&f), "lines": lines, "signs": zones("sign", &sign_ids, &sign_lons, &f, &[]), "bhavas": bhavas}))
}

/// POST /api/astrocartography: `bhava_of` the Lagna or a graha whose bhava bands to draw, `bhava_system` a Houses tab
/// system (none: Sripati for the Lagna, equal for a graha).
pub fn astrocartography(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let bhava_of = match b.get("bhava_of") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().filter(|r| REFS.contains(r)).ok_or_else(|| Error::Invalid("bhava_of: the Lagna or a graha".into()))?.to_string()),
    };
    let bhava_system = match b.get("bhava_system") {
        None | Some(Value::Null) => None,
        Some(v) => Some(coerce::int(v).filter(|x| (0..=10).contains(x)).ok_or_else(|| Error::Invalid("bhava_system: 0 to 10".into()))?),
    };
    found((|| {
        let c = ctx::from_body(&b)?;
        // a chart whose bodies are moved by rule has no map (a Tajaka chart's Muntha moves nothing)
        let adjust = b["birth"].get("adjust").and_then(Value::as_object);
        let moved = adjust.is_some_and(|a| a.iter().any(|(k, v)| match k.as_str() {
            "base" | "lagna" | "prasna_lagna" => !v.is_null(),
            "arc" => coerce::float(v).is_some_and(|x| x != 0.0),
            "lons" => v.as_object().is_some_and(|m| !m.is_empty()),
            _ => false,
        }));
        if moved {
            return Err(Error::Value("This chart's bodies are moved by rule, so it has no map. Go back to the natal chart.".into()));
        }
        if c.s.int("siddhanta") != 0 || c.s.bool("topocentric") || c.s.bool("apparent_refraction") {
            return Err(Error::Value("The map needs Drik Siddhanta, geocentric, unrefracted positions, because the others change with the place.".into()));
        }
        astrocartography_of(&c, bhava_of.as_deref(), bhava_system)
    })())
}
