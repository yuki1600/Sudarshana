//! Dasa-Transit Correlation (core_logic/workflows.py `dasa_transit_correlation`; the dasa popup, a convention, no
//! verse): for a chosen period, the spans of Jupiter, Saturn, Rahu and Ketu in each house from the sign its lord
//! occupies, clipped to the period.

use crate::ephemeris::{planet_positions_with, Birth, Config};
use crate::error::Result;
use crate::py;

pub const BODIES: [&str; 4] = ["Jupiter", "Saturn", "Rahu", "Ketu"];

fn sign(body: &str, jd: f64, cfg: &Config, birth: &Birth) -> Result<i64> {
    let mut sw = swisseph::lock();
    let pos = planet_positions_with(&mut sw, jd, cfg, Some(birth), false)?;
    let lon = pos.iter().find(|(n, _)| *n == body).map_or(0.0, |(_, p)| p.lon);
    Ok(py::floordiv(lon, 30.0) as i64)
}

/// (sign, start JD, end JD) of a slow body's stays in signs between two moments, retrograde re-entries included: steps
/// of 3 days, each change of sign bisected to a thousandth of a day.
fn sign_spans(body: &str, jd0: f64, jd1: f64, cfg: &Config, birth: &Birth) -> Result<Vec<(i64, f64, f64)>> {
    let mut spans = Vec::new();
    let (mut t, mut s, mut start) = (jd0, sign(body, jd0, cfg, birth)?, jd0);
    while t < jd1 {
        let t2 = (t + 3.0).min(jd1);
        let s2 = sign(body, t2, cfg, birth)?;
        if s2 != s {
            let (mut a, mut b) = (t, t2);
            while b - a > 1e-3 {
                let m = (a + b) / 2.0;
                if sign(body, m, cfg, birth)? == s {
                    a = m;
                } else {
                    b = m;
                }
            }
            spans.push((s, start, b));
            s = s2;
            start = b;
        }
        t = t2;
    }
    spans.push((s, start, jd1));
    Ok(spans)
}

/// `out[house - 1][body]`: the (start JD, end JD) spans of each of [`BODIES`] in each house (1 .. 12) from `ref_sign`.
pub fn dasa_transit_correlation(birth: &Birth, jd0: f64, jd1: f64, ref_sign: i64, cfg: &Config) -> Result<Vec<[Vec<(f64, f64)>; 4]>> {
    let mut out: Vec<[Vec<(f64, f64)>; 4]> = (0..12).map(|_| Default::default()).collect();
    for (k, body) in BODIES.iter().enumerate() {
        for (sg, a, b) in sign_spans(body, jd0, jd1, cfg, birth)? {
            out[(sg - ref_sign).rem_euclid(12) as usize][k].push((a, b));
        }
    }
    Ok(out)
}
