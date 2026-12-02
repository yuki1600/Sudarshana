//! Special lagnas, the shadow points and the kalavelas, and the Prashna sphutas: what a chart carries beside the grahas.
//! A port of core_logic/special_lagnas_upagrahas.py, natal_chart/lagnas.py and miscellany.compute_prashna_sphutas
//! (docs/SOURCES.md section 5): Bhava, Hora and Ghati lagnas BPHS 5.2-8; Varnada BPHS 5.10-24; Sree lagna PVR 5.7;
//! Indu lagna UK ch. 4; Pranapada BPHS 3.71-74; the five shadow points BPHS 3.61-64; the kalavelas BPHS 3.66-70;
//! Kunda PM 5.8; the sphutas PM ch. 5.

use crate::py::{floordiv, index, norm360, rem};

pub const RASI_LORDS: [&str; 12] =
    ["Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Saturn", "Jupiter"];

/// The planetary rays of the Indu lagna.
fn indu_rays(lord: &str) -> i64 {
    match lord {
        "Sun" => 30,
        "Moon" => 16,
        "Mars" => 6,
        "Mercury" => 8,
        "Jupiter" => 10,
        "Venus" => 12,
        "Saturn" => 1,
        _ => 6,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Hora, ghati and bhava lagnas (BPHS 5.2-8: from the Sun at sunrise)
// ---------------------------------------------------------------------------------------------------------------------

/// A sign an hour.
pub fn hora_lagna(sunrise_hours: f64, birth_hours: f64, sun_lon: f64) -> f64 {
    norm360(sun_lon + rem(birth_hours - sunrise_hours, 24.0) * 30.0)
}

/// A sign a ghati (24 minutes).
pub fn ghati_lagna(sunrise_hours: f64, birth_hours: f64, sun_lon: f64) -> f64 {
    norm360(sun_lon + rem(birth_hours - sunrise_hours, 24.0) * 75.0)
}

/// A sign every two hours.
pub fn bhava_lagna(sunrise_hours: f64, birth_hours: f64, sun_lon: f64) -> f64 {
    norm360(sun_lon + rem(birth_hours - sunrise_hours, 24.0) * 15.0)
}

// ---------------------------------------------------------------------------------------------------------------------
// The other special lagnas
// ---------------------------------------------------------------------------------------------------------------------

/// Sree lagna: the Moon's elapsed fraction of its nakshatra, as a fraction of the zodiac from the lagna.
pub fn sree_lagna(lagna_lon: f64, moon_lon: f64) -> f64 {
    let span = 360.0 / 27.0;
    norm360(lagna_lon + rem(norm360(moon_lon), span) / span * 360.0)
}

/// Indu lagna: (its sign, the rays of the 9th lords from the lagna and the Moon).
pub fn indu_lagna(lagna_lon: f64, moon_lon: f64) -> (i64, i64) {
    let lagna_sign = index(norm360(lagna_lon), 30.0);
    let moon_sign = index(norm360(moon_lon), 30.0);
    let rays = indu_rays(RASI_LORDS[((lagna_sign + 8) % 12) as usize]) + indu_rays(RASI_LORDS[((moon_sign + 8) % 12) as usize]);
    let r = match rays % 12 {
        0 => 12,
        r => r,
    };
    ((moon_sign + r - 1) % 12, rays)
}

/// The Indu lagna as a longitude: the Moon + (rays - 1) signs.
pub fn indu_lagna_longitude(lagna_lon: f64, moon_lon: f64) -> f64 {
    norm360(moon_lon + (indu_lagna(lagna_lon, moon_lon).1 - 1) as f64 * 30.0)
}

/// Bhrigu Bindu: the midpoint from Rahu forward to the Moon.
pub fn bhrigu_bindu(moon_lon: f64, rahu_lon: f64) -> f64 {
    let r = norm360(rahu_lon);
    norm360(r + rem(norm360(moon_lon) - r, 360.0) / 2.0)
}

/// Kunda: the lagna x 81.
pub fn kunda(lagna_lon: f64) -> f64 {
    norm360(norm360(lagna_lon) * 81.0)
}

/// Pranapada: 2 degrees a vighati from the Sun (movable sign), its 9th (fixed) or its 5th (dual).
pub fn pranapada(sun_lon: f64, sunrise_hours: f64, birth_hours: f64) -> f64 {
    let vighatis = rem(birth_hours - sunrise_hours, 24.0) * 150.0;
    let base = norm360(vighatis * 2.0);
    let start = match index(norm360(sun_lon), 30.0) % 3 {
        0 => sun_lon,
        1 => norm360(sun_lon + 240.0),
        _ => norm360(sun_lon + 120.0),
    };
    norm360(start + base)
}

/// Vighati lagna: 2 degrees a vighati from the Sun (continuous).
pub fn vighati_lagna(sun_lon: f64, sunrise_hours: f64, birth_hours: f64) -> f64 {
    norm360(sun_lon + rem(birth_hours - sunrise_hours, 24.0) * 150.0 * 2.0)
}

/// Varnada lagna's sign (Jaimini, BPHS 5.10-24): the counts of the lagna and the hora lagna, combined.
pub fn varnada_lagna(lagna_lon: f64, hora_lagna_lon: f64) -> i64 {
    let l = index(norm360(lagna_lon), 30.0);
    let hl = index(norm360(hora_lagna_lon), 30.0);
    let count = |s: i64| if s % 2 == 0 { s + 1 } else { 12 - s };
    let (cl, chl) = (count(l), count(hl));
    let mut v = if l % 2 == hl % 2 { (cl + chl) % 12 } else { (cl - chl).abs() % 12 };
    if v == 0 {
        v = 12;
    }
    (if l % 2 == 0 { v - 1 } else { 12 - v }).rem_euclid(12)
}

/// The Varnada lagnas of the 12 houses (BPHS 5.21-24), each with the lagna's degrees in its sign.
pub fn varnada_lagnas(lagna_lon: f64, hora_lagna_lon: f64) -> [f64; 12] {
    let deg = rem(norm360(lagna_lon), 30.0);
    std::array::from_fn(|i| varnada_lagna(lagna_lon + 30.0 * i as f64, hora_lagna_lon + 30.0 * i as f64) as f64 * 30.0 + deg)
}

// ---------------------------------------------------------------------------------------------------------------------
// The shadow points (BPHS 3.61-64) and the kalavelas (BPHS 3.66-70)
// ---------------------------------------------------------------------------------------------------------------------

/// Dhuma, Vyatipata, Parivesha, Indra Chapa, Upaketu from the Sun; `method` 1 (VyatipataMethod) gives Vyatipata = Dhuma +
/// 53 deg 20' and Parivesha = Vyatipata + 180.
pub fn aprakash_grahas(sun_lon: f64, method: i64) -> [(&'static str, f64); 5] {
    let s = norm360(sun_lon);
    let dhuma = norm360(s + 133.0 + 20.0 / 60.0);
    let mut vyatipata = norm360(360.0 - dhuma);
    let mut parivesha = norm360(vyatipata + 180.0);
    let indrachapa = norm360(360.0 - parivesha);
    let upaketu = norm360(indrachapa + 16.0 + 40.0 / 60.0);
    if method == 1 {
        vyatipata = norm360(s + 560.0 / 3.0);
        parivesha = norm360(s + 1100.0 / 3.0);
    }
    [("Dhuma", dhuma), ("Vyatipata", vyatipata), ("Parivesha", parivesha), ("Indra Chapa", indrachapa), ("Upaketu", upaketu)]
}

/// The kalavelas and their lords, in the Python's order.
pub const KALAVELA_LORDS: [(&str, &str); 6] =
    [("Kaala", "Sun"), ("Mrityu", "Mars"), ("Artha_Prahara", "Mercury"), ("Yama_Ghantaka", "Jupiter"), ("Gulika", "Saturn"), ("Mandi", "Saturn")];
const PART_CYCLE: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];

/// The 1-based part (of 8) of the day or night `lord` rules (None: the lord-less eighth); weekday 0 = Sunday.
pub fn kalavela_part(weekday: i64, is_night: bool, lord: Option<&str>) -> i64 {
    let first = if is_night { (weekday + 4).rem_euclid(7) } else { weekday.rem_euclid(7) };
    let at = lord.and_then(|l| PART_CYCLE.iter().position(|p| *p == l)).unwrap_or(7) as i64;
    (at - first).rem_euclid(8) + 1
}

/// A kalavela's rising moment as a fraction of the day or night: `point` 0 beginning, 1 middle, 2 end of its part;
/// `eighth`: in the lord-less 8th part instead of its lord's.
pub fn kalavela_offset_fraction(weekday: i64, is_night: bool, lord: &str, point: i64, eighth: bool) -> f64 {
    let part = kalavela_part(weekday, is_night, if eighth { None } else { Some(lord) });
    (part as f64 - 1.0 + [0.0, 0.5, 1.0][point.clamp(0, 2) as usize]) / 8.0
}

// ---------------------------------------------------------------------------------------------------------------------
// The Prashna sphutas (PM ch. 5)
// ---------------------------------------------------------------------------------------------------------------------

/// The fourteen sphutas' longitudes, in the Python's order.
#[allow(clippy::too_many_arguments)]
pub fn prashna_sphutas(lagna: f64, moon: f64, sun: f64, gulika: f64, rahu: f64, mars: f64, venus: f64, jupiter: f64) -> [(&'static str, f64); 14] {
    let (l, m, s, g, r) = (norm360(lagna), norm360(moon), norm360(sun), norm360(gulika), norm360(rahu));
    let (ma, ve, ju) = (norm360(mars), norm360(venus), norm360(jupiter));
    let tri = norm360(l + m + g);
    let chatu = norm360(tri + s);
    let pancha = norm360(chatu + r);
    let prana = norm360(l * 5.0 + g);
    let deha = norm360(m * 8.0 + g);
    let mrityu = norm360(g * 7.0 + s);
    let sookshma = norm360(prana + deha + mrityu);
    // the Yogi point (a modern rule): Pushya's start, 93 deg 20'; the Avayogi the 6th nakshatra from it
    let yogi = norm360(s + m + 93.0 + 20.0 / 60.0);
    let avayogi = norm360(yogi + 186.0 + 40.0 / 60.0);
    [("trisphuta", tri), ("chatusphuta", chatu), ("panchasphuta", pancha), ("sookshma_trisphuta", sookshma), ("prana_sphuta", prana),
     ("deha_sphuta", deha), ("mrityu_sphuta", mrityu), ("tithi_sphuta", norm360(m - s)), ("yoga_sphuta", norm360(s + m)),
     ("rahu_tithi_sphuta", norm360(r - s)), ("beeja_sphuta", norm360(s + ve + ju)), ("kshetra_sphuta", norm360(m + ma + ju)),
     ("yogi_sphuta", yogi), ("avayogi_sphuta", avayogi)]
}

/// `int(x // 30)` of a longitude: its sign.
pub fn sign_of(lon: f64) -> i64 {
    floordiv(lon, 30.0) as i64
}
