//! The tables of horoscope matching (core_logic/compatibility/tables.py; docs/SOURCES.md section 11): each sign's varna
//! and vashya, each star's yoni, gana and nadi, as the Ashta Kuta reads them and the Avakahada chakra prints them.

use crate::py::norm360;

/// By sign: 0 Brahmin (the watery signs), 1 Kshatriya (fiery), 2 Vaishya (earthy), 3 Shudra (airy).
pub const VARNA_BY_RASI: [usize; 12] = [1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0];
pub const VARNA_NAMES: [&str; 4] = ["Brahmin", "Kshatriya", "Vaishya", "Shudra"];
/// By sign: 0 quadruped, 1 human, 2 water, 3 forest beast, 4 insect (Sagittarius and Capricorn by their halves: see
/// [`vashya_class`]).
pub const VASHYA_BY_RASI: [usize; 12] = [0, 0, 1, 2, 3, 1, 1, 4, 0, 2, 1, 2];
pub const VASHYA_NAMES: [&str; 5] = ["Chatushpada", "Manava", "Jalachara", "Vanachara", "Keeta"];
pub const YONI_NAMES: [&str; 14] = ["Horse (Ashva)", "Elephant (Gaja)", "Sheep (Mesha)", "Serpent (Sarpa)", "Dog (Shvan)", "Cat (Marjara)",
                                    "Rat (Mushaka)", "Cow (Gau)", "Buffalo (Mahisha)", "Tiger (Vyaghra)", "Hare (Shashaka)", "Monkey (Vanara)",
                                    "Mongoose (Nakula)", "Lion (Simha)"];
pub const NAKSHATRA_YONI: [usize; 27] = [0, 1, 2, 3, 3, 4, 5, 2, 5, 6, 6, 7, 8, 9, 8, 9, 10, 10, 4, 11, 12, 11, 13, 0, 13, 7, 1];
pub const GANA_NAMES: [&str; 3] = ["Deva", "Manushya", "Rakshasa"];
pub const NAKSHATRA_GANA: [usize; 27] = [0, 1, 2, 1, 0, 1, 0, 0, 2, 2, 1, 1, 0, 2, 0, 2, 0, 2, 2, 1, 1, 0, 2, 2, 1, 1, 0];
pub const NADI_NAMES: [&str; 3] = ["Adi (Vata)", "Madhya (Pitta)", "Antya (Kapha)"];
/// The count snakes: Adi, Madhya, Antya, Antya, Madhya, Adi ..., so the middle nine run backward.
pub const NAKSHATRA_NADI: [usize; 27] = [0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2];

/// The Moon's vashya: Sagittarius is human to 15 degrees and quadruped after, Capricorn quadruped to 15 and watery after
/// (by the sign alone without a longitude: the defaults).
pub fn vashya_class(rasi: i64, lon: Option<f64>) -> usize {
    let r = rasi.rem_euclid(12);
    if let (Some(lon), true) = (lon, r == 8 || r == 9) {
        let first = crate::py::rem(norm360(lon), 30.0) < 15.0;
        return if r == 8 { usize::from(first) } else if first { 0 } else { 2 };
    }
    VASHYA_BY_RASI[r as usize]
}
/// Yoni points [bride's yoni][groom's yoni], the usual 14 x 14 table (the animals in YONI_NAMES' order)
pub const YONI_POINTS: [[i64; 14]; 14] = [
    [4, 2, 2, 3, 2, 2, 2, 1, 0, 1, 3, 3, 2, 1],
    [2, 4, 3, 3, 2, 2, 2, 2, 3, 1, 2, 3, 2, 0],
    [2, 3, 4, 2, 1, 2, 1, 3, 3, 1, 2, 0, 3, 1],
    [3, 3, 2, 4, 2, 1, 1, 1, 1, 2, 2, 2, 0, 2],
    [2, 2, 1, 2, 4, 2, 1, 2, 2, 1, 0, 2, 1, 1],
    [2, 2, 2, 1, 2, 4, 0, 2, 2, 1, 3, 3, 2, 1],
    [2, 2, 1, 1, 1, 0, 4, 2, 2, 2, 2, 2, 1, 2],
    [1, 2, 3, 1, 2, 2, 2, 4, 3, 0, 3, 2, 2, 1],
    [0, 3, 3, 1, 2, 2, 2, 3, 4, 1, 2, 2, 2, 1],
    [1, 1, 1, 2, 1, 1, 2, 0, 1, 4, 1, 1, 2, 1],
    [3, 2, 2, 2, 0, 3, 2, 3, 2, 1, 4, 2, 2, 1],
    [3, 3, 0, 2, 2, 3, 2, 2, 2, 1, 2, 4, 3, 2],
    [2, 2, 3, 0, 1, 2, 1, 2, 2, 2, 2, 3, 4, 2],
    [1, 0, 1, 2, 1, 1, 2, 1, 1, 1, 1, 2, 2, 4],
];
/// The eight kutas' points (of 36) tabulated for every pair of Moons: the 36 parts (27 nakshatras, 9 split where the rasi
/// changes), each pada of each nakshatra mapped to its part (nakshatra x 4 + pada)
pub const PADA_MATCH_PART: [usize; 108] = [0, 0, 0, 0, 1, 1, 1, 1, 2, 3, 3, 3, 4, 4, 4, 4, 5, 5, 6, 6, 7, 7, 7, 7, 8, 8, 8, 9, 10, 10, 10, 10, 11, 11, 11, 11, 12, 12, 12, 12, 13, 13, 13, 13, 14, 15, 15, 15, 16, 16, 16, 16, 17, 17, 18, 18, 19, 19, 19, 19, 20, 20, 20, 21, 22, 22, 22, 22, 23, 23, 23, 23, 24, 24, 24, 24, 25, 25, 25, 25, 26, 27, 27, 27, 28, 28, 28, 28, 29, 29, 30, 30, 31, 31, 31, 31, 32, 32, 32, 33, 34, 34, 34, 34, 35, 35, 35, 35];
pub const PADA_MATCH_POINTS: [[i64; 36]; 36] = [
    [28, 33, 28, 18, 21, 22, 26, 17, 18, 22, 31, 27, 21, 26, 17, 11, 9, 13, 22, 26, 22, 19, 26, 15, 13, 27, 24, 26, 24, 21, 21, 15, 16, 14, 24, 26],
    [34, 28, 29, 19, 22, 15, 18, 26, 26, 30, 23, 24, 21, 19, 28, 21, 19, 6, 14, 29, 22, 19, 17, 19, 20, 20, 27, 28, 26, 10, 10, 20, 24, 22, 16, 28],
    [27, 27, 28, 17, 9, 15, 19, 20, 21, 25, 26, 23, 17, 21, 22, 15, 15, 18, 27, 15, 19, 16, 20, 26, 24, 19, 14, 15, 10, 25, 25, 27, 19, 17, 19, 11],
    [18, 18, 19, 28, 19, 25, 16, 17, 18, 22, 23, 20, 19, 23, 24, 21, 21, 23, 22, 10, 14, 21, 25, 31, 20, 13, 9, 14, 10, 23, 29, 31, 23, 20, 22, 14],
    [23, 23, 10, 19, 28, 36, 27, 23, 23, 27, 26, 13, 12, 26, 28, 25, 26, 20, 19, 15, 9, 16, 30, 24, 14, 20, 11, 17, 18, 20, 26, 24, 30, 27, 26, 19],
    [22, 13, 15, 27, 34, 28, 20, 25, 23, 26, 19, 22, 21, 17, 25, 23, 27, 13, 10, 25, 17, 23, 22, 25, 15, 11, 18, 21, 24, 13, 19, 27, 29, 26, 17, 27],
    [27, 18, 21, 18, 25, 20, 28, 33, 31, 19, 10, 15, 24, 20, 28, 30, 34, 21, 14, 27, 19, 14, 11, 13, 23, 18, 24, 20, 25, 12, 13, 21, 23, 27, 17, 27],
    [19, 27, 21, 18, 24, 26, 34, 28, 25, 13, 20, 13, 23, 29, 22, 24, 24, 27, 20, 27, 20, 13, 17, 4, 16, 27, 27, 22, 22, 17, 18, 11, 16, 19, 27, 27],
    [19, 26, 22, 19, 23, 24, 32, 24, 28, 16, 23, 16, 22, 27, 21, 23, 24, 25, 18, 27, 21, 13, 20, 5, 13, 26, 27, 27, 23, 17, 18, 11, 17, 19, 27, 28],
    [21, 28, 23, 20, 24, 25, 19, 10, 14, 28, 35, 28, 15, 20, 14, 18, 18, 20, 20, 27, 20, 19, 26, 10, 8, 20, 21, 28, 27, 21, 12, 7, 11, 17, 25, 25],
    [30, 21, 26, 23, 24, 17, 10, 18, 21, 35, 28, 30, 18, 14, 23, 26, 27, 12, 11, 26, 21, 20, 19, 22, 17, 11, 22, 26, 25, 13, 4, 14, 18, 24, 18, 27],
    [25, 23, 22, 19, 12, 21, 13, 12, 15, 28, 28, 28, 15, 15, 17, 20, 20, 26, 25, 11, 16, 15, 20, 26, 22, 16, 8, 12, 13, 27, 18, 18, 12, 18, 20, 12],
    [21, 21, 17, 18, 11, 19, 22, 22, 21, 16, 18, 16, 28, 30, 26, 16, 16, 22, 25, 11, 17, 24, 26, 34, 24, 21, 11, 5, 4, 18, 24, 25, 18, 17, 18, 12],
    [27, 19, 21, 22, 25, 17, 20, 28, 27, 22, 16, 16, 30, 28, 34, 24, 22, 8, 11, 25, 19, 26, 24, 24, 19, 19, 27, 21, 18, 4, 11, 19, 24, 23, 16, 24],
    [18, 27, 22, 23, 27, 25, 28, 21, 21, 16, 25, 18, 26, 34, 28, 18, 16, 14, 17, 26, 17, 24, 32, 19, 10, 27, 28, 22, 20, 11, 18, 12, 16, 15, 26, 24],
    [13, 21, 16, 21, 25, 23, 30, 23, 23, 19, 28, 21, 17, 25, 19, 28, 25, 24, 16, 25, 16, 18, 27, 13, 15, 28, 29, 26, 25, 16, 16, 10, 14, 18, 29, 27],
    [11, 20, 16, 21, 26, 26, 33, 23, 23, 19, 28, 21, 17, 22, 17, 26, 28, 27, 19, 36, 17, 19, 26, 12, 14, 26, 27, 23, 24, 19, 19, 7, 14, 19, 27, 27],
    [13, 6, 19, 25, 20, 12, 19, 26, 24, 20, 12, 26, 23, 9, 15, 24, 27, 28, 20, 19, 26, 28, 11, 25, 28, 13, 21, 17, 19, 18, 18, 24, 18, 22, 11, 21],
    [22, 15, 28, 23, 20, 12, 13, 20, 18, 20, 12, 26, 25, 10, 17, 17, 20, 21, 28, 27, 34, 24, 7, 21, 28, 13, 21, 25, 27, 26, 20, 26, 20, 15, 4, 13],
    [27, 29, 17, 12, 16, 27, 27, 26, 26, 28, 28, 15, 13, 25, 25, 25, 27, 21, 28, 28, 20, 10, 23, 18, 23, 26, 18, 22, 23, 27, 21, 20, 25, 19, 20, 13],
    [22, 22, 20, 15, 10, 18, 19, 21, 21, 22, 21, 19, 17, 19, 18, 17, 18, 27, 34, 18, 28, 18, 17, 21, 28, 21, 13, 17, 17, 32, 26, 26, 22, 16, 13, 5],
    [16, 16, 14, 19, 14, 22, 13, 14, 14, 19, 18, 15, 21, 23, 21, 18, 19, 28, 23, 8, 17, 28, 27, 31, 23, 17, 9, 12, 12, 27, 27, 26, 22, 21, 18, 9],
    [24, 14, 19, 24, 27, 20, 11, 16, 21, 26, 18, 21, 24, 20, 29, 26, 27, 12, 7, 22, 17, 28, 28, 31, 16, 14, 22, 25, 26, 12, 12, 22, 24, 24, 18, 27],
    [12, 18, 24, 29, 22, 22, 13, 3, 6, 10, 20, 26, 31, 23, 16, 13, 12, 25, 20, 17, 20, 31, 30, 28, 15, 17, 17, 20, 20, 25, 25, 18, 11, 9, 21, 21],
    [12, 20, 24, 19, 13, 14, 21, 15, 12, 8, 17, 24, 25, 19, 9, 13, 13, 27, 27, 21, 27, 24, 26, 16, 28, 27, 25, 15, 15, 21, 25, 21, 11, 17, 25, 27],
    [27, 20, 19, 13, 20, 12, 18, 26, 26, 23, 13, 17, 21, 19, 27, 27, 26, 11, 11, 26, 19, 18, 18, 19, 27, 28, 34, 24, 23, 8, 15, 22, 29, 32, 23, 32],
    [25, 27, 14, 8, 11, 18, 24, 26, 26, 23, 24, 9, 11, 27, 28, 28, 27, 20, 20, 19, 12, 11, 25, 19, 25, 34, 28, 18, 15, 15, 22, 22, 28, 31, 32, 23],
    [28, 29, 16, 14, 17, 22, 20, 22, 22, 27, 28, 13, 6, 22, 23, 26, 25, 17, 24, 23, 16, 14, 28, 22, 16, 25, 19, 28, 25, 25, 17, 17, 23, 30, 32, 23],
    [27, 26, 13, 10, 17, 26, 23, 21, 23, 28, 26, 15, 17, 18, 20, 23, 25, 18, 25, 23, 16, 14, 28, 23, 17, 25, 15, 24, 28, 30, 20, 18, 23, 32, 31, 24],
    [20, 10, 26, 23, 20, 12, 8, 17, 17, 22, 13, 28, 18, 5, 12, 16, 18, 16, 24, 26, 30, 28, 14, 28, 21, 9, 16, 25, 21, 28, 18, 23, 21, 26, 15, 22],
    [20, 11, 26, 30, 27, 19, 10, 19, 19, 14, 5, 20, 25, 11, 19, 17, 21, 18, 19, 22, 25, 28, 12, 26, 29, 16, 13, 18, 21, 20, 28, 33, 28, 18, 7, 14],
    [15, 21, 28, 32, 25, 25, 18, 10, 10, 7, 15, 20, 26, 20, 13, 11, 8, 26, 26, 19, 26, 26, 21, 19, 22, 23, 23, 18, 18, 25, 33, 28, 19, 9, 17, 16],
    [18, 25, 20, 24, 31, 31, 24, 17, 17, 13, 20, 14, 19, 25, 17, 15, 17, 18, 19, 28, 21, 21, 27, 12, 15, 30, 29, 24, 25, 20, 27, 19, 28, 18, 23, 20],
    [14, 21, 16, 19, 26, 26, 25, 18, 18, 18, 25, 18, 16, 22, 14, 16, 18, 19, 12, 20, 14, 21, 27, 11, 15, 31, 30, 28, 30, 25, 17, 7, 16, 28, 33, 30],
    [24, 15, 18, 21, 25, 17, 16, 25, 27, 26, 19, 20, 17, 15, 25, 27, 26, 9, 3, 19, 12, 19, 20, 22, 24, 22, 31, 29, 29, 14, 6, 16, 21, 33, 28, 34],
    [25, 24, 11, 14, 17, 26, 25, 24, 25, 24, 27, 13, 12, 22, 22, 24, 26, 20, 13, 11, 5, 12, 27, 22, 27, 30, 21, 19, 22, 22, 14, 16, 18, 29, 33, 28],
];
/// Graha Maitri points between the Moon signs' lords [bride's lord][groom's lord], Sun .. Saturn (the usual table)
pub const MAITRI_LORDS: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
pub const MAITRI_POINTS: [[f64; 7]; 7] = [[5.0, 5.0, 5.0, 4.0, 5.0, 0.0, 0.0], [5.0, 5.0, 4.0, 1.0, 4.0, 0.5, 0.5], [5.0, 4.0, 5.0, 0.5, 5.0, 3.0, 0.5],
                                          [4.0, 1.0, 0.5, 5.0, 0.5, 5.0, 4.0], [5.0, 4.0, 5.0, 0.5, 5.0, 0.5, 3.0], [0.0, 0.5, 3.0, 5.0, 0.5, 5.0, 5.0],
                                          [0.0, 0.5, 0.5, 4.0, 3.0, 5.0, 5.0]];
/// Vashya points [bride][groom], out of 2 (symmetric; Leo with a quadruped a half, with a water sign 1)
pub const VASHYA_MATRIX: [[f64; 5]; 5] = [[2.0, 1.0, 1.0, 0.5, 1.0], [1.0, 2.0, 0.5, 0.0, 1.0], [1.0, 0.5, 2.0, 1.0, 1.0], [0.5, 0.0, 1.0, 2.0, 0.0],
                                          [1.0, 1.0, 1.0, 0.0, 2.0]];
/// Sworn mutual enmity in Yoni (0 points): Horse-Buffalo, Elephant-Lion, Sheep-Monkey, Serpent-Mongoose, Dog-Hare, Cat-Rat, Cow-Tiger
pub const SWORN_YONI_ENEMIES: [(usize, usize); 7] = [(0, 8), (1, 13), (2, 11), (3, 12), (4, 10), (5, 6), (7, 9)];
pub const RAJJU_NAMES: [&str; 5] = ["Pada (Feet)", "Kati (Waist)", "Nabhi (Navel)", "Kantha (Neck)", "Shiro (Head)"];
pub const NAKSHATRA_RAJJU: [usize; 27] = [0, 1, 2, 3, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 3, 2, 1, 0];
/// The piercing (vedha) pairs of stars, each both ways
pub const VEDHA_PAIRS: [(usize, usize); 15] = [(0, 17), (1, 16), (2, 15), (3, 14), (4, 13), (4, 22), (5, 12), (6, 21), (7, 20), (8, 19), (9, 26),
                                              (10, 25), (11, 24), (12, 23), (13, 22)];
pub const NAKSHATRA_NAMES: [&str; 27] = ["Ashwini", "Bharani", "Krittika", "Rohini", "Mrigashira", "Ardra", "Punarvasu", "Pushya", "Ashlesha", "Magha",
                                         "Purva Phalguni", "Uttara Phalguni", "Hasta", "Chitra", "Svati", "Vishakha", "Anuradha", "Jyeshtha", "Mula",
                                         "Purva Ashadha", "Uttara Ashadha", "Shravana", "Dhanishta", "Shatabhisha", "Purva Bhadrapada",
                                         "Uttara Bhadrapada", "Revati"];
pub const RASI_NAMES_EN: [&str; 12] = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius",
                                       "Pisces"];
pub const RASI_LORDS: [&str; 12] = ["Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Saturn", "Jupiter"];
/// Dasa Kuta's Vasya: the signs each sign attracts
const VASYA_SIGNS: [&[i64]; 12] = [&[4, 7], &[3, 6], &[5], &[7, 8], &[6], &[11, 2], &[9, 5], &[3], &[11], &[0, 10], &[0], &[9]];
const DASHA_LEVELS: [(f64, &str); 4] = [(6.5, "Excellent"), (4.5, "Good"), (3.0, "Average"), (0.0, "Low")];

use serde_json::{json, Map, Value};

use crate::aspects::natural_relationship as rel;

/// tables._ordinal: 1st, 2nd, 3rd, 4th .. 11th, 12th, 13th .. 21st.
pub fn ordinal(n: i64) -> String {
    let suf = if (11..=13).contains(&n.rem_euclid(100)) {
        "th"
    } else {
        match n.rem_euclid(10) {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{n}{suf}")
}

fn vedha(b: usize, g: usize) -> bool {
    VEDHA_PAIRS.iter().any(|&(x, y)| (x, y) == (b, g) || (y, x) == (b, g))
}

/// Varna Kuta (1 point): the groom's varna equal to or higher than the bride's.
pub fn varna_kuta(b_rasi: i64, g_rasi: i64) -> Value {
    let (b, g) = (VARNA_BY_RASI[b_rasi.rem_euclid(12) as usize], VARNA_BY_RASI[g_rasi.rem_euclid(12) as usize]);
    let (points, status) = if g <= b { (1.0, "Favorable (Groom Varna is equal or superior)") } else { (0.0, "Unfavorable (Varna Anuloma deficit)") };
    json!({"kuta": "Varna", "max_points": 1.0, "obtained_points": points, "bride_varna": VARNA_NAMES[b], "groom_varna": VARNA_NAMES[g], "status": status})
}

/// Vashya Kuta (2 points); with the Moons' longitudes Sagittarius and Capricorn split at 15 degrees.
pub fn vashya_kuta(b_rasi: i64, g_rasi: i64, b_lon: Option<f64>, g_lon: Option<f64>) -> Value {
    let (b, g) = (vashya_class(b_rasi, b_lon), vashya_class(g_rasi, g_lon));
    let points = VASHYA_MATRIX[b][g];
    json!({"kuta": "Vashya", "max_points": 2.0, "obtained_points": points, "bride_vashya": VASHYA_NAMES[b], "groom_vashya": VASHYA_NAMES[g],
           "status": if points >= 1.0 { "Favorable" } else { "Weak" }})
}

/// Tara (Dina) Kuta (3 points): 1.5 each way for an auspicious tara (2, 4, 6, 8, 9); the 1st, 10th or 19th star full.
pub fn tara_kuta(b_nak: i64, g_nak: i64) -> Value {
    let tara = |d: i64| match d % 9 {
        0 => 9,
        t => t,
    };
    let (bg, gb) = (tara((g_nak - b_nak).rem_euclid(27) + 1), tara((b_nak - g_nak).rem_euclid(27) + 1));
    let good = |t: i64| [2, 4, 6, 8, 9].contains(&t);
    let p1 = if good(bg) { 1.5 } else { 0.0 };
    let p2 = if good(gb) { 1.5 } else { 0.0 };
    let total = if bg == 1 { 3.0 } else { p1 + p2 };
    json!({"kuta": "Tara", "max_points": 3.0, "obtained_points": total, "bride_to_groom_tara": bg, "groom_to_bride_tara": gb,
           "status": if total == 3.0 { "Excellent" } else if total == 1.5 { "Average" } else { "Inauspicious" }})
}

/// Yoni Kuta (4 points): the 14 animals and their enmities.
pub fn yoni_kuta(b_nak: i64, g_nak: i64) -> Value {
    let (b, g) = (NAKSHATRA_YONI[b_nak.rem_euclid(27) as usize], NAKSHATRA_YONI[g_nak.rem_euclid(27) as usize]);
    let points = YONI_POINTS[b][g] as f64;
    let sworn = SWORN_YONI_ENEMIES.iter().any(|&(x, y)| (x, y) == (b, g) || (y, x) == (b, g));
    let status = if b == g {
        "Same Yoni (Perfect Physical Harmony)"
    } else if sworn {
        "Sworn Enmity (Severe Yoni Dosha)"
    } else if points >= 3.0 {
        "Friendly Yonis"
    } else if points == 2.0 {
        "Neutral Yonis"
    } else {
        "Inimical Yonis"
    };
    json!({"kuta": "Yoni", "max_points": 4.0, "obtained_points": points, "bride_yoni": YONI_NAMES[b], "groom_yoni": YONI_NAMES[g], "status": status})
}

/// Graha Maitri Kuta (5 points): the friendship of the Moon signs' lords.
pub fn graha_maitri_kuta(b_rasi: i64, g_rasi: i64) -> Value {
    let (bl, gl) = (RASI_LORDS[b_rasi.rem_euclid(12) as usize], RASI_LORDS[g_rasi.rem_euclid(12) as usize]);
    let ix = |p: &str| MAITRI_LORDS.iter().position(|x| *x == p).unwrap_or(0);
    let points = MAITRI_POINTS[ix(bl)][ix(gl)];
    let status = if bl == gl {
        "Same Sign Lord (Perfect Psychological Harmony)".to_string()
    } else {
        format!("{} / {} Relationship", rel(bl, gl), rel(gl, bl))
    };
    json!({"kuta": "Graha Maitri", "max_points": 5.0, "obtained_points": points, "bride_lord": bl, "groom_lord": gl, "status": status})
}

/// Gana Kuta (6 points): Deva, Manushya, Rakshasa.
pub fn gana_kuta(b_nak: i64, g_nak: i64) -> Value {
    let (b, g) = (NAKSHATRA_GANA[b_nak.rem_euclid(27) as usize], NAKSHATRA_GANA[g_nak.rem_euclid(27) as usize]);
    let (points, status) = match (b, g) {
        _ if b == g => (6.0, format!("Both {} (Excellent)", GANA_NAMES[b])),
        (1, 0) => (6.0, "Manushya Bride - Deva Groom (Excellent)".to_string()),
        (0, 1) => (5.0, "Deva Bride - Manushya Groom (Good)".to_string()),
        (2, 0) => (0.0, "Rakshasa Bride - Deva Groom (Severe Gana Dosha)".to_string()),
        (2, 1) => (0.0, "Rakshasa Bride - Manushya Groom (Severe Gana Dosha)".to_string()),
        (0, 2) => (1.0, "Deva Bride - Rakshasa Groom (Partial Gana Dosha)".to_string()),
        _ => (0.0, "Manushya Bride - Rakshasa Groom (Gana Dosha)".to_string()),
    };
    json!({"kuta": "Gana", "max_points": 6.0, "obtained_points": points, "bride_gana": GANA_NAMES[b], "groom_gana": GANA_NAMES[g], "status": status})
}

/// Bhakoota Kuta (7 points): the 2/12, 6/8 and 9/5 doshas; the same lord or friendly lords cancel it in words, not points.
pub fn bhakoota_kuta(b_rasi: i64, g_rasi: i64) -> Value {
    let (b, g) = (b_rasi.rem_euclid(12), g_rasi.rem_euclid(12));
    let (d1, d2) = ((g - b).rem_euclid(12) + 1, (b - g).rem_euclid(12) + 1);
    let pair = (d1.min(d2), d1.max(d2));
    let is_dosha = [(2, 12), (6, 8), (5, 9)].contains(&pair);
    let (bl, gl) = (RASI_LORDS[b as usize], RASI_LORDS[g as usize]);
    let (mut cancelled, mut reason) = (false, String::new());
    if is_dosha {
        if bl == gl {
            cancelled = true;
            reason = format!("Cancelled: Same ruling lord ({bl})");
        } else {
            let (r1, r2) = (rel(bl, gl), rel(gl, bl));
            if ["Friend", "Neutral"].contains(&r1) && ["Friend", "Neutral"].contains(&r2) {
                cancelled = true;
                reason = format!("Cancelled: Friendly/Neutral lords ({bl} & {gl})");
            }
        }
    }
    let (points, status) = if !is_dosha {
        (7.0, format!("Favorable {}/{} Placement", pair.0, pair.1))
    } else if cancelled {
        (0.0, format!("Bhakoota Dosha ({}/{}), but {}", pair.0, pair.1, reason.to_lowercase()))
    } else {
        (0.0, format!("Bhakoota Dosha Active ({}/{} Inauspicious)", pair.0, pair.1))
    };
    json!({"kuta": "Bhakoota", "max_points": 7.0, "obtained_points": points, "placement": format!("{}/{}", pair.0, pair.1), "has_dosha": is_dosha,
           "is_cancelled": cancelled, "cancellation_reason": reason, "status": status})
}

/// Nadi Kuta (8 points): the same nadi is the dosha; the same star in two signs, the same sign with two stars and six
/// stars cancel it in words.
pub fn nadi_kuta(b_nak: i64, g_nak: i64, b_rasi: i64, g_rasi: i64) -> Value {
    let (bn, gn) = (b_nak.rem_euclid(27), g_nak.rem_euclid(27));
    let (bs, gs) = (b_rasi.rem_euclid(12), g_rasi.rem_euclid(12));
    let (b, g) = (NAKSHATRA_NADI[bn as usize], NAKSHATRA_NADI[gn as usize]);
    let (points, status, has_dosha, cancelled, reason);
    if b != g {
        (points, has_dosha, cancelled, reason) = (8.0, false, false, String::new());
        status = format!("Different Nadis ({} & {}) - Fully Auspicious", NADI_NAMES[b], NADI_NAMES[g]);
    } else {
        has_dosha = true;
        points = 0.0;
        (cancelled, reason) = if bn == gn && bs != gs {
            (true, "Cancelled: Same nakshatra in different rasis".to_string())
        } else if bs == gs && bn != gn {
            (true, "Cancelled: Different nakshatras in the same rasi".to_string())
        } else if [3, 4, 5, 6, 7, 21].contains(&bn) {
            (true, format!("Cancelled: Special classical exemption for {}", NAKSHATRA_NAMES[bn as usize]))
        } else {
            (false, String::new())
        };
        status = if cancelled {
            format!("Nadi Dosha ({}), but {}", NADI_NAMES[b], reason.to_lowercase())
        } else {
            format!("Severe Nadi Dosha ({} identical)", NADI_NAMES[b])
        };
    }
    json!({"kuta": "Nadi", "max_points": 8.0, "obtained_points": points, "bride_nadi": NADI_NAMES[b], "groom_nadi": NADI_NAMES[g], "has_dosha": has_dosha,
           "is_cancelled": cancelled, "cancellation_reason": reason, "status": status})
}

/// The ancillary kutas: Mahendra, Stree Deergha (beyond 9 stars), Rajju (the same cord) and Vedha.
pub fn ancillary_kootas(b_nak: i64, g_nak: i64) -> Value {
    let (b, g) = (b_nak.rem_euclid(27) as usize, g_nak.rem_euclid(27) as usize);
    let dist = (g as i64 - b as i64).rem_euclid(27) + 1;
    let mahendra = [4, 7, 10, 13, 16, 19, 22, 25].contains(&dist);
    let stree = dist > 9;
    let (br, gr) = (NAKSHATRA_RAJJU[b], NAKSHATRA_RAJJU[g]);
    let v = vedha(b, g);
    json!({
        "mahendra_kuta": {"is_present": mahendra, "status": if mahendra { "Auspicious for Progeny & Wealth" } else { "Neutral" }},
        "stree_deergha": {"is_present": stree, "distance_nakshatras": dist, "status": if stree { "Favorable (> 9 nakshatras)" } else { "Short Distance" }},
        "rajju_kuta": {"is_compatible": br != gr, "bride_rajju": RAJJU_NAMES[br], "groom_rajju": RAJJU_NAMES[gr],
                       "status": if br != gr { "Safe (Different Rajjus)".to_string() } else { format!("Rajju Dosha on {}", RAJJU_NAMES[br]) }},
        "vedha_kuta": {"is_afflicted": v, "status": if v { "Severe Vedha Obstruction" } else { "No Vedha Obstruction" }},
    })
}

/// Dasa Kuta, South India's ten poruthams: each Uttama 1, Madhyama a half or Adhama 0, of 10, counting from the girl's star
/// or sign to the boy's.
pub fn dashakoota(b_nak: i64, g_nak: i64, b_rasi: i64, g_rasi: i64) -> Value {
    let (b, g, br, gr) = (b_nak.rem_euclid(27) as usize, g_nak.rem_euclid(27) as usize, b_rasi.rem_euclid(12), g_rasi.rem_euclid(12));
    let n = (g as i64 - b as i64).rem_euclid(27) + 1; // the boy's star counted from the girl's
    let mut out: Vec<Value> = Vec::new();
    let mut add = |name: &str, grade: &str, why: String, girl: &str, boy: &str| {
        let points = match grade {
            "Uttama" => 1.0,
            "Madhyama" => 0.5,
            _ => 0.0,
        };
        out.push(json!({"kuta": name, "grade": grade, "points": points, "status": why, "girl": girl, "boy": boy}));
    };
    let r = n % 9;
    let even = [0, 2, 4, 6, 8].contains(&r);
    let from_girl = || if n == 1 { "Same star".to_string() } else { format!("{} star from the girl's", ordinal(n)) };
    add("Dina", if n == 1 { "Madhyama" } else if even { "Uttama" } else { "Adhama" },
        if n == 1 { "Same star".to_string() } else { format!("{} star from the girl's ({})", ordinal(n), if even { "good" } else { "janma, vipat, pratyak or naidhana tara" }) },
        "", "");
    let (bg, gg) = (NAKSHATRA_GANA[b], NAKSHATRA_GANA[g]);
    add("Gana", if bg == gg || (bg, gg) == (0, 1) { "Uttama" } else if (bg, gg) == (1, 0) { "Madhyama" } else { "Adhama" },
        format!("Girl {}, boy {}", GANA_NAMES[bg], GANA_NAMES[gg]), GANA_NAMES[bg], GANA_NAMES[gg]);
    add("Mahendra", if [4, 7, 10, 13, 16, 19, 22, 25].contains(&n) { "Uttama" } else { "Adhama" }, from_girl(), "", "");
    add("Stree Deergha", if n > 13 { "Uttama" } else if n >= 7 { "Madhyama" } else { "Adhama" },
        format!("{} (beyond 13th good, 7th to 13th middling)", from_girl()), "", "");
    let (yb, yg) = (NAKSHATRA_YONI[b], NAKSHATRA_YONI[g]);
    let y = YONI_POINTS[yb][yg];
    add("Yoni", if y >= 3 { "Uttama" } else if y == 2 { "Madhyama" } else { "Adhama" }, format!("{} / {}", YONI_NAMES[yb], YONI_NAMES[yg]), YONI_NAMES[yb],
        YONI_NAMES[yg]);
    let bk = bhakoota_kuta(br, gr);
    let (has, canc) = (bk["has_dosha"].as_bool().unwrap_or(false), bk["is_cancelled"].as_bool().unwrap_or(false));
    add("Rasi", if !has { "Uttama" } else if canc { "Madhyama" } else { "Adhama" },
        format!("{} from each other{}", bk["placement"].as_str().unwrap_or(""), if canc { " (lords friendly)" } else { "" }), "", "");
    let (bl, gl) = (RASI_LORDS[br as usize], RASI_LORDS[gr as usize]);
    let mut rels: Vec<&str> = if bl != gl { vec![rel(bl, gl), rel(gl, bl)] } else { vec!["Friend"] };
    rels.sort();
    rels.dedup();
    let grade = if rels.contains(&"Enemy") { "Adhama" } else if rels == ["Friend"] { "Uttama" } else { "Madhyama" };
    add("Rasyadhipati", grade,
        format!("{bl} / {gl}{}", if bl == gl { ": the same lord".to_string() } else { format!(": {}", rels.join(" / ").to_lowercase()) }), bl, gl);
    let vasya = VASYA_SIGNS[br as usize].contains(&gr) || VASYA_SIGNS[gr as usize].contains(&br);
    add("Vasya", if vasya { "Uttama" } else { "Adhama" },
        format!("{} / {}{}", RASI_NAMES_EN[br as usize], RASI_NAMES_EN[gr as usize], if vasya { " attract each other" } else { "" }),
        RASI_NAMES_EN[br as usize], RASI_NAMES_EN[gr as usize]);
    let (rb, rg) = (NAKSHATRA_RAJJU[b], NAKSHATRA_RAJJU[g]);
    add("Rajju", if rb == rg { "Adhama" } else { "Uttama" },
        if rb == rg { format!("Both {}: rajju dosha", RAJJU_NAMES[rb]) } else { format!("{} / {}", RAJJU_NAMES[rb], RAJJU_NAMES[rg]) }, RAJJU_NAMES[rb],
        RAJJU_NAMES[rg]);
    let v = vedha(b, g);
    add("Vedha", if v { "Adhama" } else { "Uttama" }, (if v { "The stars pierce each other" } else { "No vedha" }).to_string(), "", "");
    let score = crate::py::sum(out.iter().map(|k| k["points"].as_f64().unwrap_or(0.0)));
    let level = DASHA_LEVELS.iter().find(|(least, _)| score >= *least).map_or("Low", |x| x.1);
    json!({"score": score, "max_score": 10.0, "level": level, "kutas": out, "rajju_dosha": rb == rg, "vedha_dosha": v})
}

/// Mars in these bhavas from the lagna, the Moon or Venus (the common rule, with the 2nd as in the south)
const KUJA_HOUSES: [i64; 6] = [1, 2, 4, 7, 8, 12];
/// strongest first
const KUJA_REFS: [&str; 3] = ["Venus", "Moon", "Lagna"];
/// Jupiter touches Mars only within the smaller of their Tajika deeptamsas (Ma 8, Ju 9)
const KUJA_ORB: f64 = 8.0;

/// compatibility.evaluate_kuja_dosha: Mars in bhavas 1, 2, 4, 7, 8 or 12 from Venus, the Moon or the lagna (by the cusps
/// with `mars_bhavas`, else by sign), and its cancellations: Mars's dignity, its sign in certain bhavas, Jupiter with it
/// or aspecting it within the orb.
pub fn kuja_dosha(lons: &[(&str, f64)], lagna_lon: f64, mars_bhavas: Option<&[(&str, i64)]>, aspect_parasara: bool) -> Value {
    let get = |p: &str| lons.iter().find(|(n, _)| *n == p).map(|x| x.1);
    let Some(mars) = get("Mars") else { return json!({"has_kuja_dosha": false, "reason": "Mars longitude not provided"}) };
    let sign_of = |x: f64| crate::py::index(crate::py::norm360(x), 30.0);
    let mars_sign = sign_of(mars);
    let by_sign = |r: f64| (mars_sign - sign_of(r)).rem_euclid(12) + 1;
    let houses: Vec<(&str, i64)> = match mars_bhavas.filter(|m| !m.is_empty()) {
        Some(m) => KUJA_REFS.iter().map(|r| (*r, m.iter().find(|(n, _)| n == r).map_or(0, |x| x.1))).collect(),
        None => vec![("Lagna", by_sign(lagna_lon)), ("Moon", by_sign(get("Moon").unwrap_or(lagna_lon))), ("Venus", by_sign(get("Venus").unwrap_or(lagna_lon)))],
    };
    let house = |r: &str| houses.iter().find(|(n, _)| *n == r).map_or(0, |x| x.1);
    let from_lagna = house("Lagna");
    let afflictions: Vec<String> = KUJA_REFS.iter().filter(|r| KUJA_HOUSES.contains(&house(r))).map(|r| format!("{r} (Bhava {})", house(r))).collect();
    let has_dosha = !afflictions.is_empty();
    let mut cancel: Vec<Value> = Vec::new();
    let dig = crate::natal::graha_dignity("Mars", mars);
    if ["Own Sign", "Moolatrikona", "Exalted"].contains(&dig) {
        let what = if dig == "Exalted" { "exalted".to_string() } else { dig.to_lowercase() };
        cancel.push(json!({"kind": "dignity", "dig": dig, "text": format!("Mars {what}")}));
    }
    let rule = match (from_lagna, mars_sign) {
        (1, 0) => Some("Aries in the 1st"),
        (4, 7) => Some("Scorpio in the 4th"),
        (7, 9) => Some("Capricorn in the 7th"),
        (8, 4) => Some("Leo in the 8th"),
        (8, 10) => Some("Aquarius in the 8th"),
        (12, 8) => Some("Sagittarius in the 12th"),
        _ => None,
    };
    if let Some(r) = rule {
        cancel.push(json!({"kind": "sign", "text": format!("Mars in {r}")}));
    }
    if let Some(jup) = get("Jupiter") {
        let d = crate::py::norm360(mars - jup); // Mars this far ahead of Jupiter
        let off = |a: f64| (crate::py::rem(d - a + 180.0, 360.0) - 180.0).abs();
        if off(0.0) <= KUJA_ORB {
            cancel.push(json!({"kind": "yuti", "deg": crate::py::round(off(0.0), 1), "text": format!("Jupiter with Mars, {:.1}° apart", off(0.0))}));
        }
        for (n, a) in [(5, 120.0), (7, 180.0), (9, 240.0)] {
            if off(a) <= KUJA_ORB {
                let pct = crate::shadbala::aspect_value(d, 5, aspect_parasara).round_ties_even() as i64;
                cancel.push(json!({"kind": "drishti", "aspect": n, "pct": pct, "deg": crate::py::round(off(a), 1),
                                   "text": format!("Jupiter's {n}th aspect on Mars, {pct}% ({:.1}° from exact)", off(a))}));
            }
        }
    }
    let cancellations: Vec<Value> = cancel.iter().map(|c| c["text"].clone()).collect();
    let is_cancelled = !cancellations.is_empty();
    let houses_json: Map<String, Value> = houses.iter().map(|(n, h)| (n.to_string(), json!(h))).collect();
    json!({
        "has_kuja_dosha": has_dosha, "is_cancelled": is_cancelled, "houses": houses_json,
        "basis": if mars_bhavas.is_some_and(|m| !m.is_empty()) { "bhava" } else { "sign" },
        "affliction_sources": afflictions, "cancellations": cancellations, "cancel": cancel,
        "intensity": if !has_dosha { "None" } else if is_cancelled { "Neutralized" } else if afflictions.len() >= 2 { "High" } else { "Moderate" },
        "status": if !has_dosha { "No Kuja Dosha".to_string() } else if is_cancelled { "Kuja Dosha Cancelled".to_string() }
                  else { format!("Active Kuja Dosha from {}", afflictions.join(", ")) },
    })
}

/// One side of compatibility.evaluate_horoscope_matching: the Moon, and for Kuja dosha the chart's longitudes, lagna and
/// Mars's bhavas.
pub struct Side<'a> {
    pub moon: f64,
    pub chart: Option<(&'a [(&'a str, f64)], f64)>,
    pub mars_bhavas: Option<&'a [(&'a str, i64)]>,
    pub aspect_parasara: bool,
    pub name: Option<&'a str>,
}

/// compatibility.evaluate_horoscope_matching: the Ashta Kuta (of 36), the ancillary kutas, Dasa Kuta and Kuja dosha.
pub fn horoscope_matching(bride: &Side, groom: &Side) -> Value {
    let span = 360.0 / 27.0;
    let (bl, gl) = (crate::py::norm360(bride.moon), crate::py::norm360(groom.moon));
    let (bn, gn) = (crate::py::index(bl, span), crate::py::index(gl, span));
    let (br, gr) = (crate::py::index(bl, 30.0), crate::py::index(gl, 30.0));
    let kutas = [("varna", varna_kuta(br, gr)), ("vashya", vashya_kuta(br, gr, Some(bl), Some(gl))), ("tara", tara_kuta(bn, gn)), ("yoni", yoni_kuta(bn, gn)),
                 ("graha_maitri", graha_maitri_kuta(br, gr)), ("gana", gana_kuta(bn, gn)), ("bhakoota", bhakoota_kuta(br, gr)), ("nadi", nadi_kuta(bn, gn, br, gr))];
    let pts = |k: usize| kutas[k].1["obtained_points"].as_f64().unwrap_or(0.0);
    let total = pts(0) + pts(1) + pts(2) + pts(3) + pts(4) + pts(5) + pts(6) + pts(7);
    // the usual bands (31+ excellent, 21-30 very good, 17-20 middling); a Bhakoota dosha keeps it from excellent
    let level = if total >= 31.0 && pts(6) != 0.0 {
        "Excellent"
    } else if total >= 21.0 {
        "Very Good"
    } else if total >= 17.0 {
        "Middling"
    } else {
        "Inauspicious"
    };
    let kuja = |s: &Side| match s.chart {
        Some((lons, lagna)) => kuja_dosha(lons, lagna, s.mars_bhavas, s.aspect_parasara),
        None => json!({"status": "Not calculated"}),
    };
    let (bk, gk) = (kuja(bride), kuja(groom));
    let mut balance = "Unknown";
    if bk.get("has_kuja_dosha").is_some() && gk.get("has_kuja_dosha").is_some() {
        let active = |k: &Value| k["has_kuja_dosha"].as_bool().unwrap_or(false) && !k["is_cancelled"].as_bool().unwrap_or(false);
        balance = match (active(&bk), active(&gk)) {
            (true, true) => "Balanced (Both partners have active Kuja Dosha)",
            (false, false) => "Harmonious (Neither partner has active Kuja Dosha)",
            (true, false) => "Imbalanced (Bride has active Kuja Dosha)",
            (false, true) => "Imbalanced (Groom has active Kuja Dosha)",
        };
    }
    let breakdown: Map<String, Value> = kutas.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    json!({
        "gunanka_score": crate::py::round(total, 1), "max_score": 36.0, "match_level": level,
        "bride": {"name": bride.name.unwrap_or("Bride"), "moon_rasi": RASI_NAMES_EN[br as usize], "nakshatra": NAKSHATRA_NAMES[bn as usize]},
        "groom": {"name": groom.name.unwrap_or("Groom"), "moon_rasi": RASI_NAMES_EN[gr as usize], "nakshatra": NAKSHATRA_NAMES[gn as usize]},
        "ashta_kuta_breakdown": breakdown,
        "ancillary_kootas": ancillary_kootas(bn, gn),
        "dashakoota": dashakoota(bn, gn, br, gr),
        "kuja_dosha": {"bride": bk, "groom": gk, "balance_status": balance},
    })
}

/// The table's score for two Moons (nakshatra 0..26, pada 0..3): row the first chart's part, column the second's
/// (`swap` exchanges them).
pub fn pada_match_points(nak_a: usize, pada_a: usize, nak_b: usize, pada_b: usize, swap: bool) -> i64 {
    let (a, b) = (PADA_MATCH_PART[nak_a * 4 + pada_a], PADA_MATCH_PART[nak_b * 4 + pada_b]);
    if swap { PADA_MATCH_POINTS[b][a] } else { PADA_MATCH_POINTS[a][b] }
}

/// The level of a Horoscope Matching Score.
pub fn pada_match_level(points: i64) -> &'static str {
    if points >= 31 {
        "Excellent"
    } else if points >= 26 {
        "Good"
    } else if points >= 22 {
        "Fair"
    } else if points >= 18 {
        "Average"
    } else {
        "Below Average"
    }
}

/// The mid-pada Moon of a nakshatra (0..26) and pada (0..3).
pub fn moon_longitude_of(nak: usize, pada: usize) -> f64 {
    nak as f64 * (360.0 / 27.0) + pada as f64 * (10.0 / 3.0) + (10.0 / 6.0)
}

/// compatibility.match_from_padas: the Ashta Kuta and the table's score for a bride's and groom's Moon padas.
pub fn match_from_padas(bride_nak: usize, bride_pada: usize, groom_nak: usize, groom_pada: usize) -> Value {
    let side = |nak, pada| Side { moon: moon_longitude_of(nak, pada), chart: None, mars_bhavas: None, aspect_parasara: true, name: None };
    let mut out = horoscope_matching(&side(bride_nak, bride_pada), &side(groom_nak, groom_pada));
    let score = pada_match_points(bride_nak, bride_pada, groom_nak, groom_pada, false);
    out["pada_score"] = json!(score);
    out["pada_level"] = json!(pada_match_level(score));
    out["bride_pada"] = json!(bride_pada + 1);
    out["groom_pada"] = json!(groom_pada + 1);
    out
}

/// compatibility.match_matrix: the 36 x 36 table, its parts (a nakshatra's padas inside one rasi; nine nakshatras that cross
/// a sign are split) and the stars' names.
pub fn match_matrix() -> Value {
    const SIGNS: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
    let parts: Vec<Value> = (0..36).map(|part| {
        let slots: Vec<(usize, usize)> = PADA_MATCH_PART.iter().enumerate().filter(|(_, &p)| p == part).map(|(i, _)| (i / 4, i % 4)).collect();
        let (nak, first) = slots[0];
        let sign = crate::py::index(moon_longitude_of(nak, first), 30.0) as usize;
        let padas: Vec<usize> = slots.iter().map(|&(_, p)| p + 1).collect();
        let run = if padas.len() == 1 { padas[0].to_string() } else { format!("{}–{}", padas[0], padas[padas.len() - 1]) };
        json!({"index": part, "nakshatra": nak, "nakshatra_name": NAKSHATRA_NAMES[nak], "pada": first, "padas": padas, "rasi": sign,
               "rasi_name": RASI_NAMES_EN[sign], "rasi_abbr": SIGNS[sign], "label": format!("{} · {} p{}", NAKSHATRA_NAMES[nak], SIGNS[sign], run)})
    }).collect();
    json!({"parts": parts, "scores": PADA_MATCH_POINTS.iter().map(|r| r.to_vec()).collect::<Vec<_>>(), "stars": NAKSHATRA_NAMES})
}
