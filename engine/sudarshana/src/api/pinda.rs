//! POST /api/pinda-transits (server/strengths.py `pinda_transits`, server/service.py): Jupiter's and Saturn's last visits,
//! since birth, to the nakshatra and the rasi the sodhya pindas give ("transit of Jupiter/Saturn in it is good/bad"):
//! each visit's span and the Vimsottari MD-ADs it fell in, then every entry and exit in it (retrograde ones marked) with
//! the MD-AD-PD then.

use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::{json, Value};

use super::{body, ctx, found, Request};
use crate::coerce;
use crate::dasa::{sub_periods, Clock, Period};
use crate::ephemeris::{jd_to_calendar, julian_day_ut, Birth};
use crate::error::{Error, Result};
use crate::py;
use crate::pydt::{self, DateTime};
use crate::search::{self as S, Lon};

const TWO: [&str; 10] = ["", "Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];

/// Degrees moved from longitude a to b, the short way round (negative: retrograde).
fn motion(a: f64, b: f64) -> f64 {
    py::rem(b - a + 180.0, 360.0) - 180.0
}

/// Times and longitudes every `step` days, and every half day across each station (where the motion turns), so that a
/// retrograde dip out of a sign or star and back in near a station is not stepped over.
fn samples(lon: &Lon, jd0: f64, jd1: f64, step: f64) -> Result<(Vec<f64>, Vec<f64>)> {
    let n = py::floordiv(jd1 - jd0, step) as i64;
    let mut ts: Vec<f64> = (0..(n + 1).max(0)).map(|i| jd0 + i as f64 * step).collect();
    ts.push(jd1);
    let xs: Vec<f64> = ts.iter().map(|&t| lon.at(t)).collect::<Result<_>>()?;
    let turn = |k: usize| k >= 1 && k + 1 < ts.len() && motion(xs[k - 1], xs[k]) * motion(xs[k], xs[k + 1]) <= 0.0;
    let (mut out_t, mut out_x) = (vec![ts[0]], vec![xs[0]]);
    for k in 1..ts.len() {
        if turn(k) || turn(k - 1) {
            let mut t = ts[k - 1] + 0.5;
            while t < ts[k] {
                out_t.push(t);
                out_x.push(lon.at(t)?);
                t += 0.5;
            }
        }
        out_t.push(ts[k]);
        out_x.push(xs[k]);
    }
    Ok((out_t, out_x))
}

/// A pass: entry and exit (None: still there at the end).
type Pass = (f64, Option<f64>);

/// The stays of a body in a part of the zodiac (`inside(longitude)`) over the samples: each visit a list of its passes,
/// every edge bisected to the hour; passes less than `gap` days apart are one visit. An entry at ts[0] means it was
/// already there.
fn visits(lon: &Lon, inside: &dyn Fn(f64) -> bool, ts: &[f64], xs: &[f64]) -> Result<Vec<Vec<Pass>>> {
    let edge = |mut a: f64, mut b: f64, ia: bool| -> Result<f64> {
        while b - a > 1.0 / 24.0 {
            let m = (a + b) / 2.0;
            if inside(lon.at(m)?) == ia {
                a = m;
            } else {
                b = m;
            }
        }
        Ok(b)
    };
    let mut passes: Vec<Pass> = Vec::new();
    let mut was = inside(xs[0]);
    let mut start = if was { Some(ts[0]) } else { None };
    for k in 1..ts.len() {
        let now = inside(xs[k]);
        if now != was {
            let e = edge(ts[k - 1], ts[k], was)?;
            if now {
                start = Some(e);
            } else {
                passes.push((start.ok_or_else(|| Error::Internal("TypeError: no entry".into()))?, Some(e)));
            }
            was = now;
        }
    }
    if was {
        passes.push((start.ok_or_else(|| Error::Internal("TypeError: no entry".into()))?, None));
    }
    let mut out: Vec<Vec<Pass>> = Vec::new();
    for p in passes {
        let close = out.last().and_then(|v| v.last()).and_then(|q| q.1).is_some_and(|prev| p.0 - prev < 730.0);
        if close {
            out.last_mut().expect("a visit").push(p);
        } else {
            out.push(vec![p]);
        }
    }
    Ok(out)
}

struct Dasas<'a> {
    birth: &'a Birth,
    mds: &'a [Period],
    clock: &'a Clock,
    pds: RefCell<HashMap<(usize, usize), Vec<Period>>>,
}

impl Dasas<'_> {
    /// The dasas' dates are local clock times.
    fn local(&self, jd: f64) -> Result<DateTime> {
        let (y, m, d, h) = jd_to_calendar(jd + self.birth.tz_east_hours / 24.0, self.birth.gregorian);
        pydt::when(i64::from(y), i64::from(m), i64::from(d), h)
    }

    fn text(&self, jd: Option<f64>) -> Result<Value> {
        Ok(match jd {
            None => Value::Null,
            Some(j) => {
                let t = self.local(j)?;
                json!(format!("{:04}-{:02}-{:02}", t.year, t.month, t.day))
            }
        })
    }

    /// The pratyantardasas of antardasa k of mahadasa i.
    fn pds(&self, i: usize, k: usize) -> Result<Vec<Period>> {
        if let Some(v) = self.pds.borrow().get(&(i, k)) {
            return Ok(v.clone());
        }
        let v = sub_periods(self.mds, self.clock, &[i as i64, k as i64], None)?.map_err(|e| Error::Internal(format!("IndexError: {e}")))?;
        self.pds.borrow_mut().insert((i, k), v.clone());
        Ok(v)
    }

    /// "MD-AD-PD" at a moment, or None.
    fn dasa_at(&self, jd: f64) -> Result<Value> {
        let t = self.local(jd)?;
        for (i, m) in self.mds.iter().enumerate() {
            if m.start <= t && t < m.end {
                for (k, ad) in m.antardasas.iter().flatten().enumerate() {
                    if ad.start <= t && t < ad.end {
                        let pds = self.pds(i, k)?;
                        let pd = pds.iter().find(|p| p.start <= t && t < p.end);
                        let mut parts = vec![TWO[m.lord as usize], TWO[ad.lord as usize]];
                        if let Some(p) = pd {
                            parts.push(TWO[p.lord as usize]);
                        }
                        return Ok(json!(parts.join("-")));
                    }
                }
            }
        }
        Ok(Value::Null)
    }
}

fn visit(d: &Dasas, lon: &Lon, v: &[Pass], now_jd: f64) -> Result<Value> {
    let (a, b) = (v[0].0, v[v.len() - 1].1);
    let (ta, tb) = (d.local(a)?, d.local(b.unwrap_or(now_jd))?);
    let mut running = Vec::new();
    for m in d.mds {
        for ad in m.antardasas.iter().flatten() {
            if ad.start <= tb && ad.end >= ta {
                running.push(format!("{}-{}", TWO[m.lord as usize], TWO[ad.lord as usize]));
            }
        }
    }
    let retro = |jd: Option<f64>| -> Result<bool> {
        Ok(match jd {
            None => false,
            Some(j) => motion(lon.at(j - 0.5)?, lon.at(j + 0.5)?) < 0.0,
        })
    };
    let born_in = a <= d.birth.jd_ut();
    let mut passes = Vec::new();
    for (n, &(i, o)) in v.iter().enumerate() {
        let in_r = !(born_in && n == 0) && retro(Some(i))?;
        passes.push(json!({"in": d.text(Some(i))?, "in_r": in_r, "in_dasa": d.dasa_at(i)?, "out": d.text(o)?, "out_r": retro(o)?,
                           "out_dasa": match o { None => Value::Null, Some(x) => d.dasa_at(x)? }}));
    }
    Ok(json!({"start": d.text(Some(a))?, "end": d.text(b)?, "dasas": running, "born_in": born_in, "passes": passes}))
}

/// POST /api/pinda-transits (PindaTransitsReq: a chart, a nakshatra 0..26 and a sign 0..11).
pub fn pinda_transits(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let star = b.get("star").and_then(coerce::int).filter(|s| (0..=26).contains(s)).ok_or_else(|| Error::Invalid("star: 0 to 26".into()))?;
    let sign = b.get("sign").and_then(coerce::int).filter(|s| (0..=11).contains(s)).ok_or_else(|| Error::Invalid("sign: 0 to 11".into()))?;
    let c = super::found(ctx::from_body(&b))?;
    found((|| {
        let (_, mds) = super::dasa::natal_dasa(&c, "vimsottari_dasa")?;
        let clock = Clock::of(&c.birth, &c.cfg, c.s.int("year_definition"), c.s.float("year_length"))?;
        // the dasas run ~120 years: past them there is no MD-AD to name
        let (y, m, d, h, mi, _) = crate::time::utc_now();
        let last = mds.last().ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?.end;
        let now = julian_day_ut(y, m, d, h as f64 + mi as f64 / 60.0, true);
        let lend = julian_day_ut(last.year as i32, last.month as i32, last.day as i32,
                                 last.hour as f64 + last.minute as f64 / 60.0 - c.birth.tz_east_hours, c.birth.gregorian);
        let end = if lend < now { lend } else { now };
        let dz = Dasas { birth: &c.birth, mds: &mds, clock: &clock, pds: RefCell::new(HashMap::new()) };
        let part = 360.0 / 27.0;
        let mut out = serde_json::Map::new();
        for (name, p, step) in [("jupiter", 5usize, 5.0), ("saturn", 7, 10.0)] {
            let lon = S::body_longitude(p, &c.cfg, Some(&c.birth))?;
            let (ts, xs) = samples(&lon, c.birth.jd_ut(), end, step)?;
            let mut m = serde_json::Map::new();
            let tests: [(&str, Box<dyn Fn(f64) -> bool>); 2] = [("star", Box::new(move |x| py::floordiv(x, part) as i64 == star)),
                                                                 ("sign", Box::new(move |x| py::floordiv(x, 30.0) as i64 == sign))];
            for (k, f) in tests.iter() {
                let vs = visits(&lon, f.as_ref(), &ts, &xs)?;
                let from = vs.len().saturating_sub(3);
                let mut list = Vec::new();
                for v in vs[from..].iter().rev() {
                    list.push(visit(&dz, &lon, v, end)?);
                }
                m.insert(k.to_string(), Value::Array(list));
            }
            out.insert(name.into(), Value::Object(m));
        }
        Ok(Value::Object(out))
    })())
}
