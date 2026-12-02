//! The graha dasas (core_logic/dasa_systems/graha.py): Moola (BJ 8.1-2), AK Kendradi graha, Naisargika (BPHS 43.16-17),
//! Sudarsana Chakra (BPHS 74), Buddhi gati, Karaka (BPHS 46.178) and Tara (BPHS 46.207-209).

use super::nakshatra::VIMSOTTARI_LORDS;
use super::rasi::{direction, kendradi, KENDRA_ORDER};
use super::{periods, Clock, DasaChart, Period, NAK};
use crate::error::Result;
use crate::py;
use crate::strength as S;

type Signs = [i64; 10];

/// Vimsottari years by point (Moola dasa)
const VIM_YEARS: [f64; 10] = [0.0, 6.0, 10.0, 7.0, 17.0, 16.0, 20.0, 19.0, 18.0, 7.0];
/// moolatrikona signs by point
const MOOLATRIKONA_DASA: [i64; 10] = [12, 4, 1, 0, 5, 8, 6, 10, 10, 7];
/// own signs by point
const OWN_SIGNS: [(i64, i64); 10] = [(0, 0), (4, 4), (3, 3), (0, 7), (2, 5), (8, 11), (1, 6), (9, 10), (10, 10), (7, 7)];

fn m12(x: i64) -> i64 {
    x.rem_euclid(12)
}

fn moola_years(p: usize, sg: &Signs, no_correction: bool) -> i64 {
    let (s, mt) = (sg[p], MOOLATRIKONA_DASA[p]);
    if mt == s && no_correction {
        return VIM_YEARS[p] as i64;
    }
    let mut n = if mt == s { 12 } else { m12(mt - s) };
    if mt != s {
        if S::exaltation(p) == s && n < 12 {
            n += 1;
        } else if S::debilitation(p) == s && n > 0 {
            n -= 1;
        }
    }
    let r = VIM_YEARS[p] as i64 - n;
    if r < 0 {
        -r
    } else if r == 0 {
        VIM_YEARS[p] as i64
    } else {
        r
    }
}

pub fn moola_dasa(dc: &DasaChart, clock: &Clock, use_lagna: bool, use_moon: bool, use_sun: bool, no_correction: bool) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let count = |s: i64| sg[1..10].iter().filter(|&&x| x == s).count() as i64;
    let cands = [
        (sg[0], if use_lagna { count(sg[0]) + 1 } else { 0 }),
        (sg[2], if use_moon { count(sg[2]) } else { 0 }),
        (sg[1], if use_sun { count(sg[1]) } else { 0 }),
    ];
    let top = cands.iter().map(|c| c.1).max().unwrap_or(0);
    let tops: Vec<i64> = cands.iter().filter(|c| c.1 == top).map(|c| c.0).collect();
    let seed = S::sort_signs(&tops, &sg, &lons, 'B')[0];
    let d = if seed.rem_euclid(2) == 1 { -1 } else { 1 };
    let signs: Vec<i64> = KENDRA_ORDER.iter().map(|k| m12(seed + k * d)).collect();
    let signs: Vec<i64> = [0, 4, 8].iter().flat_map(|&g| S::sort_signs(&signs[g..g + 4], &sg, &lons, 'B')).collect();
    let order: Vec<i64> = signs.iter().flat_map(|&s| S::planets_in_sign(s, &sg, &lons)).map(|p| p as i64).collect();
    let first: Vec<f64> = order.iter().map(|&p| moola_years(p as usize, &sg, no_correction) as f64).collect();
    let mut by = vec![0.0; 10];
    for (&p, &y) in order.iter().zip(&first) {
        by[p as usize] = y;
    }
    let mut lords = order.clone();
    lords.extend(&order);
    let mut years = first.clone();
    years.extend(order.iter().zip(&first).map(|(&p, y)| VIM_YEARS[p as usize] - y));
    let n = order.len();
    let sub = |i: usize, _p: i64| (0..9).map(|j| order[(i + j) % n]).collect();
    periods(clock, &lords, &years, 0.0, Some(&sub), Some((&by, py::sum(first.iter().copied()))))
}

/// Kendras, panaparas, apoklimas each sorted by rule B, then the grahas in each sign by dignity.
fn graha_order(signs: &[i64], sg: &Signs, lons: &[f64; 10]) -> Vec<usize> {
    [0, 4, 8].iter().flat_map(|&g| S::sort_signs(&signs[g..g + 4], sg, lons, 'B')).flat_map(|s| S::planets_in_sign(s, sg, lons)).collect()
}

fn count_to(own: i64, sign: i64, p: usize) -> i64 {
    let mut n = (if sign.div_euclid(3).rem_euclid(2) == 0 { own - sign } else { sign - own }).rem_euclid(12);
    if n == 0 {
        n = 12;
    }
    if S::exaltation(p) == sign && n < 12 {
        n += 1;
    }
    if S::debilitation(p) == sign && n > 0 {
        n -= 1;
    }
    n
}

pub fn ak_kendradi_graha_dasa(dc: &DasaChart, clock: &Clock, varga: i64) -> Result<Vec<Period>> {
    let sg = *super::py_index(&dc.jc.signs, varga).ok_or_else(|| crate::Error::Value("list index out of range".into()))?;
    let lons = dc.jc.lons;
    let seed = sg[dc.jc.atmakaraka()];
    let d = direction(if seed.rem_euclid(2) == 1 { -1 } else { 1 }, S::direction_override(seed, &sg, &lons));
    let order: Vec<i64> = graha_order(&kendradi(seed, d == 1), &sg, &lons).into_iter().filter(|&p| p != 9).take(8).map(|p| p as i64).collect();
    let ys: Vec<f64> = order
        .iter()
        .map(|&p| {
            let (a, b) = OWN_SIGNS[p as usize];
            count_to(a, sg[p as usize], p as usize).max(count_to(b, sg[p as usize], p as usize)) as f64
        })
        .collect();
    let mut by = vec![0.0; 10];
    for (&p, &y) in order.iter().zip(&ys) {
        by[p as usize] = y;
    }
    let all = order.clone();
    let sub = move |_i: usize, _p: i64| all.clone();
    periods(clock, &order, &ys, 0.0, Some(&sub), Some((&by, py::sum(ys.iter().copied()))))
}

pub fn naisargika_dasa(dc: &DasaChart, clock: &Clock, no_ad_for_md_lord: bool, third_tenth_no_ad: bool, others_no_ad: bool) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let lords = [2i64, 3, 4, 6, 5, 1, 7, 0];
    let years = [1.0, 2.0, 9.0, 20.0, 18.0, 20.0, 50.0, 12.0];
    let mut out = periods(clock, &lords, &years, 0.0, None, None)?;
    let mut t = 0.0;
    for md in &mut out {
        let p = md.lord as usize;
        let mut weights: Vec<(i64, f64)> = Vec::new();
        for q in graha_order(&kendradi(sg[p], true), &sg, &lons) {
            if !(1..=7).contains(&q) {
                continue;
            }
            let h = m12(sg[q] - sg[p]);
            let w = if h == 0 && q == p {
                if no_ad_for_md_lord {
                    continue;
                }
                1.0
            } else if h == 0 {
                0.5
            } else if h == 2 || h == 9 {
                if third_tenth_no_ad {
                    continue;
                }
                1.0
            } else {
                match h {
                    3 | 7 => 0.25,
                    4 | 8 => 1.0 / 3.0,
                    6 => 1.0 / 7.0,
                    _ => {
                        if others_no_ad {
                            continue;
                        }
                        1.0
                    }
                }
            };
            weights.push((q as i64, w));
        }
        let tot = py::sum(weights.iter().map(|w| w.1));
        let mut a = t;
        let mut ads = Vec::new();
        for (q, w) in weights {
            let ay = md.years * w / tot;
            ads.push(Period::new(q, clock.date(a)?, clock.date(a + ay)?, ay, a));
            a += ay;
        }
        md.antardasas = Some(ads);
        t += md.years;
    }
    Ok(out)
}

pub fn sudarsana_chakra_dasa(dc: &DasaChart, clock: &Clock, varga: i64, ad_from_lord: bool) -> Result<Vec<Period>> {
    let sg = *super::py_index(&dc.jc.signs, varga).ok_or_else(|| crate::Error::Value("list index out of range".into()))?;
    let start = move |s: i64| if ad_from_lord { sg[S::SIGN_LORDS[s as usize]] } else { s };
    let ls: Vec<i64> = (0..12).map(|i| m12(sg[0] + i)).collect();
    let sub = move |_i: usize, s: i64| (0..12).map(|j| m12(start(s) + j)).collect();
    let mut out = periods(clock, &ls, &[1.0; 12], 0.0, Some(&sub), None)?;
    for (i, md) in out.iter_mut().enumerate() {
        let i = i as i64;
        let (mm, ms) = (m12(sg[2] + i), m12(sg[1] + i));
        md.moon = Some(mm);
        md.sun = Some(ms);
        for (j, ad) in md.antardasas.iter_mut().flatten().enumerate() {
            let j = j as i64;
            if ad_from_lord {
                ad.moon = Some(m12(sg[S::SIGN_LORDS[mm as usize]] + j));
                ad.sun = Some(m12(sg[S::SIGN_LORDS[ms as usize]] + j));
            } else {
                ad.moon = Some(m12(mm + j));
                ad.sun = Some(m12(ms + j));
            }
        }
    }
    Ok(out)
}

pub fn buddhi_gati_dasa(dc: &DasaChart, clock: &Clock, varga: i64) -> Result<Vec<Period>> {
    let sg = *super::py_index(&dc.jc.signs, varga).ok_or_else(|| crate::Error::Value("list index out of range".into()))?;
    let val = |p: usize| py::rem(dc.jc.lons[p], 30.0) + (12 - (m12(sg[p] - sg[0]) + 9).rem_euclid(12)) as f64 * 100.0;
    let mut order: Vec<i64> = Vec::new();
    for p in 1..10usize {
        let mut k = 0;
        while k < order.len() && !(val(order[k] as usize) < val(p)) {
            k += 1;
        }
        order.insert(k, p as i64);
    }
    let mut ads: Vec<i64> = order[..3].to_vec();
    ads.extend(&order);
    let head: Vec<i64> = order[..3].to_vec();
    order.extend(head);
    let ys: Vec<f64> = order
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let n = m12(sg[0] - sg[p as usize] + i as i64);
            if n == 0 { 12.0 } else { n as f64 }
        })
        .collect();
    let mut lords = order.clone();
    lords.extend(&order);
    let mut years = ys.clone();
    years.extend(ys.iter().map(|y| 12.0 - y));
    let sub = |_i: usize, p: i64| {
        let at = ads.iter().position(|&x| x == p).unwrap_or(0);
        (0..12).map(|j| ads[(j + at) % 12]).collect()
    };
    periods(clock, &lords, &years, 0.0, Some(&sub), None)
}

/// The 8 chara karakas (AK .. DK) by degree in the sign, Rahu counted from the end (BPHS 32.3-17).
fn karakas(dc: &DasaChart) -> Vec<i64> {
    let mut deg: Vec<f64> = dc.jc.lons[..9].iter().map(|&x| py::rem(x, 30.0)).collect();
    deg[8] = 30.0 - deg[8];
    let mut ks: Vec<i64> = (1..9).collect();
    ks.sort_by(|&a, &b| (-deg[a as usize]).partial_cmp(&-deg[b as usize]).unwrap_or(std::cmp::Ordering::Equal));
    ks
}

pub fn karaka_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let sg = dc.jc.signs[0];
    let ks = karakas(dc);
    let n = ks.len();
    let ys: Vec<f64> = ks.iter().map(|&p| {
        let h = m12(sg[p as usize] - sg[0]);
        if h == 0 { 12.0 } else { h as f64 }
    }).collect();
    let second: Vec<f64> = ys.iter().map(|y| 12.0 - y).collect();
    let mut lords = ks.clone();
    lords.extend(&ks);
    let mut years = ys.clone();
    years.extend(&second);
    let mut out = periods(clock, &lords, &years, 0.0, None, None)?;
    let mut t = 0.0;
    for (i, md) in out.iter_mut().enumerate() {
        md.karaka = Some((i % n) as i64);
        let (cyc, tot) = if i < n { (&ys, py::sum(ys.iter().copied())) } else { (&second, py::sum(second.iter().copied())) };
        let mut a = t;
        let mut ads = Vec::new();
        for j in 1..=n {
            let k = (i + j) % n;
            let ay = md.years * cyc[k] / tot;
            let mut ad = Period::new(ks[k], clock.date(a)?, clock.date(a + ay)?, ay, a);
            ad.karaka = Some(k as i64);
            ads.push(ad);
            a += ay;
        }
        md.antardasas = Some(ads);
        t += md.years;
    }
    Ok(out)
}

pub fn tara_dasa(dc: &DasaChart, clock: &Clock, parasara: bool, direction_from_star: bool, use_sesham: bool, sesham_rev_apasavya: bool) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let lag = sg[0];
    let (order, point): (Vec<i64>, usize) = if parasara {
        let kendras = S::sort_signs(&kendradi(lag, true)[..4], &sg, &lons, 'B');
        let first = kendras.iter().flat_map(|&k| S::planets_in_sign(k, &sg, &lons)).next();
        let start = match first {
            Some(f) => f as i64,
            None => VIMSOTTARI_LORDS[((lons[2] / NAK) as i64 % 9) as usize],
        };
        let k = VIMSOTTARI_LORDS.iter().position(|&l| l == start).ok_or_else(|| crate::Error::Value(format!("{start} is not in list")))?;
        ((0..9).map(|i| VIMSOTTARI_LORDS[(k + i) % 9]).collect(), 2)
    } else {
        let d = if direction_from_star {
            let p = S::planets_in_sign(lag, &sg, &lons).first().copied().unwrap_or(2);
            if ((lons[p] / NAK) as i64 / 3) % 2 == 1 { -1 } else { 1 }
        } else {
            direction(if lag.rem_euclid(2) == 1 { -1 } else { 1 }, S::direction_override(lag, &sg, &lons))
        };
        (graha_order(&kendradi(lag, d == 1), &sg, &lons).into_iter().map(|p| p as i64).collect(), if sg[2] == sg[0] { 0 } else { 2 })
    };
    let nak = (lons[point] / NAK) as i64;
    let mut bal = 1.0 - py::rem(lons[point], NAK) / NAK;
    if sesham_rev_apasavya && !parasara && (nak / 3) % 2 == 1 {
        bal = 1.0 - bal;
    }
    let ys: Vec<f64> = order.iter().map(|&p| VIM_YEARS[p as usize]).collect();
    let mut by = vec![0.0; 10];
    for (&p, &y) in order.iter().zip(&ys) {
        by[p as usize] = y;
    }
    let start = if use_sesham || parasara { -(1.0 - bal) * ys[0] } else { 0.0 };
    let n = order.len();
    let sub = |i: usize, _p: i64| (0..9).map(|j| order[(i + j) % n]).collect();
    periods(clock, &order, &ys, start, Some(&sub), Some((&by, py::sum(ys.iter().copied()))))
}
