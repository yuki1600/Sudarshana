//! The Jaimini strength rules (core_logic/sign_strength.py; docs/SOURCES.md section 7): rasi drishti (BPHS 8.1-5), the
//! stronger co-lord of Scorpio and Aquarius (PVR 15.5.1; the co-lordship BPHS 47.34-39), the stronger sign (PVR 15.5.2),
//! and the arudhas of the houses and grahas (BPHS 29). Points are indexed as in the chart: 0 Lagna, 1 Sun .. 7 Saturn,
//! 8 Rahu, 9 Ketu; `signs` holds their signs in the divisional chart, `rasi_lons` their rasi longitudes.
//!
//! The Python keeps the exaltation tables as module lists that a request's settings change (NodalExaltationParasara, an
//! Ayur Narayana dasa's nodes) and the rasi dasas' typed strengths in a context variable. Here they are per thread, set
//! at the start of each request (`set_nodal_exaltation`, as the server's `apply_process_wide`) and read by every
//! engine: the same results, and no request can see another's.

use std::cell::RefCell;

use crate::py;

pub const SIGN_LORDS: [usize; 12] = [3, 6, 4, 2, 1, 4, 6, 3, 5, 7, 7, 5];
const LORDS_13: [usize; 13] = [3, 6, 4, 2, 1, 4, 6, 3, 5, 7, 7, 5, 0]; // Sudasa can pass "sign 12": the next table's first entry

/// The tables a request's settings change.
#[derive(Clone, Debug, PartialEq)]
pub struct Tables {
    pub exaltation: [i64; 10],
    pub debilitation: [i64; 10],
    pub moolatrikona: [i64; 10],
}

impl Default for Tables {
    fn default() -> Self {
        Tables {
            exaltation: [12, 0, 1, 9, 5, 3, 11, 6, 2, 8],
            debilitation: [12, 6, 7, 3, 11, 9, 5, 0, 8, 2],
            moolatrikona: [12, 4, 1, 0, 5, 8, 6, 10, 5, 11],
        }
    }
}

/// What the rasi dasas' Options type over the strengths (sign_strength `_TYPED`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Typed {
    pub aq: Option<usize>,
    pub sc: Option<usize>,
    pub start: Option<i64>,
    pub start_exception: Option<i64>,
    pub stronger: Option<[Option<i64>; 6]>,
    pub exception: Option<[Option<i64>; 6]>,
}

thread_local! {
    static TABLES: RefCell<Tables> = RefCell::new(Tables::default());
    static TYPED: RefCell<Option<Typed>> = const { RefCell::new(None) };
}

pub fn exaltation(p: usize) -> i64 {
    TABLES.with(|t| t.borrow().exaltation[p])
}

pub fn debilitation(p: usize) -> i64 {
    TABLES.with(|t| t.borrow().debilitation[p])
}

pub fn moolatrikona(p: usize) -> i64 {
    TABLES.with(|t| t.borrow().moolatrikona[p])
}

pub fn tables() -> Tables {
    TABLES.with(|t| t.borrow().clone())
}

/// NodalExaltationParasara: Rahu / Ketu exalted in Taurus / Scorpio (debilitated in Scorpio / Taurus) instead of Gemini /
/// Sagittarius.
pub fn set_nodal_exaltation(parasara: bool) {
    TABLES.with(|t| {
        let mut t = t.borrow_mut();
        let (e, d) = if parasara { ((1, 7), (7, 1)) } else { ((2, 8), (8, 2)) };
        t.exaltation[8] = e.0;
        t.exaltation[9] = e.1;
        t.debilitation[8] = d.0;
        t.debilitation[9] = d.1;
    });
}

/// Change the nodes' rows for the rest of the request (an Ayur Narayana dasa's Rahu Ta / Sc, Ketu Le / Aq).
pub fn set_node_rows(exalt: (i64, i64), debil: (i64, i64)) {
    TABLES.with(|t| {
        let mut t = t.borrow_mut();
        t.exaltation[8] = exalt.0;
        t.exaltation[9] = exalt.1;
        t.debilitation[8] = debil.0;
        t.debilitation[9] = debil.1;
    });
}

/// Runs `f` with the rasi dasas' typed strengths in force (sign_strength `typed_strengths`).
pub fn with_typed<T>(typed: Option<Typed>, f: impl FnOnce() -> T) -> T {
    let before = TYPED.with(|t| t.replace(typed));
    let out = f();
    TYPED.with(|t| *t.borrow_mut() = before);
    out
}

fn typed() -> Option<Typed> {
    TYPED.with(|t| t.borrow().clone())
}

pub fn typed_start() -> Option<i64> {
    typed().and_then(|t| t.start)
}

/// The Aquarius / Scorpio co-lords: Saturn / Rahu own Aquarius, Mars / Ketu Scorpio.
pub fn pair_sign(p: usize) -> i64 {
    match p {
        7 | 8 => 10,
        _ => 7,
    }
}

/// Whether sign `a` aspects sign `b` by rasi drishti (movable <-> fixed but the adjacent one, dual <-> dual); a sign aspects
/// itself.
pub fn rasi_drishti(a: i64, b: i64) -> bool {
    if a == b {
        return true;
    }
    let (ma, mb) = (a.rem_euclid(3), b.rem_euclid(3));
    if ma == 2 {
        return mb == 2;
    }
    if (ma == 0 && mb == 1) || (ma == 1 && mb == 0) {
        return (a + 1).rem_euclid(12) != b && (b + 1).rem_euclid(12) != a;
    }
    false
}

/// PVR 15.5.2 rule 2: aspects on a sign from Mercury, Jupiter and its lord (for Scorpio / Aquarius the node co-lord when the
/// lord does not aspect).
fn aspect_score(sign: i64, signs: &[i64]) -> i64 {
    let score = i64::from(rasi_drishti(sign, signs[4])) + i64::from(rasi_drishti(sign, signs[5]));
    if rasi_drishti(sign, signs[LORDS_13[sign as usize]]) {
        return score + 1;
    }
    match sign {
        7 => score + i64::from(rasi_drishti(7, signs[9])),
        10 => score + i64::from(rasi_drishti(10, signs[8])),
        _ => score,
    }
}

fn count(signs: &[i64], s: i64) -> usize {
    signs[1..10].iter().filter(|&&x| x == s).count()
}

/// The shared head of the two co-lord rules: Some(winner) when decided before the last step.
fn co_lord_head(a: usize, b: usize, signs: &[i64]) -> Option<usize> {
    let (own_a, own_b) = (pair_sign(a), pair_sign(b));
    let (sa, sb) = (signs[a], signs[b]);
    if sa == own_a {
        if sb != own_b {
            return Some(b); // one co-lord in the sign: the other one rules it
        }
    } else if sb == own_b {
        return Some(a);
    }
    let (na, nb) = (count(signs, sa), count(signs, sb));
    if na != nb {
        return Some(if na > nb { a } else { b });
    }
    let (xa, xb) = (aspect_score(sa, signs), aspect_score(sb, signs));
    if xa != xb {
        return Some(if xa > xb { a } else { b });
    }
    let (ea, eb) = (exaltation(a) == sa, exaltation(b) == sb);
    if ea != eb {
        return Some(if ea { a } else { b });
    }
    let (da, db) = (debilitation(a) == sa, debilitation(b) == sb);
    if da != db {
        return Some(if da { b } else { a });
    }
    if sa.rem_euclid(3) != sb.rem_euclid(3) {
        return Some(if sa.rem_euclid(3) > sb.rem_euclid(3) { a } else { b }); // dual > fixed > movable
    }
    None
}

/// The stronger of the co-lords `a`, `b` ((7, 8) Aquarius, (3, 9) Scorpio).
pub fn stronger_co_lord(a: usize, b: usize, signs: &[i64], rasi_lons: &[f64]) -> usize {
    if let Some(w) = co_lord_head(a, b, signs) {
        return w;
    }
    let mut deg_a = py::rem(rasi_lons[a], 30.0);
    let mut deg_b = py::rem(rasi_lons[b], 30.0);
    if a == 8 || a == 9 {
        deg_a = 30.0 - deg_a;
    }
    if b == 8 || b == 9 {
        deg_b = 30.0 - deg_b;
    }
    if deg_a < deg_b { b } else { a }
}

/// Degrees of point `p` in its rasi sign, counted backwards for the nodes.
fn deg(p: usize, rasi_lons: &[f64]) -> f64 {
    let d = py::rem(rasi_lons[p], 30.0);
    if p == 8 || p == 9 { 30.0 - d } else { d }
}

/// The dasa years of a sign (PVR 18, Narayana dasa), for the co-lord step of `stronger_co_lord_dasa`.
pub fn sign_count(lord_sign: i64, own: i64, p: usize) -> i64 {
    let mut n = (if own.div_euclid(3) % 2 == 0 { lord_sign - own } else { own - lord_sign }).rem_euclid(12);
    if n == 0 {
        n = 12;
    }
    if exaltation(p) == lord_sign && n < 12 {
        n += 1;
    }
    if debilitation(p) == lord_sign && n > 0 {
        n -= 1;
    }
    n
}

/// The co-lord the rasi dasas use (PVR 15.5.1 with its rule 5a: on a tie, the one giving the longer dasa).
pub fn stronger_co_lord_dasa(a: usize, b: usize, signs: &[i64]) -> usize {
    if let Some(w) = co_lord_head(a, b, signs) {
        return w;
    }
    if sign_count(signs[a], pair_sign(a), a) < sign_count(signs[b], pair_sign(b), b) { b } else { a }
}

/// The lord of a sign for the rasi dasas: the natural lord, the Aquarius / Scorpio co-lord by `stronger_co_lord_dasa`.
pub fn dasa_sign_lord(sign: i64, signs: &[i64]) -> usize {
    if let Some(t) = typed() {
        let pick = if sign == 10 { t.aq } else if sign == 7 { t.sc } else { None };
        if let Some(l) = pick {
            return l;
        }
    }
    match sign {
        10 => stronger_co_lord_dasa(7, 8, signs),
        7 => stronger_co_lord_dasa(3, 9, signs),
        _ => LORDS_13[sign as usize],
    }
}

/// The stronger of signs `a` and `b` (`a` on a tie; PVR 15.5.2). A: more grahas, aspects, more exalted, fewer debilitated,
/// lord in a sign of the other parity, dual > fixed > movable, lord further in its sign. B moves the aspect rule after
/// debilitation.
pub fn stronger_sign(a: i64, b: i64, signs: &[i64], rasi_lons: &[f64], rule: char) -> i64 {
    let (na, nb) = (count(signs, a), count(signs, b));
    if na != nb {
        return if na > nb { a } else { b };
    }
    let aspects = |s: i64| aspect_score(s, signs);
    let exalted = |s: i64| (1..10).filter(|&p| signs[p] == s && exaltation(p) == s).count() as i64;
    let debilitated = |s: i64| -((1..10).filter(|&p| signs[p] == s && debilitation(p) == s).count() as i64);
    let order: [&dyn Fn(i64) -> i64; 3] = if rule == 'B' { [&exalted, &debilitated, &aspects] } else { [&aspects, &exalted, &debilitated] };
    for f in order {
        let (fa, fb) = (f(a), f(b));
        if fa != fb {
            return if fa > fb { a } else { b };
        }
    }
    let (la, lb) = (dasa_sign_lord(a, signs), dasa_sign_lord(b, signs));
    let (pa, pb) = (signs[la].rem_euclid(2) != a.rem_euclid(2), signs[lb].rem_euclid(2) != b.rem_euclid(2));
    if pa != pb {
        return if pb { b } else { a };
    }
    if a.rem_euclid(3) != b.rem_euclid(3) {
        return if a.rem_euclid(3) > b.rem_euclid(3) { a } else { b };
    }
    if deg(la, rasi_lons) < deg(lb, rasi_lons) { b } else { a }
}

/// The stronger of two grahas by dignity (PVR 15.5): exalted, not debilitated, moolatrikona, own sign, then further in its
/// sign (`p` on a tie).
pub fn stronger_by_dignity(p: usize, q: usize, signs: &[i64], rasi_lons: &[f64]) -> usize {
    let (sp, sq) = (signs[p], signs[q]);
    let t = tables();
    for (table, good) in [(&t.exaltation, true), (&t.debilitation, false), (&t.moolatrikona, true)] {
        let (ip, iq) = (table[p] == sp, table[q] == sq);
        if ip != iq {
            return if ip == good { p } else { q };
        }
    }
    let (op, oq) = (owns_sign(p, sp), owns_sign(q, sq));
    if op != oq {
        return if op { p } else { q };
    }
    if deg(p, rasi_lons) < deg(q, rasi_lons) { q } else { p }
}

/// The stronger (rule A) of a planet's two own signs (BPHS 29.6-7); the Sun, the Moon and the nodes have one.
pub fn stronger_own_sign(p: usize, signs: &[i64], rasi_lons: &[f64]) -> i64 {
    let a = [12, 4, 3, 0, 5, 8, 6, 10, 10, 7][p];
    let b = [12, 4, 3, 7, 2, 11, 1, 9, 10, 7][p];
    if a == b { a } else { stronger_sign(a, b, signs, rasi_lons, 'A') }
}

/// The sthira karaka pick of the Parasara chara karaka scheme (Moon / Mars and Sun / Venus); `p` on a tie.
pub fn stronger_for_sthira(p: usize, q: usize, signs: &[i64], rasi_lons: &[f64]) -> usize {
    let (sp, sq) = (signs[p], signs[q]);
    let (np, nq) = (count(signs, sp), count(signs, sq));
    if np != nq {
        return if np > nq { p } else { q };
    }
    stronger_by_dignity(p, q, signs, rasi_lons)
}

/// The natural lord (BPHS 4.6-24); Rahu co-owns Aquarius, Ketu Scorpio (BPHS 47.34-39).
pub fn owns_sign(p: usize, sign: i64) -> bool {
    (0..12).contains(&sign) && SIGN_LORDS[sign as usize] == p || (sign == 10 && p == 8) || (sign == 7 && p == 9)
}

/// Signs sorted strongest first (a stable insertion sort by `stronger_sign`).
pub fn sort_signs(items: &[i64], signs: &[i64], rasi_lons: &[f64], rule: char) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    for &s in items {
        let mut k = 0;
        while k < out.len() && stronger_sign(out[k], s, signs, rasi_lons, rule) != s {
            k += 1;
        }
        out.insert(k, s);
    }
    out
}

/// The grahas in `sign`, strongest first by `stronger_by_dignity`.
pub fn planets_in_sign(sign: i64, signs: &[i64], rasi_lons: &[f64]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for p in 1..10 {
        if signs[p] != sign {
            continue;
        }
        let mut k = 0;
        while k < out.len() && stronger_by_dignity(out[k], p, signs, rasi_lons) != p {
            k += 1;
        }
        out.insert(k, p);
    }
    out
}

/// The stronger of a sign and its 7th by rule A, as (s, s + 6) for s in Aries .. Virgo.
pub fn stronger_of_7th(sign: i64, signs: &[i64], rasi_lons: &[f64]) -> i64 {
    let s = sign.rem_euclid(6);
    if let Some(t) = typed() {
        if let Some(st) = t.stronger {
            if let Some(k) = st[s as usize] {
                return s + 6 * k;
            }
        }
    }
    stronger_sign(s, s + 6, signs, rasi_lons, 'A')
}

/// The rasi dasa direction exception (PVR 18): 1 if Saturn is in the sign (forward), 2 if Ketu (reversed), the two
/// together by `stronger_by_dignity`; 0 otherwise.
pub fn direction_override(sign: i64, signs: &[i64], rasi_lons: &[f64]) -> i64 {
    if let Some(t) = typed() {
        if t.start == Some(sign) {
            if let Some(e) = t.start_exception {
                return e;
            }
        }
        if let Some(ex) = t.exception {
            if let Some(e) = ex[sign.rem_euclid(6) as usize] {
                return e;
            }
        }
    }
    let (sat, ket) = (signs[7] == sign, signs[9] == sign);
    if sat && ket {
        return if stronger_by_dignity(7, 9, signs, rasi_lons) == 9 { 2 } else { 1 };
    }
    if sat { 1 } else if ket { 2 } else { 0 }
}

/// The lord of a sign in a divisional chart, Scorpio / Aquarius by `stronger_co_lord`.
pub fn sign_lord(sign: i64, signs: &[i64], rasi_lons: &[f64]) -> usize {
    if let Some(t) = typed() {
        let pick = if sign == 10 { t.aq } else if sign == 7 { t.sc } else { None };
        if let Some(l) = pick {
            return l;
        }
    }
    match sign {
        10 => stronger_co_lord(7, 8, signs, rasi_lons),
        7 => stronger_co_lord(3, 9, signs, rasi_lons),
        _ => SIGN_LORDS[sign as usize],
    }
}

/// The longitude-based arudhas of houses 1..12 (LongitudeBasedBhavaArudhas; BPHS 29.1-5 by degrees).
pub fn longitude_bhava_arudhas(base_lon: f64, lord_lon: &dyn Fn(i64) -> f64, exceptions: bool, reverse: bool) -> Vec<f64> {
    (0..12)
        .map(|i| {
            let start = py::rem(if reverse { base_lon - 30.0 * i as f64 } else { base_lon + 30.0 * i as f64 }, 360.0);
            let mut arc = py::rem(2.0 * py::rem(lord_lon(py::floordiv(start, 30.0) as i64) - start, 360.0), 360.0);
            if exceptions && (arc >= 345.0 || arc < 15.0 || (165.0..195.0).contains(&arc)) {
                arc += 270.0;
            }
            py::rem(arc + start, 360.0)
        })
        .collect()
}

/// The graha arudha of point `planet` (1 Sun .. 9 Ketu) in this divisional chart (BPHS 29.6-7).
pub fn graha_arudha(planet: usize, signs: &[i64], rasi_lons: &[f64], exceptions: bool) -> i64 {
    let sign = signs[planet];
    let mut arudha = (stronger_own_sign(planet, signs, rasi_lons) * 2 + 144 - sign).rem_euclid(12);
    if exceptions && (arudha - sign).rem_euclid(6) == 0 {
        arudha = (arudha + 141).rem_euclid(12);
    }
    arudha
}

/// The arudha signs of houses 1..12 (index 0 the Arudha Lagna) of a divisional chart (BPHS 29.1-5).
pub fn bhava_arudhas(signs: &[i64], rasi_lons: &[f64], exceptions: bool, nodes: bool) -> Vec<i64> {
    (0..12)
        .map(|i| {
            let house = (signs[0] + i).rem_euclid(12);
            let lord = if nodes { sign_lord(house, signs, rasi_lons) } else { SIGN_LORDS[house as usize] };
            let mut arudha = (signs[lord] * 2 + 144 - house).rem_euclid(12);
            if exceptions && (arudha - house).rem_euclid(6) == 0 {
                arudha = (arudha + 141).rem_euclid(12); // in the house or the 7th from it
            }
            arudha
        })
        .collect()
}
