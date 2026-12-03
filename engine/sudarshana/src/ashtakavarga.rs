//! The ashtakavarga of BPHS 66-69 (core_logic/ashtakavarga.py `ashtakavarga_tables`, `prastara_tables`; docs/SOURCES.md
//! section 10): the bindus (BPHS 66, the six cells where BJ 9 differs by Settings > Ashtakavarga), trikona sodhana
//! (BPHS 67), ekadhipatya sodhana (BPHS 68), the pindas (BPHS 69) and the samudaya ashtakavarga.

/// The bindu table: owner Lagna, Sun .. Saturn; contributor Lagna, Sun .. Saturn; a 1 at h is a bindu h+1 houses on.
const BINDUS: [[&str; 8]; 8] = [
    ["001001000110", "001101000111", "001001000111", "101001000110", "110101010110", "110111101110", "111110011000", "101101000110"],
    ["001101000111", "110100111110", "001001000110", "110100111110", "001011001111", "000011001010", "000001100001", "110100111110"],
    ["001001000110", "001001110110", "101001101110", "011011000110", "101110110110", "110100110110", "001110101110", "001011000010"],
    ["101001000110", "001011000110", "001001000010", "110100110110", "001011000010", "000001000111", "000001010011", "100100111110"],
    ["110101010110", "000011001011", "010101010110", "110100111110", "101011001111", "000001010011", "111110011010", "110100111110"],
    ["110111101110", "111100111110", "010010101010", "110100110110", "110111001110", "111100110110", "010011001110", "001011000001"],
    ["111110011010", "000000010011", "111110011011", "001101001011", "001011001010", "000010011110", "111110011110", "001110011110"],
    ["101101000110", "110100110110", "001001000010", "001011000111", "000001011111", "000011000011", "000001000011", "001011000010"],
];
/// The cells where BPHS 66 and BJ 9 differ: (owner, contributor, house index, the value with the option set).
const PARASARA_CELLS: [(usize, usize, usize, u8); 6] = [(2, 2, 8, 1), (2, 3, 8, 0), (2, 5, 1, 1), (2, 5, 11, 0), (6, 3, 3, 1), (6, 3, 4, 0)];
const RASI_MULT: [i64; 12] = [7, 10, 8, 4, 10, 5, 7, 8, 9, 5, 11, 12];
const GRAHA_MULT: [i64; 7] = [5, 5, 8, 5, 10, 7, 5];
const EKADHIPATYA_PAIRS: [(usize, usize); 5] = [(0, 7), (1, 6), (2, 5), (8, 11), (9, 10)];

/// The bindus of each owner's rows (BINDUS), the six disputed Parasara cells as `parasara` sets them.
pub fn table(parasara: &[bool; 6]) -> [[[u8; 12]; 8]; 8] {
    let mut t = [[[0u8; 12]; 8]; 8];
    for o in 0..8 {
        for c in 0..8 {
            for (h, ch) in BINDUS[o][c].bytes().enumerate() {
                t[o][c][h] = ch - b'0';
            }
        }
    }
    for (flag, &(o, c, h, when_set)) in parasara.iter().zip(PARASARA_CELLS.iter()) {
        t[o][c][h] = if *flag { when_set } else { 1 - when_set };
    }
    t
}

/// Ekadhipatya sodhana (BPHS 68) for the two signs of one lord.
fn ekadhipatya_pair(a: i64, b: i64, occ_a: i64, occ_b: i64) -> (i64, i64) {
    if a != 0 && b != 0 {
        if occ_a == 0 && occ_b == 0 {
            return if a == b { (0, 0) } else { (a.min(b), a.min(b)) };
        }
        if occ_a == 0 {
            return (if a <= b { 0 } else { b }, b);
        }
        if occ_b == 0 {
            return (a, if b <= a { 0 } else { a });
        }
    }
    (a, b)
}

/// The Prastara of each row: owner Lagna, Sun .. Saturn, 8 reference rows x 12 signs of 0 / 1.
pub fn prastara_tables(signs: &[i64], parasara: &[bool; 6], definition: i64) -> Vec<Vec<Vec<i64>>> {
    let t = table(parasara);
    let mut out = vec![vec![vec![0i64; 12]; 8]; 8];
    for o in 0..8 {
        for c in 0..8 {
            for h in 0..12 {
                if t[o][c][h] != 0 {
                    let s = ((h as i64 + signs[c]).rem_euclid(12)) as usize;
                    if definition != 0 {
                        out[o][c][s] = 1;
                    } else {
                        out[c][o][s] = 1;
                    }
                }
            }
        }
    }
    out
}

/// The ashtakavarga of one chart: `signs` of Lagna, Sun .. Saturn. bav (8 rows x 12), reduced (after the two sodhanas),
/// pindas (sodhya, rasi, graha per row) and sav (Sun .. Saturn; the lagna's row too with `eight_in_sav`, added by houses
/// from each planet with `bhava_driven_sav`).
pub struct Tables {
    pub bav: Vec<Vec<i64>>,
    pub reduced: Vec<Vec<i64>>,
    pub pindas: Vec<(i64, i64, i64)>,
    pub sav: Vec<i64>,
}

pub fn ashtakavarga_tables(signs: &[i64], parasara: &[bool; 6], definition: i64, bhava_driven_sav: bool, eight_in_sav: bool) -> Tables {
    let t = table(parasara);
    let mut bav = vec![vec![0i64; 12]; 8];
    for o in 0..8 {
        for c in 0..8 {
            for h in 0..12 {
                if t[o][c][h] != 0 {
                    let row = if definition != 0 { o } else { c };
                    bav[row][((h as i64 + signs[c]).rem_euclid(12)) as usize] += 1;
                }
            }
        }
    }
    let mut occ = [0i64; 12];
    for &s in &signs[1..8] {
        occ[s as usize] += 1;
    }
    let mut reduced = Vec::with_capacity(8);
    for row in &bav {
        let mut r = row.clone();
        for i in 0..4 {
            let tr = (r[i], r[i + 4], r[i + 8]);
            if tr.0 == tr.1 && tr.1 == tr.2 {
                r[i] = 0;
                r[i + 4] = 0;
                r[i + 8] = 0;
            } else {
                let m = tr.0.min(tr.1).min(tr.2);
                r[i] = tr.0 - m;
                r[i + 4] = tr.1 - m;
                r[i + 8] = tr.2 - m;
            }
        }
        for &(a, b) in &EKADHIPATYA_PAIRS {
            let (x, y) = ekadhipatya_pair(r[a], r[b], occ[a], occ[b]);
            r[a] = x;
            r[b] = y;
        }
        reduced.push(r);
    }
    let pindas = reduced.iter().map(|r| {
        let rasi: i64 = r.iter().zip(RASI_MULT.iter()).map(|(x, m)| x * m).sum();
        let graha: i64 = (0..7).map(|k| r[signs[k + 1] as usize] * GRAHA_MULT[k]).sum();
        (rasi + graha, rasi, graha)
    }).collect();
    let rows: Vec<usize> = (if eight_in_sav { 0 } else { 1 }..8).collect();
    let sav = (0..12i64).map(|s| {
        rows.iter().map(|&o| if bhava_driven_sav { bav[o][((s - signs[0] + signs[o]).rem_euclid(12)) as usize] } else { bav[o][s as usize] }).sum()
    }).collect();
    Tables { bav, reduced, pindas, sav }
}
