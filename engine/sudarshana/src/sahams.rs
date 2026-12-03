//! The 36 sahamas of the main list (core_logic/sahams_library.py `saham_longitudes`; PVR 28.8, the method Tajika
//! Neelakanthi's; docs/SOURCES.md section 13): A - B + C by day, B - A + C at night unless the sahama keeps them, + 30
//! when the lagna is not on the arc from B forward to A.

use crate::py;

/// The main list's names, in its order (the reverse of [`SAHAMS`]' order).
pub const SAHAMA_NAMES: [&str; 36] = [
    "Labha", "Apamrityu", "Bandhana", "Jalapatana", "Satru", "Vyapara", "Jadya", "Preeti", "Sraddha", "Santapa", "Vivaha", "Karyasiddhi",
    "Vanik", "Paradara", "Artha", "Paradesa", "Mrityu", "Bandhu", "Sastra", "Kali", "Roga", "Karma", "Jeeva", "Putra", "Matru", "Rajya",
    "Pitru", "Gaurava", "Bhratru", "Samartha", "Asha", "Mahatmya", "Mitra", "Yasas", "Vidya", "Punya",
];

/// A term of a sahama's formula.
#[derive(Clone, Copy)]
enum T {
    /// a point: 0 lagna, 1 Sun .. 7 Saturn
    P(usize),
    /// a sahama found before it
    S(usize),
    /// the lagna + 30 x (n - 1)
    H(i64),
    /// the lord of the nth sign from the lagna
    L(i64),
    /// the lord of the Sun's sign
    LSun,
    /// a longitude
    F(f64),
}

use T::{F, H, L, LSun, P, S as Sa};

/// (A, B, C) of each sahama, in the order of the results (SAHAMA_NAMES reversed).
const SAHAMS: [(T, T, T); 36] = [
    (P(2), P(1), P(0)), (P(1), P(2), P(0)), (P(5), Sa(0), P(0)), (P(5), Sa(0), P(6)), (Sa(0), P(3), P(0)), (P(7), P(3), P(0)),
    (P(3), L(1), P(0)), (P(5), P(7), P(0)), (P(5), P(2), P(1)), (P(7), P(1), P(0)), (P(7), P(1), P(0)), (P(2), P(6), P(0)),
    (P(5), P(2), P(0)), (P(7), P(5), P(0)), (P(3), P(4), P(0)), (P(0), P(2), P(0)), (P(5), P(3), P(0)), (P(5), P(7), P(4)),
    (P(4), P(2), P(0)), (H(8), P(2), P(0)), (H(9), L(9), P(0)), (H(2), L(2), P(0)), (P(6), P(1), P(0)), (P(2), P(4), P(0)),
    (P(7), P(1), LSun), (P(6), P(7), P(0)), (P(7), P(2), H(6)), (P(6), P(3), P(0)), (Sa(17), Sa(0), P(0)), (P(3), P(7), P(4)),
    (P(3), P(7), P(0)), (P(3), P(7), P(0)), (F(105.0), P(7), P(0)), (Sa(0), P(7), P(0)), (H(8), P(3), P(0)), (H(11), L(11), P(0)),
];
/// The sahamas whose A and B are kept at night.
const NO_SWAP: [usize; 7] = [7, 15, 19, 20, 21, 30, 35];
/// Sign lords (BPHS 4.6-24), as point indices.
const LORDS: [usize; 12] = [3, 6, 4, 2, 1, 4, 6, 3, 5, 7, 7, 5];

fn sign_of(lon: f64) -> usize {
    (py::floordiv(lon, 30.0) as i64).rem_euclid(12) as usize
}

/// A sahama (PVR 28.8.1); Samartha (6) uses Jupiter - Mars when the lagna lord is Mars; Karyasiddhi (24) at night is
/// Saturn - Moon + the lord of the Moon's sign.
fn saham_longitude(i: usize, mut a: f64, mut b: f64, mut c: f64, lons: &[f64], is_day: bool) -> f64 {
    let lag = lons[0];
    if i == 6 && LORDS[sign_of(lag)] == 3 {
        (a, b, c) = (lons[5], lons[3], lag);
    }
    if i == 24 && !is_day {
        (b, c) = (lons[2], lons[LORDS[sign_of(lons[2])]]);
    } else if !NO_SWAP.contains(&i) && !is_day {
        (a, b) = (b, a);
    }
    let mut v = a - b + c;
    if !((lag <= a || a <= b) && (b <= lag || (a <= b && lag <= a))) {
        v += 30.0;
    }
    while v < 0.0 {
        v += 360.0;
    }
    while v >= 360.0 {
        v -= 360.0;
    }
    v
}

/// The 36 sahamas from `lons` (points 0 lagna .. 7 Saturn, sidereal rasi longitudes) and a day or night birth.
pub fn saham_longitudes(lons: &[f64], is_day: bool) -> Vec<f64> {
    let lag = lons[0];
    let mut out: Vec<f64> = Vec::with_capacity(36);
    for (i, &(a, b, c)) in SAHAMS.iter().enumerate() {
        let val = |x: T, out: &[f64]| match x {
            F(v) => v,
            P(p) => lons[p],
            Sa(n) => out[n],
            H(n) => py::rem(lag + 30.0 * (n - 1) as f64, 360.0),
            LSun => lons[LORDS[sign_of(lons[1])]],
            L(n) => lons[LORDS[(py::floordiv(lag, 30.0) as i64 + n - 1).rem_euclid(12) as usize]],
        };
        let (va, vb, vc) = (val(a, &out), val(b, &out), val(c, &out));
        out.push(saham_longitude(i, va, vb, vc, lons, is_day));
    }
    out
}
