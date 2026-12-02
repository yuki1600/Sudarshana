//! The rasi dasas (core_logic/dasa_systems/rasi.py): Narayana (PVR 18) and its kin, Sudasa (PVR 20), Shoola and
//! Niryaana shoola (BPHS 46.181-182; PVR 22-23), Brahma and Sthira (BPHS 46.168-173), Mandooka, Varnada (BPHS
//! 5.10-24), Navamsa, the Kendradi, Trikona, Yogardha, Paryaaya, the Chara dasas (BPHS 46.158-167) and Drigdasa (BPHS
//! 46.185-187); and Patyayini, Kaala, Chakra and Rasi-bhukta Vimsottari, which live with them.

use super::nakshatra::{VIMSOTTARI_LORDS, VIMSOTTARI_YEARS};
use super::{cycle, periods, Clock, DasaChart, Period, NAK};
use crate::error::{Error, Result};
use crate::jchart::VARGA_NUMBER;
use crate::py;
use crate::strength as S;

type Signs = [i64; 10];

pub const KENDRA_ORDER: [i64; 12] = [0, 3, 6, 9, 1, 4, 7, 10, 2, 5, 8, 11];
const NARAYANA_STEPS: [[i64; 12]; 3] =
    [[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], [0, 5, 10, 3, 8, 1, 6, 11, 4, 9, 2, 7], [0, 4, 8, 9, 1, 5, 6, 10, 2, 3, 7, 11]];
const NAVAMSA_EVEN: [i64; 12] = [7, 6, 5, 10, 9, 2, 1, 0, 11, 4, 3, 8];
const AD_STEPS: [[i64; 12]; 3] =
    [[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], [0, 5, 10, 3, 8, 1, 6, 11, 4, 9, 2, 7], [0, 3, 6, 9, 4, 7, 10, 1, 8, 11, 2, 5]];
const RANGACHARYA_STEPS: [[i64; 12]; 3] =
    [[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], [0, 5, 10, 3, 8, 1, 6, 11, 4, 9, 2, 7], [0, 4, 8, 1, 5, 9, 2, 6, 10, 3, 7, 11]];

fn m12(x: i64) -> i64 {
    x.rem_euclid(12)
}

fn odd(x: i64) -> bool {
    x.rem_euclid(2) == 1
}

fn signs(dc: &DasaChart, v: i64) -> Result<Signs> {
    super::py_index(&dc.jc.signs, v).copied().ok_or_else(|| Error::Value("list index out of range".into()))
}

/// Rasi dasa direction from a sign's parity (+1 / -1), forced forward (1) or reversed (2) by Saturn / Ketu.
pub fn direction(odd_forward: i64, over: i64) -> i64 {
    match over {
        1 => 1,
        2 => -odd_forward,
        _ => odd_forward,
    }
}

fn parity_dir(sign: i64) -> i64 {
    if odd(sign) { -1 } else { 1 }
}

/// Twelve signs, `ls` twice, the second cycle 12 - years.
fn twice(ls: &[i64], ys: &[f64]) -> (Vec<i64>, Vec<f64>) {
    let mut l = ls.to_vec();
    l.extend_from_slice(ls);
    let mut y = ys.to_vec();
    y.extend(ys.iter().map(|v| 12.0 - v));
    (l, y)
}

/// Narayana-type antardasas: 12 signs from the sign of the lord of the stronger of the mahadasa sign and its 7th (the
/// sign itself when not `stronger`), direction by that sign's parity and Saturn / Ketu.
fn from_lord_of_stronger(sg: Signs, lons: [f64; 10], stronger: bool) -> impl Fn(usize, i64) -> Vec<i64> {
    move |_i, sign| {
        let s7 = if stronger { S::stronger_of_7th(sign, &sg, &lons) } else { sign };
        let start = sg[S::dasa_sign_lord(s7, &sg)];
        let dd = direction(parity_dir(start), S::direction_override(s7, &sg, &lons));
        (0..12).map(|j| m12(start + j * dd)).collect()
    }
}

fn forward_from(f: impl Fn(i64) -> i64) -> impl Fn(usize, i64) -> Vec<i64> {
    move |_i, sign| {
        let s = f(sign);
        (0..12).map(|j| m12(s + j)).collect()
    }
}

/// Antardasas from the stronger of the sign and its 7th by the sign's modality steps, backwards for an even sign.
fn steps_sub(sg: Signs, lons: [f64; 10]) -> impl Fn(usize, i64) -> Vec<i64> {
    move |_i, s| {
        let base = S::stronger_of_7th(s, &sg, &lons);
        AD_STEPS[s.rem_euclid(3) as usize].iter().map(|k| m12(k * parity_dir(s) + base)).collect()
    }
}

fn narayana_years(ls: &[i64], sg: &Signs) -> Vec<f64> {
    ls.iter()
        .map(|&s| {
            let lord = S::dasa_sign_lord(s, sg);
            S::sign_count(sg[lord], s, lord) as f64
        })
        .collect()
}

fn narayana_like(clock: &Clock, sg: Signs, lons: [f64; 10], ls: &[i64]) -> Result<Vec<Period>> {
    let (l, y) = twice(ls, &narayana_years(ls, &sg));
    periods(clock, &l, &y, 0.0, Some(&from_lord_of_stronger(sg, lons, true)), None)
}

fn narayana_order(seed: i64, sg: &Signs, lons: &[f64; 10]) -> Vec<i64> {
    let seed = S::typed_start().unwrap_or(seed);
    let flag = S::direction_override(seed, sg, lons);
    let d = direction(if (seed + 8).div_euclid(3).rem_euclid(2) == 1 { -1 } else { 1 }, flag);
    let steps = NARAYANA_STEPS[if flag == 1 { 0 } else { seed.rem_euclid(3) as usize }];
    (0..12).map(|i| m12(steps[i] * d + seed)).collect()
}

fn narayana_years_alt(sign: i64, sg: &Signs) -> i64 {
    let lord = S::dasa_sign_lord(sign, sg);
    let ls = sg[lord];
    let mut n = (if ls.div_euclid(3).rem_euclid(2) == 0 { sign - ls } else { ls - sign }).rem_euclid(12);
    if n == 0 {
        n = 12;
    }
    if m12(ls + 6) == sign {
        n = 10;
    }
    if S::exaltation(lord) == ls && n < 12 {
        n += 1;
    }
    if S::debilitation(lord) == ls && n > 0 {
        n -= 1;
    }
    n
}

pub fn narayana_dasa(dc: &DasaChart, clock: &Clock, varga: i64, option: i64) -> Result<Vec<Period>> {
    let (sg, lons) = (signs(dc, varga)?, dc.jc.lons);
    let mut seed = sg[0];
    if varga != 0 {
        let n = *super::py_index(&VARGA_NUMBER, varga).ok_or_else(|| Error::Value("list index out of range".into()))?;
        seed = sg[S::dasa_sign_lord(m12(n + 11 + dc.jc.signs[0][0]), &sg)];
    }
    match option {
        0 => narayana_like(clock, sg, lons, &narayana_order(S::stronger_of_7th(seed, &sg, &lons), &sg, &lons)),
        2 => {
            let ls = narayana_order(S::stronger_of_7th(seed, &sg, &lons), &sg, &lons);
            periods(clock, &ls, &[10.0; 12], 0.0, Some(&from_lord_of_stronger(sg, lons, true)), None)
        }
        _ => {
            let ls = narayana_order(seed, &sg, &lons);
            let ys: Vec<f64> = ls.iter().map(|&s| narayana_years_alt(s, &sg) as f64).collect();
            let (l, y) = twice(&ls, &ys);
            periods(clock, &l, &y, 0.0, Some(&from_lord_of_stronger(sg, lons, false)), None)
        }
    }
}

pub fn sudasa(dc: &DasaChart, clock: &Clock, ad_option: i64, sl_lon: Option<f64>) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let sree = dc.special("Sree_Lagna");
    let sl = ((sree / 30.0) as i64).rem_euclid(12);
    let sl_lon = sl_lon.unwrap_or(sree);
    let d = direction(parity_dir(sl), S::direction_override(sl, &sg, &lons));
    let mut ls = Vec::new();
    let mut base = sl;
    for _ in 0..3 {
        let mut best = base;
        for k in [3, 6, 9] {
            best = S::stronger_sign(best, m12(base + k), &sg, &lons, 'A');
        }
        ls.extend([0, 3, 6, 9].iter().map(|k| m12(best + k * d)));
        base = best + 1; // not wrapped: after Pisces the comparison takes a "sign 12" (no grahas, lord 0)
    }
    let mut ys: Vec<f64> = ls
        .iter()
        .map(|&s| {
            let lord = S::dasa_sign_lord(s, &sg);
            S::sign_count(sg[lord], s, lord) as f64
        })
        .collect();
    ys[0] *= 1.0 - py::rem(sl_lon, 30.0) / 30.0;
    let sub = move |_i: usize, sign: i64| -> Vec<i64> {
        let r = if matches!(ad_option, 1 | 2) { sign } else { S::stronger_of_7th(sign, &sg, &lons) };
        let start = if ad_option == 0 { sg[S::dasa_sign_lord(r, &sg)] } else { r };
        let dd = direction(parity_dir(start), S::direction_override(r, &sg, &lons));
        if matches!(ad_option, 1 | 3) {
            KENDRA_ORDER.iter().map(|k| m12(start + k * dd)).collect()
        } else {
            (0..12).map(|k| m12(start + k * dd)).collect()
        }
    };
    let (l, y) = twice(&ls, &ys);
    periods(clock, &l, &y, 0.0, Some(&sub), None)
}

pub fn shoola_dasa(dc: &DasaChart, clock: &Clock, ad_start: i64) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = S::stronger_of_7th(sg[0], &sg, &lons);
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i)).collect();
    let start = move |s: i64| {
        if ad_start == 0 {
            return s;
        }
        let s7 = S::stronger_of_7th(s, &sg, &lons);
        if ad_start == 2 { sg[S::dasa_sign_lord(s7, &sg)] } else { s7 }
    };
    periods(clock, &ls, &[9.0; 12], 0.0, Some(&forward_from(start)), None)
}

pub fn navamsa_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let start = move |s: i64| {
        let s = S::stronger_of_7th(s, &sg, &lons);
        if odd(s) { NAVAMSA_EVEN[s as usize] } else { s }
    };
    let seed = start(sg[0]);
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i)).collect();
    periods(clock, &ls, &[9.0; 12], 0.0, Some(&forward_from(start)), None)
}

fn seven_eight_nine(ls: &[i64]) -> Vec<f64> {
    ls.iter().map(|s| 7.0 + s.rem_euclid(3) as f64).collect()
}

pub fn niryaana_shoola_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = S::stronger_of_7th(m12(sg[0] + 7), &sg, &lons);
    let d = direction(parity_dir(seed), S::direction_override(seed, &sg, &lons));
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i * d)).collect();
    periods(clock, &ls, &seven_eight_nine(&ls), 0.0, Some(&from_lord_of_stronger(sg, lons, true)), None)
}

/// Brahma (BPHS 46.170-173; JUS 2.1).
pub fn brahma_planet(dc: &DasaChart) -> usize {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let ak = sg[dc.jc.atmakaraka()];
    let mut h = m12(ak + 7);
    if h == sg[8] || h == sg[9] || ak == sg[8] || ak == sg[9] {
        h = m12(ak + 5);
    }
    let lord = S::sign_lord(h, &sg, &lons);
    if sg[lord] == h {
        return lord;
    }
    let (lag, sev) = (sg[0], m12(sg[0] + 6));
    let a = S::stronger_sign(lag, sev, &sg, &lons, 'A');
    let b = if a == lag { sev } else { lag };
    let lords = |base: i64| -> Vec<usize> { [5, 7, 11].iter().map(|k| S::sign_lord(m12(base + k), &sg, &lons)).collect() };
    let mut cands: Vec<usize> = Vec::new();
    for (base, house) in [(a, true), (b, true), (a, false), (b, false)] {
        cands = lords(base).into_iter().filter(|&p| sg[p].rem_euclid(2) == 0 && (!house || m12(sg[p] - base) > 5)).collect();
        if !cands.is_empty() {
            break;
        }
    }
    if cands.is_empty() {
        cands = lords(a);
    }
    let mut best = cands[0];
    for &p in &cands[1..] {
        best = S::stronger_by_dignity(best, p, &sg, &lons);
    }
    let best = match best {
        7 => 3,
        8 => 4,
        9 => 5,
        b => b,
    };
    if (1..=6).contains(&best) { best } else { 1 }
}

pub fn brahma_dasa(dc: &DasaChart, clock: &Clock, seed: Option<i64>) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let mut seed = seed.unwrap_or_else(|| sg[brahma_planet(dc)]);
    if odd(seed) {
        seed = m12(seed + 6);
    }
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i)).collect();
    let ys: Vec<f64> = ls
        .iter()
        .map(|&s| {
            let lord = S::sign_lord(m12(s + if s.rem_euclid(2) == 0 { 5 } else { 7 }), &sg, &lons);
            let ls_ = sg[lord];
            let mut n = (if s.rem_euclid(2) == 0 { ls_ - s } else { s - ls_ }).rem_euclid(12);
            if S::exaltation(lord) == ls_ && n < 12 {
                n += 1;
            }
            if S::debilitation(lord) == ls_ && n > 0 {
                n -= 1;
            }
            n as f64
        })
        .collect();
    let (l, y) = twice(&ls, &ys);
    periods(clock, &l, &y, 0.0, Some(&forward_from(move |s| sg[S::dasa_sign_lord(s, &sg)])), None)
}

pub fn sthira_dasa(dc: &DasaChart, clock: &Clock, seed: Option<i64>) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = seed.unwrap_or_else(|| sg[brahma_planet(dc)]);
    let d = direction(parity_dir(seed), S::direction_override(seed, &sg, &lons));
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i * d)).collect();
    periods(clock, &ls, &seven_eight_nine(&ls), 0.0, Some(&from_lord_of_stronger(sg, lons, true)), None)
}

pub fn mandooka_d11_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[10], dc.jc.lons);
    let seed = m12(sg[0] + 10);
    let d = direction(parity_dir(seed), S::direction_override(seed, &sg, &lons));
    let mut ls: Vec<i64> = (0..6).map(|i| m12(seed + 2 * i * d)).collect();
    ls.extend((0..6).map(|i| m12(seed + d + 2 * i * d)));
    periods(clock, &ls, &seven_eight_nine(&ls), 0.0, Some(&from_lord_of_stronger(sg, lons, true)), None)
}

pub fn mandooka_knrao_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let sg = dc.jc.signs[0];
    let seed = if sg[0].rem_euclid(2) == 0 { sg[0] } else { m12(sg[0] + 6) };
    let d = parity_dir(seed);
    let ls: Vec<i64> = KENDRA_ORDER.iter().map(|k| m12(k * d + seed)).collect();
    let ys: Vec<f64> = ls
        .iter()
        .map(|&s| {
            let ls_ = sg[S::SIGN_LORDS[s as usize]];
            let n = (if s.rem_euclid(2) == 0 { ls_ - s } else { s - ls_ }).rem_euclid(12) + 1;
            if n == 1 { 12.0 } else if n == 7 { 10.0 } else { n as f64 }
        })
        .collect();
    let sub = move |_i: usize, sign: i64| KENDRA_ORDER.iter().map(|k| m12(k * d + sign)).collect();
    periods(clock, &ls, &ys, 0.0, Some(&sub), None)
}

pub fn varnada_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let hl = dc.hora_lagna_sign.ok_or_else(|| Error::Internal("TypeError: no hora lagna".into()))?;
    let vs = dc.varnada_sign.ok_or_else(|| Error::Internal("TypeError: no varnada lagna".into()))?;
    let seed = S::stronger_sign(sg[0], hl, &sg, &lons, 'A');
    let d = parity_dir(seed);
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i * d)).collect();
    let ys: Vec<f64> = ls.iter().map(|s| m12(s - vs) as f64).collect();
    let (l, y) = twice(&ls, &ys);
    let sub = |_i: usize, s: i64| (0..12).map(|j| m12(s + j * parity_dir(s))).collect();
    periods(clock, &l, &y, 0.0, Some(&sub), None)
}

pub fn patyayini_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let deg: Vec<f64> = dc.jc.lons[..8].iter().map(|&x| py::rem(x, 30.0)).collect();
    let mut order: Vec<i64> = (0..8).collect();
    order.sort_by(|&a, &b| deg[a as usize].partial_cmp(&deg[b as usize]).unwrap_or(std::cmp::Ordering::Equal));
    let mut inc = vec![deg[order[0] as usize]];
    inc.extend((1..8).map(|i| deg[order[i] as usize] - deg[order[i - 1] as usize]));
    let total = py::sum(inc.iter().copied());
    let ys: Vec<f64> = inc.iter().map(|x| x * 120.0 / total).collect();
    let mut by = vec![0.0; 10];
    for (&p, &y) in order.iter().zip(&ys) {
        by[p as usize] = y;
    }
    let mut lords = order.clone();
    lords.push(order[0]);
    let mut years = ys.clone();
    years.push(ys[0]);
    let sub = |i: usize, _p: i64| (0..8).map(|j| order[(i + j) % 8]).collect();
    periods(clock, &lords, &years, 0.0, Some(&sub), Some((&by, py::sum(ys.iter().copied()))))
}

/// Kaala dasa's unit (BPHS 46.44-49): the years of the Sun's period from the part of the day / night / twilight passed.
fn kaala_unit(dc: &DasaChart) -> f64 {
    let (g, dl, nl) = (dc.day_f("janma_ghatis"), dc.day_f("day_ghatis"), dc.day_f("night_ghatis"));
    let a = g - dl;
    let x = if g < dl / 6.0 {
        (nl + dl) * (nl / 6.0 + g)
    } else if g < dl * 5.0 / 6.0 {
        (g - dl / 6.0) * dl
    } else if g < nl / 6.0 + dl {
        (nl + dl) * (g - dl * 5.0 / 6.0)
    } else if a < nl * 5.0 / 6.0 {
        (a - nl / 6.0) * nl
    } else {
        (nl + dl) * (a - nl * 5.0 / 6.0)
    };
    x / 225.0
}

pub fn kaala_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let u = kaala_unit(dc);
    let mut ys: Vec<f64> = (1..10).map(|n| n as f64 * u).collect();
    ys.extend((1..10).map(|n| n as f64 * (8.0 / 3.0 - u)));
    let lords: Vec<i64> = (1..10).chain(1..10).collect();
    let mut out = periods(clock, &lords, &ys, 0.0, None, None)?;
    let mut t = 0.0;
    for md in &mut out {
        let mut a = t;
        let mut ads = Vec::new();
        for (&lord, &y) in lords.iter().zip(&ys) {
            let ay = md.years * y / 120.0;
            ads.push(Period::new(lord, clock.date(a)?, clock.date(a + ay)?, ay, a));
            a += ay;
        }
        md.antardasas = Some(ads);
        t += md.years;
    }
    Ok(out)
}

pub fn chakra_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let sg = dc.jc.signs[0];
    let (g, dl, nl) = (dc.day_f("janma_ghatis"), dc.day_f("day_ghatis"), dc.day_f("night_ghatis"));
    let mut kind = 2;
    if dl / 6.0 <= g {
        if g < dl * 5.0 / 6.0 {
            kind = 0;
        } else if nl / 6.0 + dl <= g && g - dl < nl * 5.0 / 6.0 {
            kind = 1;
        }
    }
    let start = move |s: i64| match kind {
        0 => sg[S::SIGN_LORDS[s as usize]],
        1 => s,
        _ => m12(s + 1),
    };
    let seed = start(sg[0]);
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i)).collect();
    periods(clock, &ls, &[10.0; 12], 0.0, Some(&forward_from(start)), None)
}

pub fn rasi_bhukta_vimsottari_dasa(dc: &DasaChart, clock: &Clock, progress: i64) -> Result<Vec<Period>> {
    let moon = dc.moon();
    let k = ((moon / NAK) as i64 + progress).rem_euclid(9);
    let (ls, ys) = cycle(&VIMSOTTARI_LORDS, &VIMSOTTARI_YEARS, k, 9, false);
    let sg = dc.jc.signs[0];
    let sub = |_i: usize, p: i64| (0..12).map(|j| m12(sg[p as usize] + j)).collect();
    periods(clock, &ls, &ys, -py::rem(moon, NAK) / NAK * ys[0], Some(&sub), None)
}

pub fn kendradi(seed: i64, forward: bool) -> Vec<i64> {
    KENDRA_ORDER.iter().map(|k| m12(if forward { seed + k } else { seed - k })).collect()
}

pub fn lagnamsaka_dasa(dc: &DasaChart, clock: &Clock, varga: i64) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = S::stronger_of_7th(signs(dc, varga)?[0], &sg, &lons);
    narayana_like(clock, sg, lons, &narayana_order(seed, &sg, &lons))
}

pub fn padanaathaamsa_dasa(dc: &DasaChart, clock: &Clock, varga: i64) -> Result<Vec<Period>> {
    let (sg, lons) = (signs(dc, varga)?, dc.jc.lons);
    let al = S::bhava_arudhas(&dc.jc.signs[0], &dc.jc.lons, true, true)[0];
    let seed = S::stronger_of_7th(sg[S::SIGN_LORDS[al as usize]], &sg, &lons);
    narayana_like(clock, sg, lons, &narayana_order(seed, &sg, &lons))
}

pub fn lagna_kendradi_rasi_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = S::stronger_of_7th(sg[0], &sg, &lons);
    let d = direction(parity_dir(seed), S::direction_override(seed, &sg, &lons));
    let ls: Vec<i64> = KENDRA_ORDER.iter().map(|k| m12(k * d + seed)).collect();
    narayana_like(clock, sg, lons, &ls)
}

pub fn ak_kendradi_rasi_dasa(dc: &DasaChart, clock: &Clock, seed: Option<i64>) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = S::stronger_of_7th(seed.unwrap_or_else(|| sg[dc.jc.atmakaraka()]), &sg, &lons);
    let ls = kendradi(seed, true);
    let ls: Vec<i64> = [0, 4, 8].iter().flat_map(|&g| S::sort_signs(&ls[g..g + 4], &sg, &lons, 'B')).collect();
    narayana_like(clock, sg, lons, &ls)
}

pub fn trikona_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = S::stronger_sign(S::stronger_sign(sg[0], m12(sg[0] + 4), &sg, &lons, 'A'), m12(sg[0] + 8), &sg, &lons, 'A');
    let d = parity_dir(seed);
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i * d)).collect();
    periods(clock, &ls, &narayana_years(&ls, &sg), 0.0, Some(&steps_sub(sg, lons)), None)
}

pub fn yogardha_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = S::stronger_of_7th(sg[0], &sg, &lons);
    let d = direction(parity_dir(seed), S::direction_override(seed, &sg, &lons));
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i * d)).collect();
    let ys: Vec<f64> = ls.iter().zip(narayana_years(&ls, &sg)).map(|(s, y)| (y + 7.0 + s.rem_euclid(3) as f64) * 0.5).collect();
    let (l, y) = twice(&ls, &ys);
    periods(clock, &l, &y, 0.0, Some(&from_lord_of_stronger(sg, lons, true)), None)
}

pub fn paryaya_dasa(dc: &DasaChart, clock: &Clock, varga: i64) -> Result<Vec<Period>> {
    let (sg, lons) = (signs(dc, varga)?, dc.jc.lons);
    let n = *super::py_index(&VARGA_NUMBER, varga).ok_or_else(|| Error::Value("list index out of range".into()))?;
    let seed = m12(n + 11 + sg[0]);
    let (gap, steps): (i64, [i64; 12]) = match seed.rem_euclid(3) {
        0 => (3, [0, 3, 6, 9, 1, 4, 7, 10, 2, 5, 8, 11]),
        1 => (6, [0, 6, 1, 7, 2, 8, 3, 9, 4, 10, 5, 11]),
        _ => (4, [0, 4, 8, 1, 5, 9, 2, 6, 10, 3, 7, 11]),
    };
    let mut best = seed;
    let mut k = gap;
    while k < 12 {
        best = S::stronger_sign(best, m12(seed + k), &sg, &lons, 'A');
        k += gap;
    }
    let d = direction(if best.div_euclid(3).rem_euclid(2) == 1 { -1 } else { 1 }, S::direction_override(best, &sg, &lons));
    let ls: Vec<i64> = steps.iter().map(|k| m12(k * d + best)).collect();
    narayana_like(clock, sg, lons, &ls)
}

/// The other two co-lord rules (PVR 15.5.1 in two orders): "C" and "D".
fn co_lord(a: usize, b: usize, sg: &Signs, lons: &[f64; 10], kind: char) -> usize {
    let (own_a, own_b) = (S::pair_sign(a), S::pair_sign(b));
    let (sa, sb) = (sg[a], sg[b]);
    if sa == own_a {
        if sb != own_b {
            return b;
        }
    } else if sb == own_b {
        return a;
    }
    let count = |s: i64| sg[1..10].iter().filter(|&&x| x == s).count();
    let (na, nb) = (count(sa), count(sb));
    if na != nb {
        return if na > nb { a } else { b };
    }
    if kind == 'C' {
        return if py::rem(lons[a], 30.0) < py::rem(lons[b], 30.0) { b } else { a };
    }
    if sa.rem_euclid(3) != sb.rem_euclid(3) {
        return if sa.rem_euclid(3) < sb.rem_euclid(3) { a } else { b };
    }
    if S::sign_count(sb, own_b, b) <= S::sign_count(sa, own_a, a) { a } else { b }
}

fn lord_of(sign: i64, sg: &Signs, lons: &[f64; 10], kind: char) -> usize {
    match sign {
        10 => co_lord(7, 8, sg, lons, kind),
        7 => co_lord(3, 9, sg, lons, kind),
        s => S::SIGN_LORDS[s as usize],
    }
}

pub fn chara_parasara_dasa(dc: &DasaChart, clock: &Clock, seed_point: usize, fractional: bool, exaltation_exception: bool) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = sg[seed_point];
    let d = if (seed + 8).div_euclid(3).rem_euclid(2) == 1 { -1 } else { 1 };
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i * d)).collect();
    let ys: Vec<f64> = ls
        .iter()
        .map(|&s| {
            let lord = lord_of(s, &sg, &lons, 'D');
            let forward = s.div_euclid(3).rem_euclid(2) == 0;
            if !fractional {
                let mut n = S::sign_count(sg[lord], s, lord);
                if !exaltation_exception {
                    n = (if forward { sg[lord] - s } else { s - sg[lord] }).rem_euclid(12);
                    if n == 0 {
                        n = 12;
                    }
                }
                return n as f64;
            }
            let x = s as f64 * 30.0 + py::rem(lons[seed_point], 30.0);
            let y = py::norm360(if forward { lons[lord] - x } else { x - lons[lord] }) / 30.0;
            if y != 0.0 { y } else { 12.0 }
        })
        .collect();
    let (l, y) = twice(&ls, &ys);
    periods(clock, &l, &y, 0.0, Some(&steps_sub(sg, lons)), None)
}

pub fn chara_knrao_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let seed = sg[0];
    let dir = |s: i64| if (s + 8).div_euclid(3).rem_euclid(2) == 1 { -1 } else { 1 };
    let d = dir(seed);
    let ls: Vec<i64> = (0..12).map(|i| m12(seed + i * d)).collect();
    let ys: Vec<f64> = ls
        .iter()
        .map(|&s| {
            let ls_ = sg[lord_of(s, &sg, &lons, 'C')];
            let n = (if s.div_euclid(3).rem_euclid(2) == 0 { ls_ - s } else { s - ls_ }).rem_euclid(12);
            if n == 0 { 12.0 } else { n as f64 }
        })
        .collect();
    let sub = |_i: usize, s: i64| (0..12).map(|j| m12(s + dir(s) * (j + 1))).collect();
    periods(clock, &ls, &ys, 0.0, Some(&sub), None)
}

pub fn chara_rangacharya_dasa(dc: &DasaChart, clock: &Clock) -> Result<Vec<Period>> {
    let sg = dc.jc.signs[0];
    let seed = sg[0];
    let d = parity_dir(seed);
    let ls: Vec<i64> = RANGACHARYA_STEPS[seed.rem_euclid(3) as usize].iter().map(|k| m12(k * d + seed)).collect();
    let ys: Vec<f64> = ls
        .iter()
        .map(|&s| {
            let ls_ = sg[S::SIGN_LORDS[s as usize]];
            if ls_ == s {
                return 12.0;
            }
            let mut n = (if ls_.rem_euclid(2) == 0 { s - ls_ } else { ls_ - s }).rem_euclid(12);
            if n == 0 {
                n = 12;
            }
            (n + 1) as f64
        })
        .collect();
    let (l, y) = twice(&ls, &ys);
    let sub = |_i: usize, s: i64| RANGACHARYA_STEPS[s.rem_euclid(3) as usize].iter().map(|k| m12(k * parity_dir(s) + s)).collect();
    periods(clock, &l, &y, 0.0, Some(&sub), None)
}

pub fn drig_dasa(dc: &DasaChart, clock: &Clock, parasara: bool) -> Result<Vec<Period>> {
    let (sg, lons) = (dc.jc.signs[0], dc.jc.lons);
    let aspects = |start: i64| -> Vec<i64> {
        let step = match start.rem_euclid(3) {
            0 => -1,
            1 => {
                if parasara { 1 } else { -1 }
            }
            _ => parity_dir(start),
        };
        let mut out = vec![start];
        let mut s = start;
        for _ in 0..11 {
            s = m12(s + step);
            if s != start && S::rasi_drishti(s, start) {
                out.push(s);
            }
        }
        out
    };
    if parasara {
        let ls: Vec<i64> = [8, 9, 10].iter().flat_map(|k| aspects(m12(sg[0] + k))).collect();
        return periods(clock, &ls, &seven_eight_nine(&ls), 0.0, Some(&steps_sub(sg, lons)), None);
    }
    let ks: [i64; 3] = if sg[0].rem_euclid(3) == 2 { [8, 7, 6] } else { [8, 9, 10] };
    let ls: Vec<i64> = ks.iter().flat_map(|k| aspects(m12(sg[0] + k))).collect();
    let ys: Vec<f64> = ls
        .iter()
        .map(|&s| {
            let lord = lord_of(s, &sg, &lons, 'D');
            S::sign_count(sg[lord], s, lord) as f64
        })
        .collect();
    let (l, y) = twice(&ls, &ys);
    periods(clock, &l, &y, 0.0, Some(&from_lord_of_stronger(sg, lons, true)), None)
}
