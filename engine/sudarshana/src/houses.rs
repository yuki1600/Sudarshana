//! The bhavas of Settings > Bhavas: start, middle and end of each, and the bhava a point is in (core_logic/house_systems.py
//! `bhava_spans`, `arc_contains`, `house_of`; docs/SOURCES.md section 1.4).

use crate::py::{floordiv, rem};

pub type Span = (f64, f64, f64);

/// (start, middle, end) of the 12 bhavas. `house_type` 0: rasi houses (BPHS 11.2); 2: equal houses from the middle of the
/// reference's nakshatra pada; otherwise from `cusps` (a cusp the middle with `cusp_in_middle`, as Sripati's sandhis are,
/// else the start).
pub fn bhava_spans(ref_lon: f64, house_type: i64, cusps: &[f64], cusp_in_middle: bool) -> Vec<Span> {
    if house_type == 0 {
        let s = floordiv(ref_lon, 30.0) as i64;
        return (0..12)
            .map(|i| {
                (rem(((s + i) as f64) * 30.0, 360.0), rem(ref_lon + 30.0 * i as f64, 360.0), rem(((s + i + 1) as f64) * 30.0, 360.0))
            })
            .collect();
    }
    if house_type == 2 {
        let base = ((ref_lon * 0.3) as i64) as f64 * 3.3333333333333335 + 1.6666666666666667;
        return (0..12)
            .map(|i| {
                let x = rem(base + 30.0 * i as f64, 360.0);
                if cusp_in_middle {
                    (rem(x - 15.0, 360.0), x, rem(x + 15.0, 360.0))
                } else {
                    (x, rem(x + 15.0, 360.0), rem(x + 30.0, 360.0))
                }
            })
            .collect();
    }
    (0..12)
        .map(|i| {
            let (c, nxt, prv) = (cusps[i], cusps[(i + 1) % 12], cusps[(i + 11) % 12]);
            if cusp_in_middle {
                (rem(rem(c - prv, 360.0) * 0.5 + prv, 360.0), c, rem(rem(nxt - c, 360.0) * 0.5 + c, 360.0))
            } else {
                (c, rem(rem(nxt - c, 360.0) * 0.5 + c, 360.0), nxt)
            }
        })
        .collect()
}

/// `lon` on the arc from `start` to `end` (zodiacal order).
pub fn arc_contains(start: f64, end: f64, lon: f64) -> bool {
    rem(lon - start, 360.0) <= rem(end - start, 360.0)
}

/// The first bhava (0 = 1st) whose arc holds `lon`; houses counted backward (from Rahu or Ketu) run from start down to end.
pub fn house_of(lon: f64, bhavas: &[Span]) -> usize {
    let back = crate::py::sum(bhavas.iter().map(|(s, _, e)| rem(e - s, 360.0))) > 361.0;
    bhavas
        .iter()
        .position(|&(s, _, e)| if back { arc_contains(e, s, lon) } else { arc_contains(s, e, lon) })
        .unwrap_or(0)
}
