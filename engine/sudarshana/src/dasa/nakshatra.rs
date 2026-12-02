//! The nakshatra dasas (core_logic/dasa_systems/nakshatra.py): Vimsottari (BPHS 46.12-16), the conditional ones
//! (BPHS 46.23-43, 46.195-199), Ashtottari and Shashtihayani by groups of the 28 nakshatras (BPHS 46.17-22, 46.40-41),
//! Saptarshi, and the tithi, yoga and karana dasas.

use super::{by_lord, cycle, periods, Clock, DasaChart, Period, NAK};
use crate::error::{Error, Result};
use crate::py;

/// (lords, years, nakshatra -> start index, mahadasas) of the simple conditional dasas.
pub fn table(name: &str) -> Option<(&'static [i64], &'static [f64], fn(i64) -> i64, usize)> {
    Some(match name {
        "yogini" => (&[3, 4, 7, 6, 8, 2, 1, 5], &[4.0, 5.0, 6.0, 7.0, 8.0, 1.0, 2.0, 3.0], |k| k, 24),
        "dwisaptati" => (&[1, 2, 3, 4, 5, 6, 7, 8], &[9.0; 8], |k| (k + 9).rem_euclid(27), 8),
        "shattrimsa" => (&[2, 1, 5, 3, 4, 7, 6, 8], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0], |k| (k + 6).rem_euclid(27), 24),
        "dwadasottari" => (&[1, 5, 9, 4, 8, 3, 7, 2], &[7.0, 9.0, 11.0, 13.0, 15.0, 17.0, 19.0, 21.0], |k| (53 - k).rem_euclid(27), 8),
        "chaturaseeti" => (&[1, 2, 3, 4, 5, 6, 7], &[12.0; 7], |k| (k + 13).rem_euclid(27), 7),
        "sataabdika" => (&[1, 2, 6, 4, 5, 3, 7], &[5.0, 5.0, 10.0, 10.0, 20.0, 20.0, 30.0], |k| (k + 1).rem_euclid(27), 7),
        "shodasottari" => (&[1, 3, 5, 7, 9, 2, 4, 6], &[11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0], |k| (k + 20).rem_euclid(27), 8),
        "panchottari" => (&[1, 4, 7, 3, 6, 2, 5], &[12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0], |k| (k + 11).rem_euclid(27), 7),
        _ => return None,
    })
}

/// (lords, nakshatras per group, years, the first group's first nakshatra) of Ashtottari and Shashtihayani.
fn group_table(name: &str) -> (&'static [i64], &'static [i64], &'static [f64], i64) {
    match name {
        "ashtottari" => (&[1, 2, 3, 4, 7, 5, 8, 6], &[4, 3, 4, 3, 4, 3, 4, 3], &[6.0, 15.0, 8.0, 17.0, 10.0, 19.0, 12.0, 21.0], 5),
        _ => (&[5, 1, 3, 2, 4, 6, 7, 8], &[3, 4, 3, 4, 3, 4, 3, 4], &[10.0, 10.0, 10.0, 6.0, 6.0, 6.0, 6.0, 6.0], 0),
    }
}

/// Ketu .. Mercury (BPHS 46.12-16)
pub const VIMSOTTARI_LORDS: [i64; 9] = [9, 6, 1, 2, 3, 8, 5, 7, 4];
pub const VIMSOTTARI_YEARS: [f64; 9] = [7.0, 20.0, 6.0, 10.0, 7.0, 18.0, 16.0, 19.0, 17.0];

/// The 28-nakshatra scheme with Abhijit for the group dasas (starts; docs/SOURCES.md section 2).
pub const NAK28_START: [f64; 28] = [
    0.0, 13.333333, 26.666667, 40.0, 53.333333, 66.666667, 80.0, 93.333333, 106.666667, 120.0, 133.333333, 146.666667, 160.0,
    173.333333, 186.666667, 200.0, 213.333333, 226.666667, 240.0, 253.333333, 266.666667, 276.666667, 280.894444, 293.333333,
    306.666667, 320.0, 333.333333, 346.666667,
];
/// The values past the 28 starts when a group's index runs off their end (the 28 spans, then the Pushkara degrees).
const PAST_TABLE_STARTS: [f64; 52] = [
    40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0,
    40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0,
    10.0, 4.227777777777778, 12.43888888888889, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0, 40.0 / 3.0,
    21.0, 14.0, 18.0, 8.0, 19.0, 9.0, 24.0, 11.0, 23.0, 14.0, 19.0, 9.0, 21.0, 14.0, 24.0, 7.0, 21.0, 14.0, 24.0, 7.0,
    21.0, 14.0, 24.0, 7.0,
];

/// Nakshatra dasa seeds (Settings > Nakshatra dasas > Seed): point indices.
pub const DASA_SEEDS: [usize; 21] = [2, 2, 2, 2, 0, 31, 32, 36, 1, 3, 4, 5, 6, 7, 8, 9, 20, 19, 17, 103, 104];

/// tithi -> lord: Sun .. Rahu from each paksha's start, Saturn on the 15th and Rahu on the 30th
const TITHI_LORD: [i64; 30] = [1, 2, 3, 4, 5, 6, 7, 8, 1, 2, 3, 4, 5, 6, 7, 1, 2, 3, 4, 5, 6, 7, 8, 1, 2, 3, 4, 5, 6, 8];
const YOGA_LORD: [i64; 9] = [7, 4, 9, 6, 1, 2, 3, 8, 5];

/// nak_ad_position: the position of the j-th antardasa lord of a mahadasa at position i of the n lords.
pub fn nak_ad_position(i: i64, j: i64, n: i64, method: i64, reverse: bool) -> Result<i64> {
    let j = if reverse { -j } else { j };
    let shift = [j, -j, 1 + j, 1 - j, -1 + j, -1 - j];
    let k = *super::py_index(&shift, method).ok_or_else(|| Error::Value("tuple index out of range".into()))?;
    Ok((i + k).rem_euclid(n))
}

fn index_of(lords: &[i64], lord: i64) -> Result<i64> {
    lords.iter().position(|&l| l == lord).map(|i| i as i64).ok_or_else(|| Error::Value(format!("{lord} is not in list")))
}

/// dasa_seed: (nakshatra, fraction left, longitude) of a seed's point with the dasa ayanamsa correction; seeds 1 .. 3
/// (Utpanna, Kshema, Adhana) the Moon's 5th, 4th and 8th nakshatras.
pub fn dasa_seed(seed: i64, lon: f64, nak: i64, correction: f64) -> (i64, f64, f64) {
    let x = py::rem(lon + correction, 360.0);
    let left = 1.0 - (x * 0.07500000000000001 - nak as f64);
    let shift = match seed {
        1 => Some((4, 53.333333333333336)),
        2 => Some((3, 40.0)),
        3 => Some((7, 93.33333333333334)),
        _ => None,
    };
    match shift {
        Some((k, arc)) => ((nak + k).rem_euclid(27), left, py::rem(x + arc, 360.0)),
        None => (nak, left, x),
    }
}

/// _seed: (nakshatra, fraction left, longitude) of start point `seed`.
pub fn seed_of(dc: &DasaChart, seed: i64) -> Result<(i64, f64, f64)> {
    let p = *super::py_index(&DASA_SEEDS, seed).ok_or_else(|| Error::Value("list index out of range".into()))?;
    let lon = dc.point(p);
    Ok(dasa_seed(seed, lon, (py::rem(lon + dc.correction, 360.0) / NAK) as i64, dc.correction))
}

/// _conditional: mahadasas from lord position k (backwards when `reverse`, with the balance 1 - `balance`), the first
/// cut to the balance; antardasas by nak_ad_position; `tribhagi`: the cycle three times at a third of the years.
#[allow(clippy::too_many_arguments)]
pub fn conditional(clock: &Clock, lords: &[i64], years: &[f64], k: i64, n: usize, balance: f64, reverse: bool, ad_method: i64,
                   tribhagi: bool) -> Result<Vec<Period>> {
    let (mut ls, mut ys) = cycle(lords, years, k, n, reverse);
    if tribhagi {
        ls = ls.repeat(3);
        ys = ys.iter().map(|y| y / 3.0).collect::<Vec<_>>().repeat(3);
    }
    let (by, tot) = by_lord(lords, years);
    let balance = if reverse { 1.0 - balance } else { balance };
    let m = lords.len() as i64;
    // the antardasa lords, checked once (an ad_method out of range is the Python's IndexError)
    nak_ad_position(0, 0, m, ad_method, reverse)?;
    let sub = |_i: usize, lord: i64| -> Vec<i64> {
        let pos = index_of(lords, lord).unwrap_or(0);
        (0..m).map(|j| lords[nak_ad_position(pos, j, m, ad_method, reverse).unwrap_or(0) as usize]).collect()
    };
    periods(clock, &ls, &ys, -(1.0 - balance) * ys[0], Some(&sub), Some((&by, tot)))
}

#[allow(clippy::too_many_arguments)]
pub fn nakshatra_dasa(name: &str, dc: &DasaChart, clock: &Clock, shift: i64, reverse: bool, ad_method: i64, seed: i64, tribhagi: bool,
                      progress: i64) -> Result<Vec<Period>> {
    let (lords, years, idx, n) = table(name).ok_or_else(|| Error::Internal(format!("KeyError: {name}")))?;
    let (nak, left, _) = seed_of(dc, seed)?;
    let nak = (nak + progress).rem_euclid(27);
    let tribhagi = tribhagi && !matches!(name, "yogini" | "shattrimsa");
    conditional(clock, lords, years, (idx(nak) - shift).rem_euclid(27), n, left, reverse, ad_method, tribhagi)
}

#[allow(clippy::too_many_arguments)]
pub fn vimsottari_dasa(dc: &DasaChart, clock: &Clock, shift: i64, reverse: bool, ad_method: i64, seed: i64, tribhagi: bool,
                       progress: i64) -> Result<Vec<Period>> {
    let (nak, left, _) = seed_of(dc, seed)?;
    let nak = (nak + progress).rem_euclid(27);
    let mut out = conditional(clock, &VIMSOTTARI_LORDS, &VIMSOTTARI_YEARS, (nak - shift).rem_euclid(9), 9, left, reverse, ad_method, tribhagi)?;
    if tribhagi {
        for (i, md) in out.iter_mut().enumerate() {
            let i = i as i64;
            md.nak = Some((nak + if reverse { -i } else { i }).rem_euclid(27));
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub fn group_dasa(name: &str, dc: &DasaChart, clock: &Clock, shift: i64, ad_method: i64, seed: i64, tribhagi: bool, progress: i64,
                  past_table: bool) -> Result<Vec<Period>> {
    let (lords, groups, years, first) = group_table(name);
    let moon = py::rem(seed_of(dc, seed)?.2 - shift as f64 * NAK, 360.0);
    let mut s = first + progress;
    let off = if past_table && s >= 28 {
        let past = *super::py_index(&PAST_TABLE_STARTS, s - 28).ok_or_else(|| Error::Value("list index out of range".into()))?;
        past - NAK28_START[s.rem_euclid(28) as usize]
    } else {
        0.0
    };
    let end = |i: i64| if i.rem_euclid(28) == 27 { 360.0 } else { NAK28_START[(i.rem_euclid(28) + 1) as usize] };
    for g in 0..8 {
        let lo = NAK28_START[s.rem_euclid(28) as usize] + off;
        let hi = end(s + groups[g] - 1) + off;
        let span = py::rem(hi - lo, 360.0);
        if py::rem(moon - lo, 360.0) < span {
            return conditional(clock, lords, years, g as i64, 8, 1.0 - py::rem(moon - lo, 360.0) / span, false, ad_method, tribhagi);
        }
        s += groups[g];
    }
    Err(Error::Internal("AssertionError: nakshatra groups cover the zodiac".into()))
}

pub fn saptarshi_dasa(dc: &DasaChart, clock: &Clock, progress: i64) -> Result<Vec<Period>> {
    let k = (dc.jc.lons[0] / NAK) as i64 + progress;
    let ls: Vec<i64> = (0..27).map(|i| (k - i).rem_euclid(27)).collect();
    let sub = |_i: usize, lord: i64| (0..10).map(|j| (lord - j).rem_euclid(27)).collect();
    periods(clock, &ls, &[10.0; 27], 0.0, Some(&sub), None)
}

fn elongation(dc: &DasaChart) -> f64 {
    py::rem(dc.jc.lons[2] - dc.jc.lons[1], 360.0)
}

fn progressed_lord(lord: i64, progress: i64, n: i64) -> i64 {
    (lord + progress - 1).rem_euclid(n) + 1
}

pub fn tithi_ashtottari_dasa(dc: &DasaChart, clock: &Clock, progress: i64) -> Result<Vec<Period>> {
    let lords = [6i64, 1, 2, 3, 4, 7, 5, 8];
    let years = [21.0, 6.0, 15.0, 8.0, 17.0, 10.0, 19.0, 12.0];
    let e = elongation(dc);
    let t = (e / 12.0) as usize;
    let k = index_of(&lords, progressed_lord(TITHI_LORD[t], progress, 8))?;
    let (ls, ys) = cycle(&lords, &years, k, 9, false);
    let (by, tot) = by_lord(&lords, &years);
    let sub = |_i: usize, lord: i64| {
        let at = index_of(&lords, lord).unwrap_or(0);
        (0..8).map(|j| lords[((at + 1 + j) % 8) as usize]).collect()
    };
    periods(clock, &ls, &ys, -(1.0 - (12.0 * (t as f64 + 1.0) - e) / 12.0) * ys[0], Some(&sub), Some((&by, tot)))
}

pub fn tithi_yogini_dasa(dc: &DasaChart, clock: &Clock, progress: i64) -> Result<Vec<Period>> {
    let lords = [3i64, 4, 7, 6, 8, 2, 1, 5];
    let years = [4.0, 5.0, 6.0, 7.0, 8.0, 1.0, 2.0, 3.0];
    let e = elongation(dc);
    let t = (e / 12.0) as usize;
    let k = index_of(&lords, progressed_lord(TITHI_LORD[t], progress, 8))?;
    conditional(clock, &lords, &years, k, 24, (12.0 * (t as f64 + 1.0) - e) / 12.0, false, 0, false)
}

pub fn yoga_vimsottari_dasa(dc: &DasaChart, clock: &Clock, progress: i64) -> Result<Vec<Period>> {
    let y = py::rem(dc.jc.lons[1] + dc.jc.lons[2], 360.0) / NAK;
    let k = index_of(&VIMSOTTARI_LORDS, progressed_lord(YOGA_LORD[(y as i64 % 9) as usize], progress, 9))?;
    conditional(clock, &VIMSOTTARI_LORDS, &VIMSOTTARI_YEARS, k, 10, 1.0 - (y - y.trunc()), false, 0, false)
}

pub fn karana_chaturaseeti_dasa(dc: &DasaChart, clock: &Clock, progress: i64, event: bool) -> Result<Vec<Period>> {
    let e = elongation(dc);
    let k = (e / 6.0) as i64;
    let kind = if k == 0 {
        10
    } else if k >= 57 {
        7 + (k - 57)
    } else {
        (k - 1).rem_euclid(7)
    };
    let lord = if kind < 7 { kind + 1 } else { crate::strength::SIGN_LORDS[(dc.jc.signs[0][0] + kind * 3 + 123).rem_euclid(12) as usize] as i64 };
    conditional(clock, &[1, 2, 3, 4, 5, 6, 7], &[12.0; 7], lord - 1 + progress, if event { 8 } else { 7 }, 1.0 - (e / 6.0 - k as f64), false, 0, false)
}
