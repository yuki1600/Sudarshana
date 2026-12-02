//! The yoga engine (core_logic/yoga_engine/engine.py): the 91 checks run on one divisional chart, group by group:
//! Mahapurusha (BPHS 75), solar (BPHS 38), lunar (BPHS 37), Naabhasa (BPHS 35), other popular yogas (BPHS 36, PD 6),
//! raja yogas (BPHS 34, 39), raja sambandha (BPHS 40), dhana (BPHS 41), daridra (BPHS 42) and parivraja (BPHS 79).
//! Each yoga's verses: docs/SOURCES.md section 11. The checks read signs only (and houses, with bhavas on).

use serde_json::{json, Value};

use crate::houses::{house_of, Span};
use crate::jchart::{self, JChart};
use crate::shadbala::{compound_relationships, NATURAL_RELATIONS_9};
use crate::strength as SS;
use crate::yoga_tables::*;

fn m12(x: i64) -> i64 {
    x.rem_euclid(12)
}

/// Rasi drishti (BPHS 8.1-5): sign a aspects sign b, or is b.
pub fn rasi_drishti(a: i64, b: i64) -> bool {
    if a == b {
        return true;
    }
    if a % 3 == 2 {
        return b % 3 == 2;
    }
    b % 3 == if a % 3 == 0 { 1 } else { 0 } && (a + 1) % 12 != b && (b + 1) % 12 != a
}

/// Graha drishti by sign (BPHS 26.2-5): planet p in sign a aspects sign b.
pub fn graha_drishti(p: usize, a: i64, b: i64) -> bool {
    if p == 9 {
        return false;
    }
    let d = m12(b - a);
    d == 6
        || match p {
            3 => d == 3 || d == 7,
            5 => d == 4 || d == 8,
            7 => d == 2 || d == 9,
            8 => d == 4 || d == 8 || d == 1,
            _ => false,
        }
}

/// Sign lordship, Rahu co-owning Aquarius and Ketu Scorpio.
pub fn owns(p: usize, sign: i64) -> bool {
    LORDS[sign as usize] == p || (sign == 10 && p == 8) || (sign == 7 && p == 9)
}

fn exalt(p: usize) -> i64 {
    SS::exaltation(p)
}

fn debil(p: usize) -> i64 {
    SS::debilitation(p)
}

struct Found {
    group: usize,
    index: usize,
    givers: Vec<usize>,
    extra: &'static str,
}

struct Yogas {
    /// signs of the points: 0 .. 9, 14 Hora Lagna, 15 Ghati Lagna, 59 Arudha Lagna, 67 the 9th bhava's arudha
    s: [i64; 68],
    k: [usize; 8],
    lagna_degree: i64,
    comp: Vec<Vec<i64>>,
    d1: [i64; 10],
    d9: [i64; 10],
    moon_d3: i64,
    aspect_vargas: Vec<[i64; 10]>,
    occ: Vec<[i64; 12]>,
    h: [i64; 10],
    cusp: [i64; 12],
    hocc: Vec<[i64; 12]>,
    out: Vec<Found>,
}

impl Yogas {
    fn lord(&self, house: usize) -> usize {
        LORDS[self.cusp[house - 1] as usize]
    }
    fn d0(&self, p: usize) -> i64 {
        self.h[p]
    }
    fn kk(&self, p: usize) -> bool {
        self.d0(p) % 3 == 0 || self.d0(p) % 4 == 0
    }
    fn strong(&self, p: usize) -> bool {
        owns(p, self.s[p]) || exalt(p) == self.s[p]
    }
    fn friendly(&self, p: usize) -> bool {
        let lord = LORDS[self.s[p] as usize];
        self.strong(p) || NATURAL_RELATIONS_9[p - 1][lord - 1] == 2 || matches!(self.comp[p - 1][lord - 1], 1 | 2)
    }
    fn well(&self, p: usize) -> bool {
        self.kk(p) || self.friendly(p)
    }
    fn ra(&self, p: usize, q: usize) -> bool {
        rasi_drishti(self.s[p], self.s[q])
    }
    fn maraka_on(&self, sign: i64) -> bool {
        let (m2, m7) = (self.cusp[1], self.cusp[6]);
        (1..10).any(|p| (matches!(self.h[p], 1 | 6) || owns(p, m2) || owns(p, m7)) && rasi_drishti(self.s[p], sign))
    }
    fn add(&mut self, group: usize, index: usize, givers: Vec<usize>) {
        self.add_x(group, index, givers, "");
    }
    fn add_x(&mut self, group: usize, index: usize, givers: Vec<usize>, extra: &'static str) {
        if self.out.len() < MAX_YOGAS {
            self.out.push(Found { group, index, givers, extra });
        }
    }
    fn in_signs(&self, planets: &[usize], signs: &[i64]) -> Vec<usize> {
        planets.iter().copied().filter(|&p| signs.contains(&self.s[p])).collect()
    }
    fn from_sign(sign: i64, houses: &[i64]) -> Vec<i64> {
        houses.iter().map(|h| m12(sign + h - 1)).collect()
    }

    // --- group 1, Pancha Mahapurusha (BPHS 75.1-2; PD 6.1-4)
    fn mahapurusha(&mut self) {
        let table: [(usize, &[i64]); 5] = [(5, &[8, 11, 3]), (6, &[1, 6, 11]), (4, &[2, 5]), (3, &[0, 7, 9]), (7, &[9, 10, 6])];
        for (idx, (p, signs)) in table.iter().enumerate() {
            if self.d0(*p) % 3 == 0 && signs.contains(&self.s[*p]) {
                self.add(1, idx, vec![*p]);
            }
        }
    }

    // --- group 2, solar (BPHS 38.1-3): Mars .. Saturn from the Sun
    fn solar(&mut self) {
        let s = self.s;
        let vesi: Vec<usize> = (3..8).filter(|&p| m12(s[p] - s[1]) == 1).collect();
        let vosi: Vec<usize> = (3..8).filter(|&p| m12(s[p] - s[1]) == 11).collect();
        if !vosi.is_empty() && !vesi.is_empty() {
            self.add(2, 0, [vesi, vosi].concat());
        } else if !vesi.is_empty() {
            self.add(2, 1, vesi);
        } else if !vosi.is_empty() {
            self.add(2, 2, vosi);
        }
        if matches!(m12(s[4] - s[1]), 0 | 6) {
            self.add(2, 3, vec![1, 4]);
        }
    }

    // --- group 3, lunar (BPHS 37; Gaja-Kesari 36.3-4)
    fn lunar(&mut self) {
        let s = self.s;
        let suna: Vec<usize> = (3..8).filter(|&p| m12(s[p] - s[2]) == 1).collect();
        let ana: Vec<usize> = (3..8).filter(|&p| m12(s[p] - s[2]) == 11).collect();
        if !ana.is_empty() && !suna.is_empty() {
            self.add(3, 0, [suna, ana].concat());
        } else if !suna.is_empty() {
            self.add(3, 1, suna);
        } else if !ana.is_empty() {
            self.add(3, 2, ana);
        } else if (1..8).all(|p| self.d0(p) % 3 != 0 || p == 2) {
            self.add(3, 3, vec![2]);
        }
        if matches!(m12(s[3] - s[2]), 0 | 6) {
            self.add(3, 4, vec![2, 3]);
        }
        if (s[5] - s[2]).rem_euclid(3) == 0 {
            self.add(3, 5, vec![2, 5]);
        }
        let near: Vec<usize> = (1..8).filter(|&p| matches!(m12(s[p] - s[2]), 5..=7)).collect();
        let good: Vec<usize> = near.iter().copied().filter(|p| BENEFICS.contains(p)).collect();
        if good.len() > 1 && near.len() - good.len() <= good.len() {
            self.add(3, 6, good);
        }
    }

    // --- group 4, nabhasa (BPHS 35; Sankhya 35.16-17)
    fn nabhasa(&mut self) {
        let o = self.occ[0];
        let (ho, b, m) = (self.hocc[0], self.hocc[1], self.hocc[4]);
        for idx in 0..3 {
            if (0..12).all(|x| o[x] == 0 || x % 3 == idx) {
                self.add(4, idx, vec![]);
            }
        }
        if [0, 3, 6, 9].iter().filter(|&&d| 0 < b[d] && m[d] <= b[d]).count() > 2 {
            self.add(4, 3, vec![]);
        }
        if [0, 3, 6, 9].iter().filter(|&&d| 0 < m[d] && b[d] <= m[d]).count() > 2 {
            self.add(4, 4, vec![]);
        }
        let only = |test: &dyn Fn(usize) -> bool| (0..12).all(|d| ho[d] == 0 || test(d));
        let exactly = |test: &dyn Fn(usize) -> bool| (0..12).all(|d| (ho[d] != 0) == test(d));
        if [(0, 3), (3, 6), (6, 9), (9, 0)].iter().any(|&(a, c)| only(&|d| d == a || d == c)) {
            self.add(4, 12, vec![]);
        }
        if only(&|d| d == 0 || d == 6) {
            self.add(4, 13, vec![]);
        }
        if only(&|d| d == 3 || d == 9) {
            self.add(4, 14, vec![]);
        }
        if only(&|d| d % 4 == 0) {
            self.add(4, 15, vec![]);
        }
        if [1, 2, 3].iter().any(|&r| only(&|d| d % 4 == r)) {
            self.add(4, 16, vec![]);
        }
        if m[0] < b[0] && m[6] < b[6] && b[3] < m[3] && b[9] < m[9] {
            self.add(4, 17, vec![]);
        }
        if m[3] < b[3] && m[9] < b[9] && b[0] < m[0] && b[6] < m[6] {
            self.add(4, 18, vec![]);
        }
        if exactly(&|d| d % 3 == 0) {
            self.add(4, 19, vec![]);
        }
        if exactly(&|d| d % 3 == 1) || exactly(&|d| d % 3 == 2) {
            self.add(4, 20, vec![]);
        }
        for (idx, first) in [(21, 0i64), (22, 3), (23, 6), (24, 9)] {
            if exactly(&|d| m12(d as i64 - first) < 4) {
                self.add(4, idx, vec![]);
            }
        }
        let (mut run, mut start) = (0, 0);
        for x in 0..24 {
            if ho[x % 12] == 0 {
                run = 0;
                continue;
            }
            if run == 0 {
                start = x % 12;
            }
            run += 1;
            if run == 7 {
                let idx = match start {
                    0 => 25,
                    3 => 26,
                    6 => 27,
                    9 => 28,
                    _ => 29,
                };
                self.add(4, idx, vec![]);
                break;
            }
        }
        if exactly(&|d| d % 2 == 0) {
            self.add(4, 30, vec![]);
        }
        if exactly(&|d| d % 2 == 1) {
            self.add(4, 31, vec![]);
        }
        let signs = (0..12).filter(|&x| o[x] > 0).count();
        self.add(4, signs + 4, vec![]);
    }

    // --- group 5, other popular yogas (BPHS 36, PD 6)
    fn other(&mut self) {
        let (s, b, m, l) = (self.s, self.occ[1], self.occ[4], self.s[0]);
        let (hb, hm) = (self.hocc[1], self.hocc[4]);
        let ll = self.lord(1);
        let ben_in = |y: &Yogas, houses: &[i64]| -> Vec<usize> { BENEFICS.iter().copied().filter(|&p| houses.contains(&(y.d0(p) + 1))).collect() };
        if hb[1] > 0 && hb[11] > 0 {
            let g = ben_in(self, &[2, 12]);
            self.add(5, 0, g);
        }
        if hm[1] > 0 && hm[11] > 0 {
            let g = MALEFICS.iter().copied().filter(|&p| matches!(self.d0(p) + 1, 2 | 12)).collect();
            self.add(5, 1, g);
        }
        if s[5] == s[3] || m12(s[5] + 6) == s[3] {
            self.add(5, 2, vec![5, 3]);
        }
        let t2 = m12(s[2] + 9);
        if hm[9] == 0 && m[t2 as usize] == 0 && (hb[9] > 0 || b[t2 as usize] > 0) {
            let g = BENEFICS.iter().copied().filter(|&p| self.d0(p) == 9 || s[p] == t2).collect();
            self.add(5, 3, g);
        }
        if [0, 3, 6, 9].iter().filter(|&&d| hb[d] > 0).count() > 1 && hm[6] == 0 && hm[7] == 0 {
            let g = BENEFICS.iter().copied().filter(|&p| self.d0(p) % 3 == 0).collect();
            self.add(5, 4, g);
        }
        let (l4, l10) = (self.lord(4), self.lord(10));
        if l4 != 5 && m12(s[5] - s[l4]) % 3 == 0 && self.well(ll) {
            self.add(5, 5, vec![l4, 5]);
        } else if s[l4] == s[l10] && (owns(l4, s[l4]) || exalt(l4) == s[l4]) {
            self.add(5, 6, vec![l4, l10]);
        }
        if exalt(ll) == s[ll] && self.d0(ll) % 3 == 0 && self.ra(ll, 5) {
            self.add(5, 7, vec![ll, 5]);
        } else if hb[9] + hb[8] + hb[6] > 1 {
            let g = BENEFICS.iter().copied().filter(|&p| matches!(self.d0(p), 6 | 8 | 9)).collect();
            self.add(5, 8, g);
        }
        let (l5, l6, l9) = (self.lord(5), self.lord(6), self.lord(9));
        if l5 != l6 && (s[l5] - s[l6]).rem_euclid(3) == 0 && self.well(ll) {
            self.add(5, 9, vec![l5, l6]);
        } else if s[ll] == s[l10] && s[ll] % 3 == 0 && ll != l10 && self.well(l9) {
            self.add(5, 10, vec![ll, l10, l9]);
        }
        let a = self.hocc[3];
        if [0, 1, 6, 11].iter().all(|&d| a[d] >= 1) && self.well(l9) {
            let g = (1..10).filter(|&p| matches!(self.d0(p) + 1, 1 | 2 | 7 | 12)).collect();
            self.add(5, 11, g);
        } else if (s[ll] - s[5]).rem_euclid(3) == 0 && (s[6] - s[5]).rem_euclid(3) == 0 && self.well(l9) {
            self.add(5, 12, vec![ll, 5, 6, l9]);
        }
        let strong: Vec<usize> = (1..10).filter(|&p| self.kk(p) && (owns(p, s[p]) || exalt(p) == s[p])).collect();
        if strong.len() > 1 && self.well(ll) {
            self.add(5, 13, strong);
        }
        let (l7, l2) = (self.lord(7), self.lord(2));
        if self.d0(l7) == 9 && exalt(l7) == s[l7] && s[l9] == s[l10] {
            self.add(5, 14, vec![l7, l9, l10]);
        }
        if hb[0] > 0 && hb[8] > 0 && self.hocc[3][4] > 0 && hm[3] > 0 && hm[7] > 0 {
            self.add(5, 15, vec![]);
        }
        let good: Vec<usize> = BENEFICS.iter().copied().filter(|&p| self.friendly(p) && matches!(self.d0(p), 4..=6)).collect();
        let bad: Vec<usize> = MALEFICS.iter().copied().filter(|&p| self.friendly(p) && matches!(self.d0(p), 0 | 2 | 10)).collect();
        if good.len() > 1 && bad.len() > 1 {
            self.add(5, 16, [good, bad].concat());
        }
        if self.d0(l2) == 8 && self.d0(l9) == 1 && self.kk(ll) {
            self.add(5, 17, vec![l2, l9, ll]);
        }
        if self.d0(7) == 9 && self.d0(2) % 4 == 0 && l % 3 == 1 && self.d0(6) % 3 == 0 && b[s[2] as usize] > 1 {
            let mut g = vec![2, 6, 7];
            g.extend(BENEFICS.iter().copied().filter(|&p| s[p] == s[2] && p != 2));
            self.add(5, 18, g);
        }
        if self.d0(5) == 1 && (s[5] == s[4] || self.ra(5, 4)) && (s[5] == s[6] || self.ra(5, 6)) {
            self.add(5, 19, vec![5, 4, 6]);
        }
        let disp = LORDS[s[ll] as usize];
        let (rasi_disp, amsa_disp) = (LORDS[self.d1[disp] as usize], LORDS[self.d9[disp] as usize]);
        if [ll, disp, rasi_disp, amsa_disp].iter().all(|&p| self.strong(p) || self.kk(p)) {
            self.add(5, 20, vec![ll, disp, rasi_disp, amsa_disp]);
        }
        if hb[6] > 0 && hb[7] > 0 && hm[6] == 0 && hm[7] == 0 {
            let g = ben_in(self, &[7, 8]);
            self.add(5, 21, g);
        }
    }

    fn other_2(&mut self) {
        let (s, b, m, l) = (self.s, self.occ[1], self.occ[4], self.s[0]);
        let ll = self.lord(1);
        let (l2, l4, l5, l6, l7) = (self.lord(2), self.lord(4), self.lord(5), self.lord(6), self.lord(7));
        let (l9, l10, l11) = (self.lord(9), self.lord(10), self.lord(11));
        if s[5] == 8 && s[l2] == 8 && exalt(ll) == s[ll] {
            self.add(5, 23, vec![5, l2, ll]);
        }
        if exalt(l11) == s[l11] && s[l11] == s[6] && (s[l11] - s[ll]).rem_euclid(3) == 0 {
            self.add(5, 24, if l11 == 6 { vec![l11] } else { vec![l11, 6] });
        }
        if self.d0(l4) == 9 && self.d0(l10) == 3 && exalt(ll) == s[ll] {
            self.add(5, 25, vec![l4, l10, ll]);
        }
        let disp = LORDS[s[ll] as usize];
        if s[ll] == s[2]
            && (self.d0(disp) % 3 == 0 || matches!(self.comp[disp - 1][LORDS[s[disp] as usize] - 1], 0 | 1))
            && self.ra(0, disp)
            && self.hocc[3][0] > 0
        {
            self.add(5, 26, vec![ll, disp, 2]);
        }
        if s[5] == m12(s[l9] + 8) && b[m12(s[5] + 8) as usize] > 0 && self.d0(7) == 9 {
            self.add(5, 27, vec![5, 7]);
        }
        if exalt(l10) == s[l10] && debil(l6) == s[l6] {
            self.add(5, 28, vec![l10, l6]);
        }
        for (idx, house) in [(29, 6), (30, 8), (31, 12)] {
            let lord = self.lord(house);
            if self.d0(lord) == house as i64 - 1 {
                self.add(5, idx, vec![lord]);
            }
        }
        if self.ra(6, 7) && self.ra(7, 9) && self.ra(9, 6) {
            self.add(5, 32, vec![6, 7, 9]);
        } else if (s[7] - s[6]).rem_euclid(4) == 0 && (s[9] - s[6]).rem_euclid(4) == 0 {
            self.add(5, 33, vec![6, 7, 9]);
        }
        let al = self.s[59];
        let (x3, x6) = (m12(al + 2), m12(al + 5));
        if b[x3 as usize] + b[x6 as usize] > 0 && m[x3 as usize] + m[x6 as usize] == 0 {
            let g = self.in_signs(&BENEFICS, &[x3, x6]);
            self.add(5, 34, g);
        }
        for (idx, lord, houses) in [(35, l2, [2, 12, 8]), (36, l7, [4, 9, 8]), (37, ll, [4, 10, 11])] {
            let signs = Self::from_sign(s[lord], &houses);
            let nb: i64 = signs.iter().map(|&x| b[x as usize]).sum();
            let nm: i64 = signs.iter().map(|&x| m[x as usize]).sum();
            if nb == BENEFICS.len() as i64 || (nb > 2 && nm < nb) {
                let g = self.in_signs(&BENEFICS, &signs);
                self.add(5, idx, g);
            }
        }
        if (s[5] - s[l9]).rem_euclid(3) == 0
            && (s[6] - s[l11]).rem_euclid(3) == 0
            && ((s[4] - s[ll]).rem_euclid(3) == 0 || (s[4] - s[l10]).rem_euclid(3) == 0)
        {
            self.add(5, 38, vec![5, 6, 4]);
        }
        let amsa9 = LORDS[self.d9[l9] as usize];
        if [l9, l10, amsa9].iter().all(|&p| self.d0(p) == 1) && s[l9] == s[l10] && s[l10] == s[amsa9] {
            self.add(5, 39, vec![l9, l10, amsa9]);
        }
        if self.d0(l5) == 8 && self.d0(l9) == 9 && self.d0(l10) == 4 {
            self.add(5, 40, vec![l5, l9, l10]);
        }
        if (s[1] - s[2]).rem_euclid(4) == 0 && (s[3] - s[2]).rem_euclid(4) == 0 {
            self.add(5, 41, vec![1, 2, 3]);
        }
        let amsa10 = LORDS[self.d9[l10] as usize];
        if exalt(amsa10) == s[amsa10] && self.d0(amsa10) == 9 && s[ll] == s[amsa10] {
            self.add(5, 42, vec![amsa10, ll]);
        }
        let (a6, a9) = (LORDS[self.d9[l6] as usize], LORDS[self.d9[l9] as usize]);
        if l % 3 == 1 && self.ra(0, l6) && s[a6] == s[1] && s[a9] == s[1] {
            self.add(5, 43, vec![l6, a6, a9, 1]);
        }
        if self.d0(l9) % 3 == 0 && self.strong(l9) && self.well(ll) {
            self.add(5, 44, vec![l9]);
        }
        if self.d0(l10) == 4
            && self.d0(4) % 3 == 0
            && s[1] == 4
            && ((s[4] - s[2]).rem_euclid(4) == 0 || (s[5] - s[2]).rem_euclid(4) == 0)
            && self.d0(3) == 10
        {
            self.add(5, 45, vec![l10, 5, 4, 1]);
        }
        for (idx, house) in [(46, 2), (47, 5), (48, 11)] {
            let amsa = LORDS[self.d9[self.lord(house)] as usize];
            if s[amsa] == s[l9] && exalt(amsa) == s[amsa] {
                // (5, 46) leaves the record's giver count as it was (a quirk kept for its results); two givers here
                self.add(5, idx, vec![amsa, l9]);
                break;
            }
        }
        let lord5 = LORDS[s[5] as usize];
        if [self.d0(4), self.d0(5), self.d0(6)].iter().all(|&d| d == 1 || d % 3 == 0 || d % 4 == 0)
            && (self.strong(5) || NATURAL_RELATIONS_9[4][lord5 - 1] == 2 || matches!(self.comp[4][lord5 - 1], 1 | 2))
        {
            self.add(5, 49, vec![4, 5, 6]);
        }
        if s[7] == exalt(7) && self.d0(7) % 3 == 0 && self.d0(5) % 3 == 0 && self.d0(6) % 3 == 0 {
            self.add(5, 50, vec![5, 6, 7]);
        }
        if self.d0(l2) == 9 && self.d0(l10) == 1 && self.d0(ll) == 10 && self.d0(l11) == 0 && l % 3 == 1 {
            self.add(5, 51, vec![l2, l10, ll, l11]);
        }
        if self.d0(l5) == 10 && self.d0(l11) == 4 && s[2] == s[l11] {
            self.add(5, 52, vec![l5, l11, 2]);
        }
        if self.d0(1) == 9 && self.d0(l10) == 2 && s[l10] == s[7] {
            self.add(5, 53, vec![1, l10, 7]);
        }
        if m12(s[1] - s[2]) == 1 && m12(s[4] - s[2]) == 2 && matches!(m12(s[5] - s[2]), 4 | 8) {
            self.add(5, 54, vec![2, 1, 4, 5]);
        }
    }

    fn kulavardhana(&mut self) {
        let s = self.s;
        if (1..8).all(|p| self.d0(p) == 4 || [s[2], s[1]].contains(&m12(s[p] + 8))) {
            self.add(5, 22, vec![]);
        }
    }

    fn other_3(&mut self) {
        let s = self.s;
        let upa = |y: &Yogas, p: usize| matches!(y.d0(p), 2 | 5 | 9 | 10);
        let nb = BENEFICS.iter().filter(|&&p| upa(self, p)).count();
        let nm = MALEFICS.iter().filter(|&&p| upa(self, p)).count();
        if nb == BENEFICS.len() || (nb > 2 && nm < nb) {
            let g = BENEFICS.iter().copied().filter(|&p| upa(self, p)).collect();
            self.add(5, 55, g);
        }
        let (ll, l10) = (self.lord(1), self.lord(10));
        if (self.d0(l10) - 6).rem_euclid(4) == 0 && s[1] == exalt(1) && self.d0(2) == 8 && self.ra(ll, 5) {
            self.add(5, 56, vec![l10, 1, 2, ll]);
        }
    }

    // --- group 6, raja yogas (BPHS 34.11-14, 39)
    fn raja(&mut self) {
        let (s, l) = (self.s, self.s[0]);
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for kona in [8usize, 4, 0] {
            let kl = self.lord(kona + 1);
            for kendra in [9usize, 0, 3, 6] {
                let dl = self.lord(kendra + 1);
                if dl == kl {
                    if kendra != 0 && kona != 0 {
                        self.add(6, 0, vec![dl]);
                    }
                    continue;
                }
                if !(s[dl] == s[kl]
                    || (graha_drishti(dl, s[dl], s[kl]) && graha_drishti(kl, s[kl], s[dl]))
                    || (LORDS[s[dl] as usize] == kl && LORDS[s[kl] as usize] == dl))
                {
                    continue;
                }
                let idx = if kendra == 0 && kona == 8 {
                    1
                } else if kendra == 9 && kona == 8 {
                    2
                } else {
                    if pairs.iter().any(|&(a, c)| (a == dl && c == kl) || (a == kl && c == dl)) {
                        continue;
                    }
                    3
                };
                if self.out.len() < MAX_YOGAS {
                    pairs.push((dl, kl));
                }
                self.add(6, idx, vec![dl, kl]);
            }
        }
        let (ak, pik, pk) = (self.k[0], self.k[4], self.k[5]);
        let (h_ak, h_pk, h_pik) = (self.d0(ak), self.d0(pk), self.d0(pik));
        if (matches!(h_ak, 0 | 4) && matches!(h_pk, 0 | 4)) || s[ak] == s[pk] {
            self.add(6, 4, vec![ak, pk]);
        }
        if (matches!(h_ak, 0 | 4) && matches!(h_pik, 0 | 4)) || s[ak] == s[pik] {
            self.add(6, 5, vec![ak, pik]);
        }
        let (hl, gl) = (s[14], s[15]);
        let assoc = |p: usize, x: i64| s[p] == x || LORDS[x as usize] == p || CO_LORDS[x as usize] == p || rasi_drishti(s[p], x);
        for p in 1..10 {
            let (a_l, a_h, a_g) = (assoc(p, l), assoc(p, hl), assoc(p, gl));
            if a_l && a_h && a_g {
                self.add(6, 6, vec![p]);
            } else if a_l && a_g {
                self.add(6, 7, vec![p]);
            } else if a_l && a_h {
                self.add(6, 8, vec![p]);
            }
        }
        self.raja_2(ak);
    }

    fn raja_2(&mut self, ak: usize) {
        let (s, b) = (self.s, self.occ[1]);
        let l9 = self.lord(9);
        if matches!(self.d0(l9), 0 | 4 | 6) && matches!(self.d0(ak), 0 | 4 | 6) {
            self.add(6, 9, vec![ak, l9]);
        }
        let ll = self.lord(1);
        let two_five = |x: i64| b[m12(x + 4) as usize] + 2 * b[m12(x + 1) as usize] > 2;
        if two_five(s[ak]) && two_five(s[ll]) {
            self.add(6, 10, vec![]);
        }
        let (hb, hm) = (self.hocc[1], self.hocc[4]);
        if [0, 3, 6, 9].iter().map(|&d| hb[d]).sum::<i64>() == BENEFICS.len() as i64
            && [2, 5, 10].iter().map(|&d| hm[d]).sum::<i64>() == MALEFICS.len() as i64
        {
            self.add(6, 11, vec![]);
        }
        let (l6, l8, l12) = (self.lord(6), self.lord(8), self.lord(12));
        let debils: Vec<usize> = [l6, l8, l12].iter().copied().filter(|&p| debil(p) == s[p]).collect();
        if self.strong(ll) && self.ra(0, ll) && !debils.is_empty() {
            let mut g = vec![ll];
            g.extend(debils);
            self.add(6, 12, g);
        }
        let l5 = self.lord(5);
        if (s[l5] == s[l9] || s[l5] == s[ll]) && matches!(self.d0(l5), 0 | 3 | 9) {
            self.add(6, 13, vec![]);
        }
        if s[l5] == s[l9] || s[l5] == m12(s[l9] + 6) {
            let idx = if self.ra(0, ll) { 14 } else { 15 };
            self.add(6, idx, vec![l5, l9]);
        }
        let high: Vec<usize> = (1..10).filter(|&p| s[p] == MOOLA[p] || s[p] == exalt(p)).collect();
        if high.len() > 3 {
            self.add(6, 16, high);
        }
        if matches!(self.d0(l6), 7 | 11) {
            self.add(6, 17, vec![l6]);
        }
        if matches!(self.d0(l8), 5 | 11) {
            self.add(6, 18, vec![l8]);
        }
        if matches!(self.d0(l12), 5 | 7) {
            self.add(6, 19, vec![l12]);
        }
        let tie = |p: usize, q: usize| s[p] == s[q] || s[p] == m12(s[q] + 6);
        if tie(l6, l8) && tie(l6, l12) {
            self.add(6, 20, vec![l6, l8, l12]);
        } else if tie(l6, l8) {
            self.add(6, 21, vec![l6, l8]);
        } else if tie(l6, l12) {
            self.add(6, 22, vec![l6, l12]);
        } else if tie(l8, l12) {
            self.add(6, 23, vec![l8, l12]);
        }
        let same: Vec<usize> = (1..10).filter(|&p| self.aspect_vargas.iter().all(|v| rasi_drishti(v[0], v[p]))).collect();
        if !same.is_empty() {
            self.add(6, 24, same);
        }
    }

    // --- group 7, raja sambandha (BPHS 40)
    fn sambandha(&mut self) {
        let (s, l) = (self.s, self.s[0]);
        let (amk, ak) = (self.k[1], self.k[0]);
        let (l10, ll) = (self.lord(10), self.lord(1));
        if s[amk] == s[l10] || rasi_drishti(s[amk], s[l10]) {
            self.add(7, 0, vec![amk, l10]);
        } else if s[ll] == s[l10] || rasi_drishti(s[ll], s[l10]) {
            self.add(7, 1, vec![ll, l10]);
        }
        let h_ak = self.d0(ak);
        if s[amk] == s[ak] {
            self.add(7, 2, vec![ak, amk]);
        }
        if s[amk] == exalt(amk) || owns(amk, s[amk]) {
            self.add(7, 3, vec![amk]);
        }
        if self.d0(amk) % 4 == 0 {
            self.add(7, 4, vec![amk]);
        }
        if m12(s[amk] - s[ak]) % 4 == 0 || (s[amk] - s[ak]).rem_euclid(3) == 0 {
            self.add(7, 5, vec![ak, amk]);
        }
        let al = s[59];
        if self.hocc[4][2] > 0 && self.hocc[4][5] > 0 && [al, s[ak]].iter().all(|&x| [2, 5].iter().all(|d| self.occ[4][m12(x + d) as usize] > 0)) {
            self.add(7, 6, vec![]);
        }
        let l9 = self.lord(9);
        if (s[ak] == exalt(ak) || owns(ak, s[ak])) && (h_ak % 4 == 0 || h_ak % 3 == 0) && rasi_drishti(s[l9], s[ak]) {
            self.add(7, 7, vec![ak, l9]);
        }
        let n = self.occ[1][s[ak] as usize];
        let with_benefic = (n > 1 && BENEFICS.contains(&ak)) || (n > 0 && MALEFICS.contains(&ak));
        if owns(ak, s[2]) && h_ak == 0 {
            if with_benefic {
                self.add(7, 8, vec![ak]);
            }
        } else {
            if matches!(h_ak, 4 | 6 | 8 | 9) && with_benefic {
                self.add(7, 9, vec![ak]);
            }
            if h_ak == 8 && s[67] == l {
                self.add(7, 10, vec![ak]);
            }
        }
        if self.d0(ll) == 9 && self.d0(l10) == 0 {
            self.add(7, 11, vec![ll, l10]);
        }
        let x5 = m12(s[ak] + 4);
        if s[2] == x5 && s[6] == x5 {
            self.add(7, 12, vec![2, 6]);
        }
        let l5 = self.lord(5);
        if s[ak] == s[l5] && (h_ak % 4 == 0 || h_ak % 3 == 0) {
            self.add(7, 13, vec![ak, l5]);
        }
        let h_ll = self.d0(ll);
        if s[ll] == s[l5] && (h_ll % 4 == 0 || h_ll % 3 == 0) {
            self.add(7, 14, vec![ll, l5]);
        }
    }

    // --- group 8, dhana (BPHS 41)
    fn dhana(&mut self) {
        let l = self.s[0] as usize;
        let [a, rest @ ..] = DHANA_5_11[l];
        if self.d0(a) + 1 == 5 && rest.iter().all(|&p| p == 0 || self.d0(p) + 1 == 11) {
            let mut g = vec![a];
            g.extend(rest.iter().copied().filter(|&p| p != 0));
            self.add(8, l, g);
        }
        let [a, rest @ ..] = DHANA_LAGNA[l];
        if self.d0(a) == 0 && rest.iter().all(|&p| p == 0 || self.ra(a, p)) {
            let mut g = vec![a];
            g.extend(rest.iter().copied().filter(|&p| p != 0));
            self.add(8, l + 12, g);
        }
    }

    // --- group 9, daridra (BPHS 42)
    fn daridra(&mut self) {
        let (s, l) = (self.s, self.s[0]);
        let [ll, l2, l5, l6, l9, l10, l12] = [1, 2, 5, 6, 9, 10, 12].map(|h| self.lord(h));
        let hit = |y: &Yogas, ps: &[usize]| ps.iter().any(|&p| y.maraka_on(s[p]));
        if self.d0(ll) == 11 && self.d0(l12) == 0 && hit(self, &[ll, l12]) {
            self.add(9, 0, vec![ll, l12]);
        }
        if self.d0(ll) == 5 && self.d0(l6) == 0 && hit(self, &[ll, l6]) {
            self.add(9, 1, vec![ll, l6]);
        }
        if self.d0(ll) == 7 && hit(self, &[ll]) && (self.d0(9) == 0 || s[2] == s[9]) {
            self.add(9, 2, vec![ll, 9]);
        }
        let n = self.occ[4][s[ll] as usize];
        if matches!(self.d0(ll), 5 | 7 | 11)
            && ((n > 0 && BENEFICS.contains(&ll)) || (n > 1 && MALEFICS.contains(&ll)))
            && (s[l2] == debil(l2) || NATURAL_RELATIONS_9[l2 - 1][LORDS[s[l2] as usize] - 1] == 4)
        {
            self.add(9, 3, vec![ll, l2]);
        }
        if self.d0(l5) == 5 && self.d0(l9) == 11 && hit(self, &[l5, l9]) {
            self.add(9, 4, vec![l5, l9]);
        }
        if self.hocc[4][0] > 1 && self.d0(l9) != 0 && self.d0(l10) != 0 && self.maraka_on(l) {
            let g = MALEFICS.iter().copied().filter(|&p| self.d0(p) == 0).collect();
            self.add(9, 5, g);
        }
    }

    // --- group 10, parivraja / pravrajya (BPHS 79.2-3)
    fn parivraja(&mut self) {
        let (s, l) = (self.s, self.s[0]);
        let (al, moon) = (s[59], s[2]);
        if moon == s[7] {
            if moon == al {
                self.add(10, 0, vec![7, 2]);
            } else if rasi_drishti(moon, al) {
                self.add(10, 1, vec![7, 2]);
            }
        }
        let l10 = self.lord(10);
        if self.occ[3][s[l10] as usize] > 4 && self.kk(l10) {
            self.add(10, 2, vec![l10]);
        }
        if self.lagna_degree > 27 && self.occ[1][l as usize] > 0 && self.kk(5) {
            let mut g = vec![5];
            g.extend(BENEFICS.iter().copied().filter(|&p| s[p] == l));
            self.add(10, 3, g);
        }
        if matches!(self.moon_d3, 9 | 10) && self.ra(2, 3) && self.ra(2, 7) {
            self.add(10, 4, vec![2, 7, 3]);
        }
        if matches!(self.d9[2], 0 | 7) && self.ra(2, 7) {
            self.add(10, 5, vec![2, 7]);
        }
        let disp = LORDS[moon as usize];
        if (1..7).all(|p| p == disp || !self.ra(disp, p)) && (disp == 7 || self.ra(disp, 7)) {
            self.add_x(10, 6, vec![disp], ASCETIC[disp]);
        }
    }

    fn find_all(&mut self, group: i64) {
        let group = if (0..=10).contains(&group) { group } else { 0 };
        let runs: [(i64, &[fn(&mut Yogas)]); 10] = [
            (1, &[Yogas::mahapurusha]),
            (2, &[Yogas::solar]),
            (3, &[Yogas::lunar]),
            (4, &[Yogas::nabhasa]),
            (5, &[Yogas::other, Yogas::other_2, Yogas::kulavardhana, Yogas::other_3]),
            (6, &[Yogas::raja]),
            (7, &[Yogas::sambandha]),
            (8, &[Yogas::dhana]),
            (9, &[Yogas::daridra]),
            (10, &[Yogas::parivraja]),
        ];
        for (g, checks) in runs {
            if group == 0 || group == g {
                for check in checks {
                    check(self);
                }
            }
        }
    }
}

/// Whole degrees of the lagna in its sign as utils.split_sign_dms gives them (seconds within 1e-4 of 60 carry).
fn lagna_degree(lon: f64) -> i64 {
    let d = crate::py::rem(lon, 30.0);
    let (deg, mins) = (d as i64, ((d - d.trunc()) * 60.0) as i64);
    let sec = (d - deg as f64 - mins as f64 / 60.0) * 3600.0;
    if 60.0 - sec < 1e-4 && mins + 1 == 60 {
        deg + 1
    } else {
        deg
    }
}

/// compute_chara_karakas with eight karakas: Sun .. Rahu by degrees in sign, highest first (a stable sort, as
/// Python's), as point indices.
fn karakas(deg: &[f64]) -> [usize; 8] {
    let mut order: Vec<usize> = (1..9).collect();
    order.sort_by(|&a, &b| deg[b].partial_cmp(&deg[a]).unwrap_or(std::cmp::Ordering::Equal));
    std::array::from_fn(|i| order[i])
}

/// chart_yogas: the yogas of a chart as the yogas view lists them. `group` 0 = all or 1 .. 10; `varga` the table
/// index (0 = D-1); `bhavas` (D-1 only): house placements by longitude and house lords from each cusp's sign (its
/// middle, or its start when the ascendant starts the 1st house). `special`: the Hora and Ghati Lagnas' longitudes.
pub fn chart_yogas(jc: &JChart, hora_lagna: f64, ghati_lagna: f64, lagna_lon: f64, group: i64, varga: usize,
                   bhavas: Option<&[Span]>, cusp_in_middle: bool) -> Vec<Value> {
    let bhava = bhavas.is_some_and(|b| !b.is_empty()) && varga == 0;
    let sg = jc.signs[varga];
    let rasi = jc.lons;
    let arudhas = SS::bhava_arudhas(&sg, &rasi, true, true);
    let mut s = [0i64; 68];
    s[..10].copy_from_slice(&sg);
    s[14] = jchart::varga(varga, hora_lagna);
    s[15] = jchart::varga(varga, ghati_lagna);
    s[59] = arudhas[0];
    s[67] = arudhas[8];
    let mut deg: Vec<f64> = rasi[..9].iter().map(|&x| crate::py::rem(x, 30.0)).collect();
    deg[8] = 30.0 - deg[8];
    let k = karakas(&deg);
    let (h, cusp): ([i64; 10], [i64; 12]) = match bhavas {
        Some(b) if bhava => (
            std::array::from_fn(|p| house_of(rasi[p], b) as i64),
            std::array::from_fn(|i| crate::py::floordiv(crate::py::rem(if cusp_in_middle { b[i].1 } else { b[i].0 }, 360.0), 30.0) as i64),
        ),
        _ => (std::array::from_fn(|p| m12(s[p] - s[0])), std::array::from_fn(|i| m12(s[0] + i as i64))),
    };
    let count = |m: &[usize], key: &dyn Fn(usize) -> i64, x: i64| m.iter().filter(|&&p| key(p) == x).count() as i64;
    let occ: Vec<[i64; 12]> = OCCUPANCY.iter().map(|m| std::array::from_fn(|x| count(m, &|p| s[p], x as i64))).collect();
    let hocc: Vec<[i64; 12]> = OCCUPANCY.iter().map(|m| std::array::from_fn(|d| count(m, &|p| h[p], d as i64))).collect();
    let mut y = Yogas {
        s,
        k,
        lagna_degree: lagna_degree(lagna_lon),
        comp: compound_relationships(&sg[1..10]),
        d1: jc.signs[0],
        d9: jc.signs[1],
        moon_d3: jc.signs[3][2],
        aspect_vargas: [0, 1, 2, 3, 11, 16].iter().map(|&i| jc.signs[i]).collect(),
        occ,
        h,
        cusp,
        hocc,
        out: Vec::new(),
    };
    y.find_all(group);
    y.out
        .iter()
        .map(|r| {
            let (name, definition, result) = CATALOGUE[r.group - 1][r.index];
            let givers_text = if r.group == 4 {
                NAABHASA_GIVERS.to_string()
            } else {
                r.givers.iter().map(|&p| GIVER_CODES[p]).collect::<Vec<_>>().join(", ")
            };
            let basis = basis_name(if bhava { BASIS[r.group - 1].as_bytes()[r.index] as char } else { 'r' });
            let places: Vec<Value> = r.givers.iter().filter(|&&p| p < 10).map(|&p| json!([GIVER_CODES[p], y.h[p] + 1, s[p]])).collect();
            json!({"group": r.group, "index": r.index, "type": GROUPS[r.group], "name": name,
                   "varga": format!("D-{}", jchart::VARGA_NUMBER[varga]), "givers": r.givers,
                   "givers_text": givers_text, "result": format!("{result}{}", r.extra), "definition": definition,
                   "basis": basis, "places": places})
        })
        .collect()
}
