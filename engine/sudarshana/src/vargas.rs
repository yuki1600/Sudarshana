//! Divisional charts with every scheme of Settings > Divisional charts: D-2 .. D-144, the custom D-n, D-n of D-m, the
//! varga longitudes, the bhava chart, the D-150 nadiamsa and the amsa rulers. A port of core_logic/varga_charts.py
//! (docs/SOURCES.md section 3: BPHS 6.5-41 for the Parasari divisions, PVR 6.2 for D-5, D-6, D-8, D-11, Deva Keralam
//! for D-150). Parts are counted by truncating toward zero with the Python's own float constants, so a point on a
//! boundary falls where it does there.

use crate::error::{Error, Result};
use crate::py;
pub use crate::vargas_tables::*;

/// The varga order of the chart tables (Key Info's 23 charts).
pub const DIVISIONS: [i64; 23] = [1, 9, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144];
/// The multipliers of the varga indices.
pub const MULTIPLIER: [i64; 29] = [1, 9, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144, 90, 150, 2, 30, 1, 9];

/// The scheme of each division and the switches of `varga_longitude` (VargaOptions; the defaults are the ini's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VargaOptions {
    pub d2: i64,
    pub d3: i64,
    pub d4: i64,
    pub d5: i64,
    pub d7: i64,
    pub d8: i64,
    pub d9: i64,
    pub d10: i64,
    pub d11: i64,
    pub d12: i64,
    pub d16: i64,
    pub d20: i64,
    pub d24: i64,
    pub d27: i64,
    pub d30: i64,
    pub d60: i64,
    pub d81: i64,
    pub d108: i64,
    pub d150: i64,
    pub ardha_nadi_ruler: i64,
    pub mirror_reversed_longitudes: bool,
    pub equal_d30_longitudes: bool,
}

impl Default for VargaOptions {
    fn default() -> Self {
        VargaOptions {
            d2: 6, d3: 0, d4: 0, d5: 0, d7: 0, d8: 0, d9: 0, d10: 0, d11: 0, d12: 0, d16: 0, d20: 0, d24: 1, d27: 0, d30: 0, d60: 0,
            d81: 0, d108: 1, d150: 1, ardha_nadi_ruler: 1, mirror_reversed_longitudes: true, equal_d30_longitudes: true,
        }
    }
}

impl VargaOptions {
    /// The scheme of division `n`.
    pub fn scheme(&self, n: i64) -> i64 {
        match n {
            2 => self.d2, 3 => self.d3, 4 => self.d4, 5 => self.d5, 7 => self.d7, 8 => self.d8, 9 => self.d9, 10 => self.d10,
            11 => self.d11, 12 => self.d12, 16 => self.d16, 20 => self.d20, 24 => self.d24, 27 => self.d27, 30 => self.d30,
            60 => self.d60, 81 => self.d81, 108 => self.d108, 150 => self.d150, _ => 0,
        }
    }
}

/// Truncation toward zero (how the parts are counted).
fn t(x: f64) -> i64 {
    x as i64
}

fn m12(x: i64) -> i64 {
    x.rem_euclid(12)
}

/// The sign (trunc(lon / 30)) and the degrees in it.
pub fn sd(lon: f64) -> (i64, f64) {
    let s = t(lon / 30.0);
    (s, lon - s as f64 * 30.0)
}

const KALACHAKRA: [i64; 12] = [7, 6, 5, 3, 4, 2, 1, 0, 11, 10, 9, 8];
const START_9: [i64; 3] = [0, 8, 4];
const DIR: [i64; 2] = [1, -1];

fn odd(s: i64) -> usize {
    (s & 1) as usize
}

pub fn d9(lon: f64, mode: i64) -> i64 {
    let base = m12(t(lon * 0.3));
    if mode == 1 {
        return if t(lon * 0.025) & 1 != 0 { KALACHAKRA[base as usize] } else { base };
    }
    if mode == 2 || mode == 3 {
        let q = m12(t(lon * 0.03333333333333333));
        if mode == 2 {
            let k = t((lon - q as f64 * 30.0) * -0.3);
            return m12(m12(START_9[(q % 3) as usize] + q) - k * DIR[(q % 2) as usize] + 108);
        }
        let part = t((lon - q as f64 * 30.0) * 0.3);
        let mut i = m12(START_9[(q % 3) as usize] + q);
        if DIR[(q % 2) as usize] == -1 {
            i = m12(i + 8);
        }
        return m12(DIR[(q % 2) as usize] * part + 108 + i);
    }
    base
}

const HORA_JAGANNATHA: [i64; 24] = [0, 1, 2, 3, 10, 11, 0, 1, 2, 3, 10, 11, 6, 7, 8, 9, 4, 5, 6, 7, 8, 9, 4, 5];
const HORA_OWNER: [i64; 24] = [0, 1, 2, 3, 3, 2, 1, 0, 8, 9, 9, 8, 7, 6, 5, 4, 4, 5, 6, 7, 11, 10, 10, 11];

fn hora_owner(sign: i64, flag: bool, plain: bool) -> i64 {
    let v = HORA_OWNER[(sign + i64::from(flag) * 12) as usize];
    if !plain && (sign == 3 || sign == 4) {
        return sign; // Cancer and Leo give their own sign
    }
    v
}

fn cn_le(lon: f64) -> i64 {
    if t((lon * 0.06666666666666667 + 1.0) * 0.5) & 1 != 0 { 3 } else { 4 }
}

pub fn d2(lon: f64, mode: i64) -> Result<i64> {
    let (s, deg) = sd(lon);
    let half = t(lon * 0.06666666666666667) & 1;
    let second = deg >= 15.0;
    let flag = ((s & 1) == 1) == second;
    Ok(match mode {
        0 => cn_le(lon),
        1 => HORA_JAGANNATHA[(s + (cn_le(lon) - 3) * 12) as usize],
        2 => m12(t(lon * 0.06666666666666667)),
        3 | 4 | 7 => m12(s + [0, 0, 0, 6, 2, 0, 0, 10][mode as usize] * half),
        5 => hora_owner(m12(s), flag, true),
        6 => {
            let q = t(lon * 0.03333333333333333);
            let x = if q & 1 != 0 { q as f64 * 30.0 + (30.0 - (lon - q as f64 * 30.0)) } else { lon };
            m12(t(x * 0.06666666666666667))
        }
        8 | 9 => hora_owner(if second { m12(s + 10) } else { s }, flag, mode == 9),
        10 | 11 => {
            let b = if s & 1 != 0 { m12(s + 11) } else { s };
            hora_owner(m12(b + if second { 7 } else { 2 }), flag, mode == 11)
        }
        _ => return Err(Error::Value(format!("{mode}"))),
    })
}

const D3_US: [i64; 12] = [0, 1, 2, 5, 4, 3, 6, 7, 8, 11, 10, 9];

pub fn d3(lon: f64, mode: i64) -> Result<i64> {
    let (s, deg) = sd(lon);
    let k = t(deg * -0.1);
    Ok(match mode {
        0 => m12(s + (1200 - k) * 4),
        1 => m12(t(lon * 0.1)),
        2 => {
            // Somanatha
            let v = (s.div_euclid(2) + 400) * 3 - k;
            if s % 2 == 0 { m12(v) } else { 11 - m12(v) }
        }
        3 => m12(m12((s & 3) * 9) + (1200 - k) * 4), // Jagannatha: from the movable sign of the element
        4 => D3_US[m12(t(lon * 0.1)) as usize],
        _ => return Err(Error::Value(format!("{mode}"))),
    })
}

pub fn d4(lon: f64, mode: i64) -> i64 {
    let (s, deg) = sd(lon);
    if mode == 1 {
        return m12(t(lon * 0.13333333333333333));
    }
    m12(s + [0, 3, 6, 9][t(deg * 0.13333333333333333).min(3) as usize])
}

/// D-5 / D-30 parts: odd signs Ar Aq Sg Ge Li, even signs (degrees counted from the end) Sc Cp Pi Vi Ta.
fn unequal(s: i64, deg: f64, bounds: [f64; 4]) -> i64 {
    let x = if s & 1 != 0 { 30.0 - deg } else { deg };
    let i = if x < bounds[0] {
        3
    } else if x <= bounds[1] {
        7
    } else if x <= bounds[2] {
        5
    } else if x <= bounds[3] {
        4
    } else {
        6
    };
    // {3: 0, 7: 10, 5: 8, 4: 2, 6: 6} odd, {3: 7, 7: 9, 5: 11, 4: 5, 6: 1} even
    match (s & 1 != 0, i) {
        (false, 3) => 0,
        (false, 7) => 10,
        (false, 5) => 8,
        (false, 4) => 2,
        (false, _) => 6,
        (true, 3) => 7,
        (true, 7) => 9,
        (true, 5) => 11,
        (true, 4) => 5,
        (true, _) => 1,
    }
}

pub fn d5(lon: f64, mode: i64) -> i64 {
    if mode == 1 {
        return m12(t(lon * 0.16666666666666666));
    }
    let (s, deg) = sd(lon);
    unequal(s, deg, [6.0, 12.0, 18.0, 24.0])
}

pub fn d6(lon: f64) -> i64 {
    m12(t(lon * 0.2))
}

pub fn d7(lon: f64, mode: i64) -> i64 {
    let (s, deg) = sd(lon);
    let part = t(deg * 0.23333333333333334);
    match mode {
        1 => m12(DIR[odd(s)] * part + [0, 6][odd(s)] + s + 12),
        2 => m12(DIR[odd(s)] * part + s + 12),
        _ => m12(t(lon * 0.23333333333333334)),
    }
}

pub fn d8(lon: f64, mode: i64) -> i64 {
    if mode == 1 {
        let (s, deg) = sd(lon);
        return m12([0, 4, 8][s.rem_euclid(3) as usize] - t(deg * -0.26666666666666666));
    }
    m12(t(lon * 0.26666666666666666))
}

pub fn d10(lon: f64, mode: i64) -> Result<i64> {
    if mode == 1 {
        return Ok(m12(t(lon * 0.3333333333333333)));
    }
    let (s, deg) = sd(lon);
    let part = t(deg * 0.3333333333333333);
    if s & 1 == 0 {
        return Ok(m12(s + part));
    }
    let add = match mode {
        0 => part + 8,
        2 => 20 - part,
        3 => 17 - part,
        4 => 16 - part,
        _ => return Err(Error::Value(format!("{mode}"))),
    };
    Ok(m12(s + add))
}

pub fn d11(lon: f64, mode: i64) -> i64 {
    let (s, deg) = sd(lon);
    let part = t(deg * 0.36666666666666664);
    if mode == 1 { m12(s - part + 11) } else { m12(part - s + 24) }
}

fn from_start(lon: f64, scale: f64, n: i64, starts: &[i64], reverse: bool) -> i64 {
    let (s, deg) = sd(lon);
    let mut part = t(deg * scale);
    if reverse && s & 1 != 0 {
        part = n - 1 - part;
    }
    m12(starts[s.rem_euclid(starts.len() as i64) as usize] + part)
}

pub fn d12(lon: f64, mode: i64) -> i64 {
    let (s, deg) = sd(lon);
    let mut part = t(deg * 0.4);
    if mode == 1 && s & 1 != 0 {
        part = 11 - part;
    }
    m12(s + part)
}

pub fn d16(lon: f64, mode: i64) -> i64 {
    from_start(lon, 0.5333333333333333, 16, &[0, 4, 8], mode == 1)
}

pub fn d20(lon: f64, mode: i64) -> i64 {
    from_start(lon, 0.6666666666666666, 20, &[0, 8, 4], mode == 1)
}

pub fn d24(lon: f64, mode: i64) -> i64 {
    let (s, deg) = sd(lon);
    let part = t(deg * 0.8);
    match mode {
        1 => m12([4, 3][odd(s)] + part + 24),
        2 => m12(part + 28),
        _ => m12([4, 3][odd(s)] + DIR[odd(s)] * part + 24),
    }
}

pub fn d27(lon: f64, mode: i64) -> i64 {
    from_start(lon, 0.9, 27, &[0, 3, 6, 9], mode == 1)
}

pub fn d30(lon: f64, mode: i64) -> i64 {
    if mode == 1 {
        return m12(t(lon));
    }
    let (s, deg) = sd(lon);
    if mode == 2 {
        return m12(s + t(deg));
    }
    unequal(s, deg, [5.0, 10.0, 18.0, 25.0])
}

pub fn d40(lon: f64) -> i64 {
    let (s, deg) = sd(lon);
    m12([0, 6][odd(s)] - t(deg * -1.3333333333333333))
}

pub fn d45(lon: f64) -> i64 {
    let (s, deg) = sd(lon);
    m12([0, 4, 8][s.rem_euclid(3) as usize] - t(deg * -1.5))
}

pub fn d60(lon: f64, mode: i64) -> i64 {
    let (s, deg) = sd(lon);
    let mut part = t(deg + deg);
    if (mode == 1 || mode == 2) && s & 1 != 0 {
        part = 59 - part;
    }
    m12(if mode == 2 || mode == 3 { part } else { part + s })
}

pub fn d81(lon: f64, mode: i64) -> i64 {
    let n9 = t(lon * 0.3);
    let mut s9 = m12(n9);
    let mut f = (lon - n9 as f64 * 3.333333333333333) * 9.0;
    if mode == 1 && t(lon * 0.025) & 1 != 0 {
        f = 30.0 - f;
        s9 = KALACHAKRA[s9 as usize];
    }
    let x = s9 as f64 * 30.0 + f;
    let mut s81 = m12(t(x * 0.3));
    if mode == 1 && t(x * 0.025) & 1 != 0 {
        s81 = KALACHAKRA[s81 as usize];
    }
    s81
}

pub fn d108(lon: f64, mode: i64, d9_sign: Option<i64>) -> i64 {
    let (s, deg) = sd(lon);
    let base = if mode == 1 { d9_sign.unwrap_or_else(|| d9(lon, 0)) } else { s };
    m12(base - t(deg * -3.6))
}

pub fn d144(lon: f64, d12_sign: Option<i64>) -> i64 {
    let (_s, deg) = sd(lon);
    m12(d12_sign.unwrap_or_else(|| d12(lon, 0)) - t(deg * -4.8))
}

/// The sign of a rasi longitude in one division with the schemes of `opt`.
pub fn varga_sign(lon: f64, division: i64, opt: &VargaOptions) -> Result<i64> {
    Ok(match division {
        1 => sd(lon).0,
        108 => d108(lon, opt.d108, Some(d9(lon, opt.d9))),
        144 => d144(lon, Some(d12(lon, opt.d12))),
        6 => d6(lon),
        40 => d40(lon),
        45 => d45(lon),
        2 => d2(lon, opt.d2)?,
        3 => d3(lon, opt.d3)?,
        4 => d4(lon, opt.d4),
        5 => d5(lon, opt.d5),
        7 => d7(lon, opt.d7),
        8 => d8(lon, opt.d8),
        9 => d9(lon, opt.d9),
        10 => d10(lon, opt.d10)?,
        11 => d11(lon, opt.d11),
        12 => d12(lon, opt.d12),
        16 => d16(lon, opt.d16),
        20 => d20(lon, opt.d20),
        24 => d24(lon, opt.d24),
        27 => d27(lon, opt.d27),
        30 => d30(lon, opt.d30),
        60 => d60(lon, opt.d60),
        81 => d81(lon, opt.d81),
        _ => return Err(Error::Value(format!("{division}"))),
    })
}

/// Signs in all 23 divisions, in DIVISIONS order.
pub fn varga_signs(lon: f64, opt: &VargaOptions) -> Result<Vec<(i64, i64)>> {
    DIVISIONS.iter().map(|&d| Ok((d, varga_sign(lon, d, opt)?))).collect()
}

const CUSTOM_PERIOD: [i64; 10] = [1, 2, 2, 2, 2, 2, 3, 3, 4, 4];
const CUSTOM_START: [[i64; 4]; 10] = [[0, 0, 0, 0], [0, 6, 0, 0], [0, 8, 0, 0], [0, 4, 0, 0], [0, 10, 0, 0], [0, 2, 0, 0], [0, 4, 8, 0],
                                      [0, 8, 4, 0], [0, 3, 6, 9], [0, 9, 6, 3]];

/// The custom D-n: `n` parts per sign, cyclic or counted from Aries / the sign plus the start table `start`, parts counted
/// from the end in even signs with `reverse_even`.
pub fn custom_varga(lon: f64, n: i64, cyclic: bool, from_sign: bool, reverse_even: bool, start: i64) -> i64 {
    if cyclic {
        return m12(t(n as f64 * lon * 0.03333333333333333));
    }
    let (s, _) = sd(lon);
    let mut part = t((lon - s as f64 * 30.0) * n as f64 * 0.03333333333333333);
    if reverse_even && s & 1 != 0 {
        part = n - part - 1;
    }
    let st = start as usize;
    m12(part + CUSTOM_START[st][s.rem_euclid(CUSTOM_PERIOD[st]) as usize] + if from_sign { s } else { 0 })
}

/// Whether the chosen scheme counts even signs backwards.
fn reversing(division: i64, opt: &VargaOptions) -> bool {
    match division {
        9 => opt.d9 == 2 || opt.d9 == 3,
        2 => opt.d2 == 6,
        3 => opt.d3 == 2 || opt.d3 == 4,
        10 => (2..=4).contains(&opt.d10),
        24 => opt.d24 == 0,
        7 => opt.d7 == 1 || opt.d7 == 2,
        16 => opt.d16 == 1,
        12 => opt.d12 == 1,
        20 => opt.d20 == 1,
        27 => opt.d27 == 1,
        60 => opt.d60 == 1 || opt.d60 == 2,
        11 => opt.d11 == 1,
        _ => false,
    }
}

/// Degrees in a sign mapped onto 0..30 of their unequal trimsamsa part (BPHS 6.27-28's 5, 5, 8, 7, 5 degrees).
pub fn d30_unequal_longitude(deg: f64, even_sign: bool) -> f64 {
    let mut x = if even_sign { 30.0 - deg } else { deg };
    let w;
    if x < 5.0 {
        w = 5.0;
    } else if x < 10.0 {
        x -= 5.0;
        w = 5.0;
    } else if x < 18.0 {
        x -= 10.0;
        w = 8.0;
    } else if x < 25.0 {
        x -= 18.0;
        w = 7.0;
    } else {
        x -= 25.0;
        w = 5.0;
    }
    if even_sign {
        x = w - x;
    }
    x * 30.0 / w
}

/// The longitude of a point in a divisional chart (a convention, docs/SOURCES.md section 3): its varga sign plus the
/// degrees of `lon x n` in their sign (mirrored in even rasi signs for the reversing schemes).
pub fn varga_longitude(lon: f64, division: i64, opt: &VargaOptions) -> Result<f64> {
    let (s, deg) = sd(lon);
    let k = DIVISIONS.iter().position(|&d| d == division).ok_or_else(|| Error::Value(format!("{division} is not in list")))?;
    let mut x = MULTIPLIER[k] as f64 * lon;
    if !opt.equal_d30_longitudes && division == 30 {
        x = d30_unequal_longitude(deg, s & 1 != 0);
    }
    if opt.mirror_reversed_longitudes && s & 1 != 0 && reversing(division, opt) {
        let q = t(x * 0.03333333333333333);
        x = q as f64 * 30.0 + (30.0 - (x - q as f64 * 30.0));
    }
    Ok(varga_sign(lon, division, opt)? as f64 * 30.0 + py::rem(x, 30.0))
}

/// D-n of D-m: division `n` applied to the longitude in the D-m chart.
pub fn sub_varga(lon: f64, m: i64, n: i64, opt: &VargaOptions) -> Result<i64> {
    let x = varga_longitude(lon, m, opt)?;
    if n == 1 { Ok(t(x / 30.0)) } else { varga_sign(x, n, opt) }
}

/// (nadiamsa part 0..149, half-part 0..299, nadi index 0..8) of a longitude (Deva Keralam: forward in movable, backward in
/// fixed signs).
pub fn d150(lon: f64, opt: &VargaOptions) -> (i64, i64, i64) {
    let (s, deg) = sd(lon);
    let (part, half);
    if opt.d150 == 0 {
        part = t(deg * 5.0);
        half = part * 2 + i64::from(deg - part as f64 * 0.2 >= 0.1);
    } else {
        // past 29.5 deg the word after the table is read, which leaves part 149 and its first half
        let c = (1..150).find(|&i| deg < D150_BOUNDS[i] as f64 * 0.001984126984126984).unwrap_or(150);
        part = c as i64 - 1;
        if c == 150 {
            half = 298;
        } else {
            let lo = D150_BOUNDS[c - 1] as f64 * 0.001984126984126984;
            half = part * 2 + i64::from((D150_BOUNDS[c] - D150_BOUNDS[c - 1]) as f64 * 0.001984126984126984 * 0.5 <= deg - lo);
        }
    }
    (part, half, nadi_index(s, half, opt.ardha_nadi_ruler))
}

fn nadi_index(sign: i64, half: i64, mode: i64) -> i64 {
    let r = sign.rem_euclid(3);
    match mode {
        0 => ([0, 3, 6][r as usize] + half).rem_euclid(9),
        1 => ([0, 6, 3][r as usize] + half).rem_euclid(9),
        _ if r == 1 => (299 - half).rem_euclid(9),
        _ if r == 2 => if half > 149 { (half - 150).rem_euclid(9) } else { (half + 150).rem_euclid(9) },
        _ => half.rem_euclid(9),
    }
}

/// The bhava (chalit) sign of a point in a varga chart: its varga sign moved by one when it is on the other side of the
/// reference point's degree. Longitudes are `varga_longitude` values.
pub fn bhava_chart_sign(point: f64, reference: f64, ref_is_node: bool, lagna_in_middle: bool, nodes_reversed: bool) -> i64 {
    let s = m12(t(point / 30.0));
    let (deg, r) = (py::rem(point, 30.0), py::rem(reference, 30.0));
    if lagna_in_middle {
        if r < 15.0 {
            return if r + 15.0 <= deg { m12(s + 1) } else { s };
        }
        return if r - 15.0 > deg { m12(s + 11) } else { s };
    }
    if nodes_reversed && ref_is_node {
        return if deg > r { m12(s + 1) } else { s };
    }
    if deg < r { m12(s + 11) } else { s }
}

/// (part, ruler index, ruler) of a longitude in the varga with the varga index `varga` (1 D-9, 2 D-2 .. 19 D-60,
/// 25 D-150).
pub fn amsa_ruler(lon: f64, varga: usize, opt: &VargaOptions, d150_names: i64) -> (i64, i64, &'static str) {
    let (s, deg) = sd(lon);
    let mut part = t(MULTIPLIER[varga] as f64 * deg * 0.03333333333333333);
    let mut idx;
    if varga == 16 {
        // D-30 by the unequal parts
        let bounds = if s & 1 != 0 { [25.0, 20.0, 12.0, 5.0] } else { [25.0, 18.0, 10.0, 5.0] };
        let k = bounds.iter().position(|&b| deg >= b).unwrap_or(4) as i64;
        idx = if s & 1 != 0 { k } else { 4 - k };
    } else if varga == 25 {
        part = d150(lon, opt).0.rem_euclid(150);
        idx = match s.rem_euclid(3) {
            0 => part,
            1 => 149 - part,
            _ => if part < 75 { part + 75 } else { part - 75 },
        };
    } else {
        idx = part;
        if ![1, 3, 4, 11, 13, 15, 17].contains(&varga) && s & 1 != 0 {
            idx = MULTIPLIER[varga] - part - 1;
        }
        if [1, 3, 18].contains(&varga) {
            idx += s.rem_euclid(3);
        }
    }
    idx = idx.rem_euclid(AMSA_COUNT[varga]);
    let name = if varga == 25 {
        if d150_names == 1 { AMSA_D150_0[idx as usize] } else { AMSA_D150_1[idx as usize] }
    } else if varga == 13 && s & 1 != 0 {
        AMSA_D20_EVEN[idx as usize]
    } else {
        amsa_names(varga).map_or("", |n| n[idx as usize])
    };
    (part, idx, name)
}
