//! Longevity by the texts (core_logic/ayurdaya.py): BPHS Ch. 9, 10, 43, 44, 70 and 71, cited below as chapter.verse.
//! Points are indexed as in sign_strength: 0 Lagna, 1 Sun .. 7 Saturn, 8 Rahu, 9 Ketu.

use crate::natal::is_combust;
use crate::py;
use crate::shadbala::NATURAL_RELATIONS_9;
use crate::strength as S;
use crate::vargas::{d3, d9};
use crate::yoga::graha_drishti;

/// 43.4-8, Sun .. Saturn
pub const PINDA_YEARS: [i64; 7] = [19, 25, 15, 12, 15, 21, 20];
/// 43.16-17, Sun .. Saturn
pub const NISARGA_YEARS: [i64; 7] = [20, 1, 2, 9, 18, 20, 50];
const DEEP_EXALTATION: [f64; 7] = [10.0, 33.0, 298.0, 165.0, 95.0, 357.0, 200.0];
/// NATURAL_RELATIONS_9's codes
pub const FRIEND: i64 = 2;
pub const NEUTRAL: i64 = 3;
pub const ENEMY: i64 = 4;
const KENDRA: [i64; 4] = [1, 4, 7, 10];
const KONA: [i64; 3] = [1, 5, 9];
const KENDRA_KONA: [i64; 7] = [1, 4, 7, 10, 1, 5, 9];
const DUSTHANA: [i64; 3] = [6, 8, 12];
const APOKLIMA: [i64; 4] = [3, 6, 9, 12];
const UPACHAYA: [i64; 3] = [3, 6, 11];
/// Vaiseshikamsa counts in the dasa varga
const GOPURA: i64 = 4;
const SIMHASANA: i64 = 5;
const PARAVATA: i64 = 6;
const DEVALOKA: i64 = 7;

pub const VERY_SHORT: &str = "Very short";
pub const SHORT: &str = "Short (Alpayu)";
pub const MEDIUM: &str = "Medium (Madhyayu)";
pub const LONG: &str = "Long (Purnayu)";
pub const EXTREME: &str = "Extremely long";
/// 43.49-50: the steps a class rises or falls by
pub const CLASSES: [&str; 5] = [VERY_SHORT, SHORT, MEDIUM, LONG, EXTREME];
/// a house's minimum Bhava Bala, as the Strengths view reads it
const LAGNA_REQUIRED_RUPAS: f64 = 7.0;
/// Tajika deeptamsas of points 1 .. 9; the nodes have none in the text, so 8 degrees (tajika's fallback)
const ORBS: [f64; 10] = [f64::NAN, 15.0, 12.0, 8.0, 7.0, 9.0, 7.0, 9.0, 8.0, 8.0];
/// 71.1-4, for 0 .. 8 rekhas
const REKHA_YEARS: [f64; 9] = [2.0 / 360.0, 1.5 / 360.0, 1.0 / 360.0, 0.5 / 360.0, 7.5 / 360.0, 2.0, 4.0, 6.0, 8.0];
pub const NAK: f64 = 360.0 / 27.0;
/// key_info.TARA_LORDS
pub const TARA_LORDS: [&str; 9] = ["Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury"];

/// 43.41-44 by the pairs that agree (one edition of BPHS prints 91 for one pair; the series and the Jaimini tables have 96)
fn span_years(class: &str, votes: i64) -> Option<i64> {
    let row = match class {
        LONG => [120, 108, 96],
        MEDIUM => [80, 72, 64],
        SHORT => [32, 36, 40],
        _ => return None,
    };
    Some(row[(3 - votes) as usize])
}

/// Where the rectified span stops, as a share of the class's years: the Jaimini compartments, not in BPHS
fn floor_share(class: &str) -> f64 {
    match class {
        LONG => 2.0 / 3.0,
        MEDIUM => 1.0 / 2.0,
        EXTREME => 100.0 / 120.0,
        _ => 0.0,
    }
}

/// the outer classes, when they get years: Yogarishta's 20 (43.53) and the Kali yuga's full span
fn outer_years(class: &str) -> i64 {
    if class == VERY_SHORT { 20 } else { 120 }
}

/// 43.10-11, what a malefic loses
fn visible_half(h: i64) -> f64 {
    match h {
        12 => 1.0,
        11 => 1.0 / 2.0,
        10 => 1.0 / 3.0,
        9 => 1.0 / 4.0,
        8 => 1.0 / 5.0,
        7 => 1.0 / 6.0,
        _ => 0.0,
    }
}

/// What the methods read of a birth chart.
#[derive(Debug, Clone)]
pub struct Natal {
    pub lons: [f64; 10],
    pub hora_lagna: f64,
    pub retro: [bool; 10],
    /// Shadbala of points 1 .. 7, shown only: strengths are compared by `percent`
    pub bala: [f64; 10],
    /// the same, against the rupas required
    pub percent: [f64; 10],
    /// Bhava Bala of the 1st house
    pub lagna_bala: f64,
    /// Sun .. Saturn as chart_shadbala gives them: 1 benefic, -1 malefic
    pub natures: [i64; 7],
    /// Vaiseshikamsa count in the dasa varga
    pub amsa: [i64; 10],
    pub is_day: bool,
    /// 9.14
    pub twilight: bool,
    pub moon_hora: bool,
    pub by_motion: bool,
    pub classical: bool,
    /// each point's bhava (1-12) in the chosen house system
    pub bhavas: Vec<i64>,
    /// yuti and drishti within the smaller deeptamsa, drishti on a bhava at its cusp; not by rasi
    pub orbs: bool,
    /// the bhavas' cusps (1st .. 12th) in the chosen house system
    pub cusps: Vec<f64>,
    /// 43.47: 0 as the lagna or 8th lord only, 1 any contributor, 2 never
    pub saturn_rule: i64,
    pub jupiter_rule: bool,
    pub outer_years: bool,
    pub s: [i64; 10],
    pub waxing: bool,
    pub b7: Vec<usize>,
    pub m7: Vec<usize>,
    pub malefics: Vec<usize>,
}

impl Natal {
    #[allow(clippy::too_many_arguments)]
    pub fn new(lons: [f64; 10], hora_lagna: f64, retro: [bool; 10], bala: [f64; 10], percent: [f64; 10], lagna_bala: f64, natures: [i64; 7],
               amsa: [i64; 10], is_day: bool, twilight: bool, moon_hora: bool, by_motion: bool, classical: bool, bhavas: Vec<i64>, orbs: bool,
               cusps: Vec<f64>, saturn_rule: i64, jupiter_rule: bool, outer_years: bool) -> Natal {
        let s = lons.map(|x| py::floordiv(py::rem(x, 360.0), 30.0) as i64);
        let waxing = py::rem(lons[2] - lons[1], 360.0) < 180.0;
        let b7: Vec<usize> = (1..8).filter(|&p| natures[p - 1] > 0).collect();
        // the nodes face each other, so "the malefics in the 3rd, 6th, 11th" can only mean the seven planets
        let m7: Vec<usize> = (1..8).filter(|&p| natures[p - 1] < 0).collect();
        let mut malefics = m7.clone();
        malefics.extend([8, 9]);
        Natal { lons, hora_lagna, retro, bala, percent, lagna_bala, natures, amsa, is_day, twilight, moon_hora, by_motion, classical, bhavas, orbs,
                cusps, saturn_rule, jupiter_rule, outer_years, s, waxing, b7, m7, malefics }
    }

    pub fn house(&self, p: usize) -> i64 {
        (self.s[p] - self.s[0]).rem_euclid(12) + 1
    }

    pub fn bhava(&self, p: usize) -> i64 {
        if self.bhavas.is_empty() { self.house(p) } else { self.bhavas[p] }
    }

    pub fn house_sign(&self, h: i64) -> i64 {
        (self.s[0] + h - 1).rem_euclid(12)
    }

    pub fn lord(&self, h: i64) -> usize {
        S::sign_lord(self.house_sign(h), &self.s, &self.lons)
    }

    pub fn occupants(&self, h: i64) -> Vec<usize> {
        (1..10).filter(|&p| self.house(p) == h).collect()
    }

    pub fn benefic(&self, p: usize) -> bool {
        self.b7.contains(&p)
    }

    pub fn has_malefic(&self, h: i64) -> bool {
        self.malefics.iter().any(|&p| self.house(p) == h)
    }

    pub fn has_benefic(&self, h: i64) -> bool {
        self.b7.iter().any(|&p| self.house(p) == h)
    }

    pub fn aspects(&self, p: usize, sign: i64) -> bool {
        graha_drishti(p, self.s[p], sign)
    }

    /// Two grahas touch only where both reach: the smaller of their deeptamsas.
    fn orb(&self, q: usize, p: usize) -> f64 {
        ORBS[q].min(ORBS[p])
    }

    fn within(&self, q: usize, lon: f64, orb: f64) -> bool {
        let d = py::rem(lon - self.lons[q], 360.0);
        (1..12).filter(|&k| graha_drishti(q, 0, k)).any(|k| (py::rem(d - 30.0 * k as f64 + 180.0, 360.0) - 180.0).abs() <= orb)
    }

    /// Yuti of grahas q and p: the same rasi, or with `orbs` within their orb, across a sign's edge too.
    pub fn joins(&self, q: usize, p: usize) -> bool {
        if !self.orbs {
            return self.s[q] == self.s[p];
        }
        (py::rem(self.lons[p] - self.lons[q] + 180.0, 360.0) - 180.0).abs() <= self.orb(q, p)
    }

    /// q's graha drishti on graha p: on p's rasi, or with `orbs` within their orb of the aspect's exact angle.
    pub fn sees(&self, q: usize, p: usize) -> bool {
        if !self.orbs {
            return self.aspects(q, self.s[p]);
        }
        self.within(q, self.lons[p], self.orb(q, p))
    }

    /// q's graha drishti on bhava h (1 the lagna): on its rasi, or with `orbs` within q's deeptamsa of the bhava's cusp.
    pub fn sees_house(&self, q: usize, h: i64) -> bool {
        if !(self.orbs && !self.cusps.is_empty()) {
            return self.aspects(q, self.house_sign(h));
        }
        self.within(q, self.cusps[(h - 1) as usize], ORBS[q])
    }

    pub fn aspected_by(&self, p: usize, group: &[usize]) -> bool {
        group.iter().any(|&q| q != p && self.sees(q, p))
    }

    /// Yuti with, or a drishti from, one of `group`.
    pub fn touched_by(&self, p: usize, group: &[usize]) -> bool {
        group.iter().any(|&q| q != p && (self.joins(q, p) || self.sees(q, p)))
    }

    pub fn all_in(&self, group: &[usize], houses: &[i64]) -> bool {
        !group.is_empty() && group.iter().all(|&p| houses.contains(&self.house(p)))
    }

    pub fn hemmed(&self, sign: i64) -> bool {
        [1, -1].iter().all(|d| self.malefics.iter().any(|&p| self.s[p] == (sign + d).rem_euclid(12)))
    }

    pub fn combust(&self, p: usize) -> bool {
        if p == 2 {
            // is_combust_by_orbs covers Mars .. Saturn; 12 degrees is the Moon's classical orb
            return py::rem(self.lons[2] - self.lons[1], 360.0).min(py::rem(self.lons[1] - self.lons[2], 360.0)) <= 12.0;
        }
        is_combust(p, &self.lons, &self.retro, self.by_motion, self.classical)
    }

    pub fn exalted(&self, p: usize) -> bool {
        S::exaltation(p) == self.s[p]
    }

    pub fn own(&self, p: usize) -> bool {
        S::owns_sign(p, self.s[p])
    }

    pub fn strong(&self, p: usize) -> bool {
        self.percent[p] >= 100.0
    }

    pub fn in_enemy_sign(&self, p: usize) -> bool {
        NATURAL_RELATIONS_9[p - 1][S::SIGN_LORDS[self.s[p] as usize] - 1] == ENEMY
    }

    pub fn dignified(&self, p: usize) -> bool {
        self.exalted(p) || self.own(p) || NATURAL_RELATIONS_9[p - 1][S::SIGN_LORDS[self.s[p] as usize] - 1] == FRIEND
    }

    /// 43.78: bereft of dignity and of strength.
    pub fn bare(&self, p: usize) -> bool {
        !(self.exalted(p) || self.own(p) || S::moolatrikona(p) == self.s[p] || self.strong(p))
    }

    /// 43.74: combust, or yuti with or aspected by a malefic.
    pub fn afflicted(&self, p: usize) -> bool {
        self.combust(p) || self.touched_by(p, &self.malefics)
    }

    /// The Moon in the star's quarter on either side of a water-fire junction.
    pub fn gandanta(&self) -> bool {
        let x = py::rem(self.lons[2], 120.0);
        !(10.0 / 3.0 <= x && x < 120.0 - 10.0 / 3.0)
    }
}

/// 43.4-8: the full years at deep exaltation, half at deep debilitation, by the rule of three between.
pub fn arc_years(p: usize, lon: f64, full: &[i64; 7]) -> f64 {
    let arc = py::rem(DEEP_EXALTATION[p - 1] - lon, 360.0);
    full[p - 1] as f64 * (if arc < 180.0 { 360.0 - arc } else { arc }) / 360.0
}

/// 43.18-19: a year for each navamsa from Aries, multiples of 12 expunged.
pub fn navamsa_years(lon: f64) -> f64 {
    py::rem(py::rem(lon, 360.0) * 108.0 / 360.0, 12.0)
}

/// 43.9-11, 43.22: the visible half (only the strongest in a house loses), then the halving or the third.
#[derive(Debug, Clone, Copy)]
pub struct Reduced {
    pub visible: f64,
    pub combust: bool,
    pub enemy: bool,
    pub after: f64,
}

fn reductions(n: &Natal, p: usize, years: f64) -> Reduced {
    let mut visible = visible_half(n.house(p));
    if visible != 0.0 {
        // max() keeps the first of equals
        let mut best: Option<usize> = None;
        for q in (1..8).filter(|&q| n.s[q] == n.s[p]) {
            if best.is_none_or(|b| n.percent[q] > n.percent[b]) {
                best = Some(q);
            }
        }
        if best != Some(p) {
            visible = 0.0;
        }
    }
    if p == 2 || n.benefic(p) {
        // 43.11: a waning Moon counts as a benefic here
        visible /= 2.0;
    }
    let combust = n.combust(p) && p != 6 && p != 7;
    let enemy = n.in_enemy_sign(p) && !n.retro[p];
    let after = years * (1.0 - visible) * if combust { 0.5 } else if enemy { 2.0 / 3.0 } else { 1.0 };
    Reduced { visible, combust, enemy, after }
}

/// 43.12-13: a malefic in the lagna loses its years x the lagna's minutes / 21600, half of it with a benefic's drishti on
/// the lagna.
fn lagna_cut(n: &Natal, p: usize, years: f64) -> f64 {
    if n.s[p] != n.s[0] || !n.m7.contains(&p) {
        return 0.0;
    }
    let cut = years * py::rem(n.lons[0], 360.0) * 60.0 / 21600.0;
    if n.b7.iter().any(|&q| n.sees_house(q, 1)) { cut / 2.0 } else { cut }
}

/// 43.14-15: (years, basis). The rasis gained from Aries, or the navamsas if the lord of the lagna's navamsa is the
/// stronger lord.
pub fn lagna_years(n: &Natal) -> (f64, &'static str) {
    if n.percent[S::SIGN_LORDS[d9(n.lons[0], 0) as usize]] > n.percent[S::SIGN_LORDS[n.s[0] as usize]] {
        return (navamsa_years(n.lons[0]), "navamsas");
    }
    (py::rem(n.lons[0], 360.0) / 30.0, "rasis")
}

/// A row of a span: a graha's years and what reduced them.
#[derive(Debug, Clone)]
pub struct SpanRow {
    pub point: usize,
    pub full: Option<i64>,
    pub gross: f64,
    pub factor: Option<i64>,
    pub r: Reduced,
    pub lagna_cut: Option<f64>,
    pub net: f64,
}

#[derive(Debug, Clone)]
pub struct Span {
    pub rows: Vec<SpanRow>,
    pub lagna: f64,
    pub lagna_basis: Option<&'static str>,
    pub total: f64,
}

/// Pindayu or, with `full` its years, Nisargayu. BPHS gives Nisargayu only the years: later texts work it the same way.
fn arc_span(n: &Natal, full: &[i64; 7]) -> Span {
    let mut rows = Vec::with_capacity(7);
    for p in 1..8 {
        let gross = arc_years(p, n.lons[p], full);
        let r = reductions(n, p, gross);
        let cut = lagna_cut(n, p, r.after);
        rows.push(SpanRow { point: p, full: Some(full[p - 1]), gross, factor: None, r, lagna_cut: Some(cut), net: r.after - cut });
    }
    let (years, basis) = lagna_years(n);
    let total = py::sum(rows.iter().map(|r| r.net)) + years;
    Span { rows, lagna: years, lagna_basis: Some(basis), total }
}

/// 43.18-22: navamsa years with the same reductions; trebled in exaltation or an own sign, else doubled in an own navamsa
/// or drekkana.
fn amsayu(n: &Natal) -> crate::Result<Span> {
    let mut rows = Vec::with_capacity(7);
    for p in 1..8 {
        let gross = navamsa_years(n.lons[p]);
        let factor = if n.exalted(p) || n.own(p) {
            3
        } else if S::owns_sign(p, d9(n.lons[p], 0)) || S::owns_sign(p, d3(n.lons[p], 0)?) {
            2
        } else {
            1
        };
        let r = reductions(n, p, gross * factor as f64);
        rows.push(SpanRow { point: p, full: None, gross, factor: Some(factor), r, lagna_cut: None, net: r.after });
    }
    let years = navamsa_years(n.lons[0]);
    let total = py::sum(rows.iter().map(|r| r.net)) + years;
    Ok(Span { rows, lagna: years, lagna_basis: None, total })
}

/// 44.10-14: short before 32, medium to 64, long to 100, supreme beyond.
pub fn class_of_years(years: f64) -> &'static str {
    if years < 32.0 {
        SHORT
    } else if years < 64.0 {
        MEDIUM
    } else if years <= 100.0 {
        LONG
    } else {
        EXTREME
    }
}

/// The three spans and the one 43.30-32 picks: [pinda, amsa, nisarga], each's judge's strength and percent (amsa, pinda,
/// nisarga order), the chosen ones and their years.
pub struct Spans {
    pub pinda: Span,
    pub amsa: Span,
    pub nisarga: Span,
    /// by key "amsa", "pinda", "nisarga"
    pub strength: [(&'static str, f64); 3],
    pub percent: [(&'static str, f64); 3],
    pub chosen: Vec<&'static str>,
    pub years: f64,
}

impl Spans {
    pub fn span(&self, k: &str) -> &Span {
        match k {
            "pinda" => &self.pinda,
            "amsa" => &self.amsa,
            _ => &self.nisarga,
        }
    }

    pub fn strength_of(&self, k: &str) -> f64 {
        self.strength.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1)
    }

    pub fn percent_of(&self, k: &str) -> f64 {
        self.percent.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1)
    }
}

/// The three spans and 43.30-32: the strongest of Lagna, Sun and Moon picks Amsayu, Pindayu or Nisargayu; equals are
/// averaged. Strongest against each one's minimum.
pub fn spans(n: &Natal) -> crate::Result<Spans> {
    let (pinda, amsa, nisarga) = (arc_span(n, &PINDA_YEARS), amsayu(n)?, arc_span(n, &NISARGA_YEARS));
    let strength = [("amsa", n.lagna_bala), ("pinda", n.bala[1]), ("nisarga", n.bala[2])];
    let percent = [("amsa", n.lagna_bala / 60.0 * 100.0 / LAGNA_REQUIRED_RUPAS), ("pinda", n.percent[1]), ("nisarga", n.percent[2])];
    let best = percent.iter().map(|x| py::round(x.1, 2)).fold(f64::NEG_INFINITY, f64::max);
    let chosen: Vec<&'static str> = percent.iter().filter(|x| py::round(x.1, 2) == best).map(|x| x.0).collect();
    let mut sp = Spans { pinda, amsa, nisarga, strength, percent, chosen, years: 0.0 };
    sp.years = py::sum(sp.chosen.iter().map(|k| sp.span(k).total)) / sp.chosen.len() as f64;
    Ok(sp)
}

/// 43.33-40; 0 movable, 1 fixed, 2 dual
pub fn pair_class(a: i64, b: i64) -> &'static str {
    let (x, y) = (a.rem_euclid(3).min(b.rem_euclid(3)), a.rem_euclid(3).max(b.rem_euclid(3)));
    match (x, y) {
        (0, 0) | (1, 2) => LONG,
        (0, 1) | (2, 2) => MEDIUM,
        _ => SHORT,
    }
}

/// A contributor's degrees in its sign (the nodes counted back); `None` the Hora Lagna.
pub fn degrees(n: &Natal, p: Option<usize>) -> f64 {
    match p {
        None => py::rem(n.hora_lagna, 30.0),
        Some(p @ (8 | 9)) => 30.0 - py::rem(n.lons[p], 30.0),
        Some(p) => py::rem(n.lons[p], 30.0),
    }
}

/// The three pairs' result (43.33-50).
pub struct Pairs {
    /// ((label, point), (label, point)) of each pair; `None` the Hora Lagna
    pub groups: [[(&'static str, Option<usize>); 2]; 3],
    pub signs: [(i64, i64); 3],
    pub classes: [&'static str; 3],
    pub votes: i64,
    pub decided: String,
    pub base: &'static str,
    pub contributors: Vec<&'static str>,
    pub average: f64,
    pub saturn: &'static str,
    pub jupiter: &'static str,
    pub falls: bool,
    pub rises: bool,
    pub class: &'static str,
    pub years: Option<i64>,
    pub floor: Option<f64>,
    pub rectified: Option<f64>,
    pub literal: Option<f64>,
}

/// 43.33-50: each pair's class, the class of two or three in agreement (if all differ the Moon-Saturn pair with the Moon
/// in the 1st or 7th, else Lagna-Hora Lagna), Saturn's and Jupiter's change of class, and the span by how many agree.
pub fn three_pairs(n: &Natal) -> Pairs {
    let groups: [[(&'static str, Option<usize>); 2]; 3] = [
        [("Lagna lord", Some(n.lord(1))), ("8th lord", Some(n.lord(8)))],
        [("Saturn", Some(7)), ("Moon", Some(2))],
        [("Lagna", Some(0)), ("Hora Lagna", None)],
    ];
    let sign = |p: Option<usize>| match p {
        None => py::floordiv(py::rem(n.hora_lagna, 360.0), 30.0) as i64,
        Some(p) => n.s[p],
    };
    let classes: [&'static str; 3] = std::array::from_fn(|i| pair_class(sign(groups[i][0].1), sign(groups[i][1].1)));
    // Counter.most_common(1): the most frequent, the first met among equals
    let count = |c: &str| classes.iter().filter(|&&x| x == c).count() as i64;
    let mut base = classes[0];
    for &c in &classes {
        if count(c) > count(base) {
            base = c;
        }
    }
    let votes = count(base);
    let mut decided = format!("{votes} of 3 pairs agree");
    if votes == 1 {
        let by_moon = [1, 7].contains(&n.house(2));
        base = classes[if by_moon { 1 } else { 2 }];
        decided = if by_moon {
            "The pairs all differ: Saturn and Moon decide, the Moon being in the 1st or 7th".into()
        } else {
            "The pairs all differ: Lagna and Hora Lagna decide".into()
        };
    }
    let bodies: Vec<(&'static str, Option<usize>)> = groups.iter().zip(classes).filter(|(_, c)| *c == base).flat_map(|(g, _)| g.iter().copied()).collect();
    let average = py::sum(bodies.iter().map(|(_, p)| degrees(n, *p))) / bodies.len() as f64;

    let (mut falls, mut saturn) = (false, "Not a contributor: no change");
    if n.saturn_rule == 2 {
        saturn = "Not applied (Settings: Longevity)";
    } else if bodies.iter().any(|(label, p)| *p == Some(7) && (n.saturn_rule == 1 || *label == "Lagna lord" || *label == "8th lord")) {
        let only_malefic = n.touched_by(7, &n.malefics) && !n.touched_by(7, &n.b7);
        falls = !(n.own(7) || n.exalted(7) || only_malefic);
        saturn = if falls { "Contributor: the class falls" } else { "Contributor, but own or exalted or influenced only by malefics: no change" };
    }
    let rises = n.jupiter_rule && [1, 7].contains(&n.house(5)) && n.touched_by(5, &n.b7) && !n.touched_by(5, &n.malefics);
    let jupiter = if rises {
        "In the 1st or 7th, influenced only by benefics: the class rises"
    } else if n.jupiter_rule {
        "No change"
    } else {
        "Not applied (Settings: Longevity)"
    };
    let index = CLASSES.iter().position(|c| *c == base).expect("a pair's class") as i64 + i64::from(rises) - i64::from(falls);
    let class = CLASSES[index.rem_euclid(5) as usize];
    let years = match span_years(class, votes) {
        Some(y) => Some(y),
        None if n.outer_years => Some(outer_years(class)),
        None => None,
    };
    let share = floor_share(class);
    let yf = years.filter(|&y| y != 0).map(|y| y as f64);
    Pairs {
        groups,
        signs: std::array::from_fn(|i| (sign(groups[i][0].1), sign(groups[i][1].1))),
        classes,
        votes,
        decided,
        base,
        contributors: bodies.iter().map(|(l, _)| *l).collect(),
        average,
        saturn,
        jupiter,
        falls,
        rises,
        class,
        years,
        floor: yf.map(|y| y * share),
        rectified: yf.map(|y| y * (share + (1.0 - share) * (1.0 - average / 30.0))),
        literal: yf.map(|y| y * (1.0 - average / 30.0)),
    }
}

pub struct Placement {
    pub lagna_lord: usize,
    pub eighth_lord: usize,
    pub stronger: usize,
    pub house: i64,
    pub kind: &'static str,
    pub class: &'static str,
}

/// 43.71-72: the stronger of the lagna's and the 8th's lords in a kendra, panaphara or apoklima bhava gives long, medium
/// or short life.
pub fn placement(n: &Natal) -> Placement {
    let (ll, el) = (n.lord(1), n.lord(8));
    let (a, b) = (n.percent[ll], n.percent[el]);
    // Shadbala against the required; the nodes have none, so with a node, or a tie, the dignity rule
    let p = if a == b || [ll, el].iter().any(|x| *x == 8 || *x == 9) {
        S::stronger_by_dignity(ll, el, &n.s, &n.lons)
    } else if a > b {
        ll
    } else {
        el
    };
    let kind = (n.bhava(p) - 1).rem_euclid(3) as usize;
    Placement { lagna_lord: ll, eighth_lord: el, stronger: p, house: n.bhava(p), kind: ["Kendra", "Panaphara", "Apoklima"][kind],
                class: [LONG, MEDIUM, SHORT][kind] }
}

pub struct SunRelation {
    pub lord: usize,
    pub relation: &'static str,
    pub class: Option<&'static str>,
}

/// 43.72-73: the lagna's lord a friend, neutral or enemy of the Sun gives long, medium or short life.
pub fn sun_relation(n: &Natal) -> SunRelation {
    let lord = n.lord(1);
    let r = NATURAL_RELATIONS_9[lord - 1][0];
    let relation = match r {
        0 => "Own",
        FRIEND => "Friend",
        NEUTRAL => "Neutral",
        _ => "Enemy",
    };
    let class = match r {
        FRIEND => Some(LONG),
        NEUTRAL => Some(MEDIUM),
        ENEMY => Some(SHORT),
        _ => None,
    };
    SunRelation { lord, relation, class }
}

/// The killers and their reasons, in the order they were found (a dict's).
pub type Why = Vec<(usize, Vec<String>)>;

fn add(why: &mut Why, p: usize, text: String) {
    match why.iter_mut().find(|x| x.0 == p) {
        Some(x) => x.1.push(text),
        None => why.push((p, vec![text])),
    }
}

pub fn has(why: &Why, p: usize) -> bool {
    why.iter().any(|x| x.0 == p)
}

pub fn reasons(why: &Why, p: usize) -> &[String] {
    why.iter().find(|x| x.0 == p).map_or(&[][..], |x| &x.1)
}

/// The killers' points, sorted.
pub fn sorted(why: &Why) -> Vec<usize> {
    let mut v: Vec<usize> = why.iter().map(|x| x.0).collect();
    v.sort();
    v
}

/// Ch. 44 and the help's "Marakas": the killers, each with its reasons.
pub fn marakas(n: &Natal) -> Why {
    let mut why: Why = Vec::new();
    for (h, name) in [(2, "2nd"), (7, "7th")] {
        let lord = n.lord(h);
        add(&mut why, lord, format!("Lord of the {name} (44.3)"));
        for &p in &n.malefics {
            if n.house(p) == h {
                add(&mut why, p, format!("Malefic in the {name} (44.3)"));
            }
            if p != lord && n.joins(p, lord) {
                add(&mut why, p, format!("Malefic with the {name} lord (44.3)"));
            }
            if n.house(p) != h && n.sees_house(p, h) {
                add(&mut why, p, format!("Malefic aspecting the {name} (help)"));
            }
            if p != lord && !n.joins(p, lord) && n.sees(p, lord) {
                add(&mut why, p, format!("Malefic aspecting the {name} lord (help)"));
            }
        }
    }
    let lord12 = n.lord(12);
    for &p in &n.b7 {
        if p != lord12 && n.joins(p, lord12) {
            add(&mut why, p, "Benefic with the 12th lord (44.6)".into());
        }
    }
    add(&mut why, n.lord(8), "Lord of the 8th (44.6)".into());
    add(&mut why, n.lord(6), "Lord of the 6th (44.15-21)".into());
    // 44.6-7: the dasha of an exclusive malefic may also kill, read functionally: every house it owns is a 3rd, 6th, 8th,
    // 11th or 12th
    for p in 1..10 {
        let owned: Vec<i64> = (1..13).filter(|&h| S::owns_sign(p, n.house_sign(h))).collect();
        if !owned.is_empty() && owned.iter().all(|h| [3, 6, 8, 11, 12].contains(h)) {
            add(&mut why, p, "Exclusive malefic (44.6-7)".into());
        }
    }
    if !has(&why, 7) && why.iter().any(|(p, _)| n.joins(7, *p) || n.sees(7, *p)) {
        add(&mut why, 7, "Saturn related to a maraka (44.9)".into());
    }
    // 44.22-24: Rahu and Ketu as marakas
    let maraka_lords = [n.lord(2), n.lord(7)];
    for p in [8, 9] {
        let h = n.house(p);
        let nth = match h {
            1 => Some("1st"),
            7 => Some("7th"),
            8 => Some("8th"),
            12 => Some("12th"),
            _ => None,
        };
        if let Some(nth) = nth {
            add(&mut why, p, format!("Node in the {nth} (44.22-24)"));
        }
        for &lord in &maraka_lords {
            if (n.s[p] - n.s[lord]).rem_euclid(12) == 6 {
                add(&mut why, p, "Node in the 7th from a maraka lord (44.22-24)".into());
            }
            if p != lord && n.joins(p, lord) {
                add(&mut why, p, "Node with a maraka lord (44.22-24)".into());
            }
        }
    }
    if n.s[0] == 7 || n.s[0] == 9 {
        add(&mut why, 8, "Rahu for Scorpio or Capricorn lagna (44.22-24)".into());
    }
    why
}

/// the killers by 44.3, 44.9, 44.22-24 and the help; the rest (8th, 6th lords, 44.6-7) can also kill
pub fn prime(reasons: &[String]) -> bool {
    reasons.iter().any(|r| ["(44.3)", "(help)", "(44.9)", "(44.22-24)"].iter().any(|v| r.ends_with(v)))
}

pub struct Death {
    pub manners: Vec<String>,
    pub place: &'static str,
    pub shrine_3rd: &'static str,
    pub shrine_8th: &'static str,
    pub consciousness: &'static str,
}

/// 44.25-39: manner and place of death from the 3rd and the 8th; classical study only.
pub fn death_circumstances(n: &Natal) -> Death {
    const DEATH_3RD: [(usize, &str); 6] = [
        (1, "King or legal punishment (a strong Sun in the 3rd)"),
        (2, "Tuberculosis (Moon in the 3rd)"),
        (3, "Wounds, weapons, fire or thirst (Mars in the 3rd)"),
        (4, "Fever (Mercury in/aspecting the 3rd)"),
        (5, "Swelling or tumours (Jupiter in/aspecting the 3rd)"),
        (6, "Urinary disease (Venus in/aspecting the 3rd)"),
    ];
    const DEATH_8TH: [&str; 8] = ["", "Fire (Sun in the 8th)", "Water (Moon in the 8th)", "Weapons (Mars in the 8th)", "Fever (Mercury in the 8th)",
                                  "Disease (Jupiter in the 8th)", "Hunger (Venus in the 8th)", "Thirst (Saturn in the 8th)"];
    let mut manners: Vec<String> = Vec::new();
    for (p, text) in DEATH_3RD {
        // 44.25-31: the Sun (with strength), Moon and Mars by occupying the 3rd; Mercury, Jupiter and Venus by occupying
        // or aspecting it
        if n.house(p) == 3 && (p != 1 || n.strong(1)) || p >= 4 && n.sees_house(p, 3) {
            manners.push(text.into());
        }
    }
    if (n.house(7) == 3 || n.sees_house(7, 3)) && (n.house(8) == 3 || n.sees_house(8, 3)) {
        manners.push("Poison, water, fire, fall or confinement (Saturn and Rahu on the 3rd)".into());
    }
    if (1..10).filter(|&p| n.house(p) == 3 || n.sees_house(p, 3)).count() >= 3 {
        manners.push("Many diseases (many grahas on the 3rd)".into());
    }
    for p in n.occupants(8) {
        if (1..8).contains(&p) {
            manners.push(DEATH_8TH[p].into());
        }
    }
    let place = ["Foreign place (movable 3rd)", "Own home (fixed 3rd)", "On the way (dual 3rd)"][n.house_sign(3).rem_euclid(3) as usize];
    let shrine = match (n.has_benefic(3), n.has_malefic(3)) {
        (true, false) => "Auspicious place / shrine (benefic in the 3rd)",
        (false, true) => "Sinful place (malefic in the 3rd)",
        (true, true) => "Mixed place (mixed 3rd)",
        _ => "No reading from the 3rd's occupants",
    };
    // 44.37: yuti, not drishti
    let with_lord9 = |group: &[usize]| group.iter().any(|&q| q != n.lord(9) && n.joins(q, n.lord(9)));
    let eighth_place = if (n.has_benefic(8) || n.b7.iter().any(|&p| n.sees_house(p, 8))) && with_lord9(&n.b7) {
        "Shrine (benefic on the 8th, 9th lord with a benefic)"
    } else if (n.has_malefic(8) || n.malefics.iter().any(|&p| n.sees_house(p, 8))) && with_lord9(&n.malefics) {
        "Other than a shrine (malefic on the 8th, 9th lord with a malefic)"
    } else {
        "No clear shrine reading from the 8th"
    };
    // 44.33: Jupiter or Venus in the 3rd, conscious; other grahas there, unconscious; an empty 3rd says nothing
    let consciousness = if [5, 6].iter().any(|&p| n.house(p) == 3) {
        "Consciousness at death (Jupiter or Venus in the 3rd)"
    } else if !n.occupants(3).is_empty() {
        "Unconsciousness before death (other grahas in the 3rd)"
    } else {
        "No reading: the 3rd is empty"
    };
    if manners.is_empty() {
        manners.push("No specific manner from the 3rd or 8th occupants".into());
    }
    Death { manners, place, shrine_3rd: shrine, shrine_8th: eighth_place, consciousness }
}

pub struct MarakaStar {
    pub name: &'static str,
    pub star: i64,
    pub count: i64,
    pub lord: &'static str,
    pub for_: &'static str,
}

/// 44.15-21: the stars counted from the birth star whose lords may kill; the first three by the class of life.
pub fn maraka_stars(moon: f64) -> Vec<MarakaStar> {
    let star = py::floordiv(py::rem(moon, 360.0), NAK) as i64;
    [("Vipat", 3, SHORT), ("Pratyak", 5, MEDIUM), ("Vadh", 7, LONG), ("23rd star", 23, "Any")]
        .iter()
        .map(|&(name, k, who)| MarakaStar { name, star: (star + k - 1).rem_euclid(27), count: k, lord: TARA_LORDS[(star + k - 1).rem_euclid(9) as usize],
                                            for_: who })
        .collect()
}

/// 71.1-4: each sign's span by its rekhas, in the ashtakavargas of the lagna and the seven planets; the longevity is half
/// the sum. (rows, sum, years)
pub fn ashtakavarga_years(bav: &[Vec<i64>]) -> (Vec<f64>, f64, f64) {
    let rows: Vec<f64> = bav.iter().map(|row| py::sum(row.iter().map(|&r| REKHA_YEARS[r as usize]))).collect();
    let sum = py::sum(rows.iter().copied());
    (rows, sum, sum / 2.0)
}

pub struct SaturnAv {
    pub lagna_to_saturn: i64,
    pub saturn_to_lagna: i64,
    pub total: i64,
    pub rekhas: i64,
    pub product: i64,
    pub stars: Vec<i64>,
    pub signs: Vec<i64>,
}

/// 70.37-42 on Saturn's ashtakavarga: the years of distress, and Saturn's transits from yoga pinda x the rekhas of the
/// 8th from Saturn.
pub fn saturn_ashtakavarga(saturn_bav: &[i64], pinda: i64, lagna_sign: i64, saturn_sign: i64) -> SaturnAv {
    let count = |a: i64, b: i64| (0..=(b - a).rem_euclid(12)).map(|i| saturn_bav[(a + i).rem_euclid(12) as usize]).sum::<i64>();
    let (first, second) = (count(lagna_sign, saturn_sign), count(saturn_sign, lagna_sign));
    let rekhas = saturn_bav[(saturn_sign + 7).rem_euclid(12) as usize];
    let product = pinda * rekhas;
    let (stars, signs) = if product != 0 {
        ([0, 9, 18].iter().map(|k| (product - 1 + k).rem_euclid(27)).collect(), [0, 4, 8].iter().map(|k| (product - 1 + k).rem_euclid(12)).collect())
    } else {
        (Vec::new(), Vec::new())
    };
    SaturnAv { lagna_to_saturn: first, saturn_to_lagna: second, total: first + second, rekhas, product, stars, signs }
}

fn lagna_lord_with(n: &Natal, group: &[usize]) -> bool {
    group.iter().any(|&q| q != n.lord(1) && n.joins(q, n.lord(1)))
}

/// 43.74 read as 43.75-77 are: afflicted (43.74), and no benefic with or aspecting it.
fn hurt(n: &Natal, p: usize) -> bool {
    n.afflicted(p) && !n.touched_by(p, &n.b7)
}

fn short_kendra(n: &Natal) -> bool {
    let bad: Vec<usize> = n.malefics.iter().copied().filter(|&p| KENDRA.contains(&n.house(p))).collect();
    !bad.is_empty() && !bad.iter().any(|&p| n.touched_by(p, &n.b7)) && !n.strong(n.lord(1))
}

fn clean(n: &Natal, h: i64) -> bool {
    !n.has_benefic(h) && !n.b7.iter().any(|&p| n.sees_house(p, h))
}

/// (verse, what it gives, the condition, the test), all in the rasi chart.
pub type Rule = (&'static str, &'static str, &'static str, fn(&Natal) -> bool);

pub const LONG_LIFE: [Rule; 15] = [
    ("43.55", "Limitless life", "Cancer lagna holding Jupiter and the Moon, Venus and Mercury in kendras, the rest in the 3rd, 6th, 11th",
     |n| n.s[0] == 3 && n.house(5) == n.house(2) && n.house(2) == 1 && KENDRA.contains(&n.house(6)) && KENDRA.contains(&n.house(4)) && n.all_in(&[1, 3, 7], &UPACHAYA)),
    ("43.56", "Super-natural life", "All benefics in kendras or konas, all malefics in the 3rd, 6th, 11th, and a benefic's sign in the 8th",
     |n| n.all_in(&n.b7, &KENDRA_KONA) && n.all_in(&n.m7, &UPACHAYA) && n.benefic(S::SIGN_LORDS[n.house_sign(8) as usize])),
    ("43.57", "To the end of the Yuga", "Cancer lagna, Jupiter in a kendra in Gopuramsa, Venus in a kona in Paravatamsa",
     |n| n.s[0] == 3 && KENDRA.contains(&n.house(5)) && n.amsa[5] == GOPURA && KONA.contains(&n.house(6)) && n.amsa[6] == PARAVATA),
    ("43.58", "A sage's span", "Jupiter in the lagna in Simhasanamsa, Saturn in Devalokamsa, Mars in Paravatamsa",
     |n| n.house(5) == 1 && n.amsa[5] == SIMHASANA && n.amsa[7] == DEVALOKA && n.amsa[3] == PARAVATA),
    ("43.60", "Full span", "A benefic in a kendra, and the lagna lord with or aspected by a benefic",
     |n| n.b7.iter().any(|&p| KENDRA.contains(&n.house(p))) && n.touched_by(n.lord(1), &n.b7)),
    ("43.61", "Full span", "The lagna lord in a kendra, with or aspected by both Jupiter and Venus",
     |n| KENDRA.contains(&n.house(n.lord(1))) && n.touched_by(n.lord(1), &[5]) && n.touched_by(n.lord(1), &[6])),
    ("43.62", "Full span", "Three grahas exalted, among them the lagna and 8th lords, and no malefic in the 8th",
     |n| (1..10).filter(|&p| n.exalted(p)).count() >= 3 && n.exalted(n.lord(1)) && n.exalted(n.lord(8)) && !n.has_malefic(8)),
    ("43.63", "Long life", "Three grahas in the 8th, exalted or in own or friendly signs, and a strong lagna lord",
     |n| n.occupants(8).len() >= 3 && n.occupants(8).iter().all(|&p| n.dignified(p)) && n.strong(n.lord(1))),
    ("43.64", "Long life", "Saturn or the lagna lord with an exalted graha",
     |n| [7, n.lord(1)].iter().any(|&p| (1..10).any(|q| q != p && n.exalted(q) && n.joins(q, p)))),
    ("43.65", "Long life", "All malefics in the 3rd, 6th, 11th and all benefics in kendras",
     |n| n.all_in(&n.m7, &UPACHAYA) && n.all_in(&n.b7, &KENDRA)),
    ("43.66", "Full span", "Benefics in the 6th, 7th and 8th, and all malefics in the 3rd and 11th",
     |n| [6, 7, 8].iter().all(|&h| n.has_benefic(h)) && n.all_in(&n.m7, &[3, 11])),
    ("43.67", "Full span", "The 8th lord a friend of the Sun, all malefics in the 6th and 12th, the lagna lord in a kendra",
     |n| NATURAL_RELATIONS_9[n.lord(8) - 1][0] == FRIEND && n.all_in(&n.m7, &[6, 12]) && KENDRA.contains(&n.house(n.lord(1)))),
    ("43.68", "Long life", "A malefic in the 8th and the 10th lord exalted",
     |n| n.has_malefic(8) && n.exalted(n.lord(10))),
    ("43.69", "Long life", "A dual lagna, with its lord in a kendra, in a kona or exalted",
     |n| n.s[0] % 3 == 2 && (KENDRA_KONA.contains(&n.house(n.lord(1))) || n.exalted(n.lord(1)))),
    ("43.70", "Long life", "A dual lagna, and two malefics in kendras from a strong lagna lord",
     |n| n.s[0] % 3 == 2 && n.strong(n.lord(1))
         && n.malefics.iter().filter(|&&p| p != n.lord(1) && (n.s[p] - n.s[n.lord(1)]).rem_euclid(3) == 0).count() >= 2),
];

pub const SHORT_LIFE: [Rule; 6] = [
    ("43.74", "Short life", "Mars and the 3rd lord, or the 8th lord and Saturn, all combust or with or aspected by malefics, no benefic with or aspecting them",
     |n| [3, n.lord(3)].iter().all(|&p| hurt(n, p)) || [n.lord(8), 7].iter().all(|&p| hurt(n, p))),
    ("43.75", "Short life", "The lagna lord in the 6th, 8th or 12th with a malefic, no benefic on it",
     |n| DUSTHANA.contains(&n.house(n.lord(1))) && lagna_lord_with(n, &n.malefics) && !n.touched_by(n.lord(1), &n.b7)),
    ("43.76", "Short life", "Malefics in kendras with no benefic on them, and the lagna lord not strong", short_kendra),
    ("43.77", "Short life", "Malefics in the 12th and 2nd, no benefic in or aspecting them",
     |n| n.has_malefic(12) && n.has_malefic(2) && clean(n, 12) && clean(n, 2)),
    ("43.78", "Short life", "The lagna and 8th lords without dignity or bala, and no benefic helping them",
     |n| n.bare(n.lord(1)) && n.bare(n.lord(8)) && !n.touched_by(n.lord(1), &n.b7) && !n.touched_by(n.lord(8), &n.b7)),
    ("43.78", "Medium life", "The lagna and 8th lords without dignity or bala, but a benefic helps them",
     |n| n.bare(n.lord(1)) && n.bare(n.lord(8)) && (n.touched_by(n.lord(1), &n.b7) || n.touched_by(n.lord(8), &n.b7))),
];

fn moon_with_malefic(n: &Natal) -> bool {
    n.malefics.iter().any(|&p| p != 2 && n.joins(p, 2))
}

pub const BALARISHTA: [Rule; 20] = [
    ("9.3", "Early end", "The Moon in the 6th, 8th or 12th aspected by a malefic, no benefic aspect",
     |n| DUSTHANA.contains(&n.house(2)) && n.aspected_by(2, &n.malefics) && !n.aspected_by(2, &n.b7)),
    ("9.3", "May live to 8", "The Moon in the 6th, 8th or 12th aspected by a malefic and by a benefic",
     |n| DUSTHANA.contains(&n.house(2)) && n.aspected_by(2, &n.malefics) && n.aspected_by(2, &n.b7)),
    ("9.4", "Within a month", "A retrograde benefic in the 6th, 8th or 12th aspected by a malefic, no benefic in the lagna",
     |n| n.b7.iter().any(|&p| n.retro[p] && DUSTHANA.contains(&n.house(p)) && n.aspected_by(p, &n.malefics)) && !n.has_benefic(1)),
    ("9.6", "Very early", "Mars in the 1st or 8th, with Saturn or the Sun or aspected by a malefic, no benefic aspect",
     |n| [1, 8].contains(&n.house(3)) && (n.joins(7, 3) || n.joins(1, 3) || n.aspected_by(3, &n.malefics)) && !n.aspected_by(3, &n.b7)),
    ("9.7", "A fortnight", "Saturn and Mars aspect the lagna, the Sun and Moon with Rahu",
     |n| n.sees_house(7, 1) && n.sees_house(3, 1) && n.joins(1, 8) && n.joins(2, 8) && n.joins(1, 2)),
    ("9.8", "Very early, with the mother", "Saturn in the 10th, the Moon in the 6th, Mars in the 7th",
     |n| (n.house(7), n.house(2), n.house(3)) == (10, 6, 7)),
    ("9.9", "Very early", "Saturn in the 1st, the Moon in the 8th, Jupiter in the 3rd",
     |n| (n.house(7), n.house(2), n.house(5)) == (1, 8, 3)),
    ("9.10", "A month", "The Sun in the 9th, Mars in the 7th, Jupiter and Venus in the 11th",
     |n| (n.house(1), n.house(3), n.house(5), n.house(6)) == (9, 7, 11, 11)),
    ("9.11", "Short life", "A graha in the 12th, not aspected by the Sun, Moon, Venus or Rahu",
     |n| !n.occupants(12).is_empty() && ![1, 2, 6, 8].iter().any(|&p| n.sees_house(p, 12))),
    ("9.12", "Early end", "The Moon with a malefic in the 1st, 7th or 8th, no benefic on the Moon",
     |n| [1, 7, 8].contains(&n.house(2)) && moon_with_malefic(n) && !n.touched_by(2, &n.b7)),
    ("9.13", "Early death", "Birth at twilight, in a Moon hora or in gandanta, with the Moon and all malefics in kendras",
     |n| (n.twilight || n.moon_hora || n.gandanta()) && KENDRA.contains(&n.house(2)) && n.all_in(&n.m7, &KENDRA)),
    ("9.15", "Early death", "Scorpio lagna, all malefics in the eastern half and all benefics in the western",
     |n| n.s[0] == 7 && n.all_in(&n.m7, &[10, 11, 12, 1, 2, 3]) && n.all_in(&n.b7, &[4, 5, 6, 7, 8, 9])),
    ("9.16", "Early death", "Malefics in the 12th and 6th, or the 8th and 2nd, and the lagna hemmed between malefics",
     |n| n.hemmed(n.s[0]) && ((n.has_malefic(12) && n.has_malefic(6)) || (n.has_malefic(8) && n.has_malefic(2)))),
    ("9.17", "Premature death", "Malefics in the 1st and 7th, the Moon with a malefic, no benefic on the Moon",
     |n| n.has_malefic(1) && n.has_malefic(7) && moon_with_malefic(n) && !n.touched_by(2, &n.b7)),
    ("9.18", "Early death", "A waning Moon in the lagna, malefics in the 8th and a kendra",
     |n| !n.waxing && n.house(2) == 1 && n.has_malefic(8) && n.malefics.iter().any(|&p| p != 2 && KENDRA.contains(&n.house(p)))),
    ("9.19", "Premature death", "The Moon in the 1st, 7th, 8th or 12th, hemmed between malefics",
     |n| [1, 7, 8, 12].contains(&n.house(2)) && n.hemmed(n.s[2])),
    ("9.20", "Very early, with the mother", "The Moon in the lagna hemmed between malefics, a malefic in the 7th or 8th",
     |n| n.house(2) == 1 && n.hemmed(n.s[2]) && (n.has_malefic(7) || n.has_malefic(8))),
    ("9.21", "Very early", "Saturn in the 12th, the Sun in the 9th, Mars in the 8th, no benefic aspect",
     |n| (n.house(7), n.house(1), n.house(3)) == (12, 9, 8) && ![7, 1, 3].iter().any(|&p| n.aspected_by(p, &n.b7))),
    ("9.22", "Early death", "A waning Moon in the lagna, a malefic in the 7th or in the rising drekkana",
     |n| !n.waxing && n.house(2) == 1 && (n.has_malefic(7) || n.malefics.iter().any(|&p| {
         p != 2 && n.s[p] == n.s[0] && py::floordiv(py::rem(n.lons[p], 30.0), 10.0) == py::floordiv(py::rem(n.lons[0], 30.0), 10.0)
     }))),
    ("9.23", "2 or 6 months", "All seven grahas without bala, in apoklimas",
     |n| (1..8).all(|p| APOKLIMA.contains(&n.house(p)) && !n.strong(p))),
];

pub const ANTIDOTES: [Rule; 7] = [
    ("10.2", "Destroys all evils", "Mercury, Jupiter or Venus in a kendra", |n| [4, 5, 6].iter().any(|&p| KENDRA.contains(&n.house(p)))),
    ("10.3", "Wards off all evils", "A strong Jupiter in the lagna", |n| n.house(5) == 1 && n.strong(5)),
    ("10.4", "Counters all evils", "A strong lagna lord in a kendra", |n| n.strong(n.lord(1)) && KENDRA.contains(&n.house(n.lord(1)))),
    ("10.5", "Destroys all evils", "Night birth in the bright half with a benefic aspecting the lagna, or day birth in the dark half with a malefic aspecting it",
     |n| (!n.is_day && n.waxing && n.b7.iter().any(|&p| n.sees_house(p, 1))) || (n.is_day && !n.waxing && n.malefics.iter().any(|&p| n.sees_house(p, 1)))),
    ("10.6", "A hundred years", "Libra lagna with the Sun in the 12th", |n| n.s[0] == 6 && n.house(1) == 12),
    ("10.7", "Good for mother and child", "Mars with or aspected by Jupiter", |n| n.touched_by(3, &[5])),
    ("10.8", "Evils disappear soon", "Every malefic between benefics, and a benefic in a kendra or kona",
     |n| n.m7.iter().all(|&p| n.b7.iter().any(|&q| n.s[q] == (n.s[p] + 1).rem_euclid(12)) && n.b7.iter().any(|&q| n.s[q] == (n.s[p] - 1).rem_euclid(12)))
         && n.b7.iter().any(|&p| KENDRA_KONA.contains(&n.house(p)))),
];

/// Each rule of a table: (verse, gives, condition, present).
pub fn rules(n: &Natal, table: &[Rule]) -> Vec<(&'static str, &'static str, &'static str, bool)> {
    table.iter().map(|(v, g, c, test)| (*v, *g, *c, test(n))).collect()
}
