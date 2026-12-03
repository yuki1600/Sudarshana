//! The Chakras wheels (server/chakras.py): POST /api/chakras, which star or sign sits in each slot of each wheel and the
//! bodies on it (a view puts a star in slot (star - base + 28) % 28; web/src/wheelGeometry.ts places the slots), and
//! POST /api/chakras/special_point, what a Sarvatobhadra special point highlights. The Yogini and Mrityu are PM ch. 16's
//! (core_logic/transits.py `yogini_mrityu`); taras, special nakshatras and latta PVR ch. 26; the Kurma chakra Brihat
//! Samhita 14.

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANETS, PLANET_ABBR, SIGNS};
use super::transit::{nak28, nakshatras_28, latta_star, NAK, NAKSHATRAS_27, NAK_ASPECTS, SPECIAL_TARAS};
use super::{body, Request};
use crate::coerce;
use crate::compat as CT;
use crate::ephemeris::{day_lords, panchanga, planet_positions, Birth};
use crate::error::{Error, Result};
use crate::py;
use crate::strength as SS;
use crate::vargas as V;

/// Kota Pala: the graha (1 Sun .. 8 Rahu) by the natal Moon's nakshatra and pada.
const KOTA_PALA: [[usize; 4]; 27] = [[6, 6, 6, 2], [2, 2, 2, 2], [1, 1, 1, 1], [1, 2, 2, 2], [2, 2, 3, 3], [3, 3, 3, 6], [3, 3, 8, 8], [8, 8, 8, 4],
                                     [4, 4, 4, 4], [7, 7, 7, 7], [7, 4, 4, 4], [4, 4, 7, 7], [7, 8, 4, 4], [7, 7, 2, 2], [2, 2, 2, 5], [5, 5, 5, 5],
                                     [5, 5, 5, 5], [5, 2, 2, 2], [2, 2, 7, 7], [7, 5, 7, 4], [7, 7, 6, 6], [3, 3, 3, 3], [3, 3, 3, 3], [3, 8, 8, 8],
                                     [8, 8, 5, 5], [5, 5, 6, 6], [5, 5, 6, 6]];
const SIGN_LORD: [&str; 12] = ["Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Saturn", "Jupiter"];
const TARA_LORDS: [&str; 9] = ["Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury"];
/// The chakra menu's sets of bodies, as (label, key in the chart's tables)
const SPHUTAS: [(&str, &str); 12] = [("Pr", "prana_sphuta"), ("De", "deha_sphuta"), ("Mr", "mrityu_sphuta"), ("TS", "sookshma_trisphuta"), ("Ti", "tithi_sphuta"),
                                     ("Yg", "yoga_sphuta"), ("RT", "rahu_tithi_sphuta"), ("Ks", "kshetra_sphuta"), ("Bj", "beeja_sphuta"), ("Tr", "trisphuta"),
                                     ("Ch", "chatusphuta"), ("Pn", "panchasphuta")];
const UPAGRAHAS: [(&str, &str); 11] = [("Dh", "Dhuma"), ("Vy", "Vyatipata"), ("PV", "Parivesha"), ("IC", "Indra Chapa"), ("UK", "Upaketu"), ("Kl", "Kaala"),
                                       ("Mri", "Mrityu"), ("AP", "Artha_Prahara"), ("YG", "Yama_Ghantaka"), ("Md", "Mandi"), ("Gk", "Gulika")];
const LAGNAS: [(&str, &str); 9] = [("BL", "Bhava_Lagna"), ("HL", "Hora_Lagna"), ("GL", "Ghati_Lagna"), ("VG", "Vighati_Lagna"), ("PP", "Pranapada"),
                                   ("SL", "Sree_Lagna"), ("IL", "Indu_Lagna"), ("BB", "Bhrigu_Bindu"), ("Ku", "Kunda")];
const BASE_POINTS: [&str; 13] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu", "Uranus", "Neptune", "Pluto"];
/// dasa_systems' chart kinds: Tajaka and Tithi Pravesha
const TAJAKA_KINDS: [i64; 2] = [1, 2];
/// Brihat Samhita 14: three stars each from Krittika, the centre first
const KURMA_DIRS: [&str; 9] = ["Madhya", "East", "SE", "South", "SW", "West", "NW", "North", "NE"];
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const TATVAS: [&str; 4] = ["Agni (fire)", "Prithvi (earth)", "Vayu (air)", "Jala (water)"];
const TITHI_GROUPS: [&str; 5] = ["Nanda", "Bhadra", "Jaya", "Rikta", "Poorna"];
pub const HOUSE_POINTS: [&str; 16] = ["Lagna", "Arudha lagna", "Upapada lagna", "Hora lagna", "Ghati lagna", "Bhava lagna", "Varnada lagna", "Sun", "Moon",
                                      "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
/// core_logic/panchanga.py TITHI_NAMES
const TITHI_NAMES: [&str; 30] = ["Pratipada", "Dvitiya", "Tritiya", "Chaturthi", "Panchami", "Shasthi", "Saptami", "Ashtami", "Navami", "Dashami", "Ekadashi",
                                 "Dvadashi", "Trayodashi", "Chaturdashi", "Purnima", "Pratipada", "Dvitiya", "Tritiya", "Chaturthi", "Panchami", "Shasthi",
                                 "Saptami", "Ashtami", "Navami", "Dashami", "Ekadashi", "Dvadashi", "Trayodashi", "Chaturdashi", "Amavasya"];
const LUNAR_MONTHS: [&str; 12] = ["Chaitra", "Vaishakha", "Jyeshtha", "Ashadha", "Shravana", "Bhadrapada", "Ashwina", "Kartika", "Margashirsha",
                                  "Pausha", "Magha", "Phalguna"];
/// core_logic/mundane.py MEAN_DAILY_SPEEDS
const MEAN_DAILY_SPEEDS: [f64; 9] = [0.9856, 13.1764, 0.5240, 1.3833, 0.0831, 1.2000, 0.0335, -0.0529, -0.0529];
/// transits._YOGINI_START by Vedic weekday (Sunday 0); _YOGINI_NAKS, stars of 28 by yamardha
const YOGINI_START: [usize; 7] = [0, 6, 5, 7, 2, 4, 1];
const YOGINI_NAKS: [i64; 8] = [0, 20, 7, 27, 14, 6, 21, 13];

/// A list's item as Python indexes it: a negative index from the end, one past it an IndexError.
fn at<T>(v: &[T], i: i64) -> Result<&T> {
    let k = if i < 0 { i + v.len() as i64 } else { i };
    if k < 0 { None } else { v.get(k as usize) }.ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))
}

fn at_mut<T>(v: &mut [T], i: i64) -> Result<&mut T> {
    let k = if i < 0 { i + v.len() as i64 } else { i };
    if k < 0 { None } else { v.get_mut(k as usize) }.ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))
}

/// transits.yogini_mrityu (PM ch. 16): the stars of 28 of the Yogini and of Mrityu at birth; the yamardha (3.75 ghatis from
/// sunrise) picks a star, the sixth of it (1.6 a ghati) moves away from it, folding back from the next past the middle.
fn yogini_mrityu(janma_ghatis: f64, weekday: usize) -> (i64, i64) {
    let k = (janma_ghatis * 0.26666666666666666) as i64;
    let part = ((janma_ghatis - k as f64 * 3.75) * 1.6) as i64;
    let place = |first: i64, nxt: i64| {
        let (mut n, mut p) = (first, part);
        if p > 3 {
            (n, p) = (nxt, 6 - p);
        }
        (if n % 7 == 0 { p + n } else { n - p }).rem_euclid(28)
    };
    let s = YOGINI_START[weekday] as i64;
    let yogini = place(YOGINI_NAKS[(k + s).rem_euclid(8) as usize],
                       if k == 15 { YOGINI_NAKS[YOGINI_START[(weekday + 1) % 7]] } else { YOGINI_NAKS[(k + s + 1).rem_euclid(8) as usize] });
    let mrityu = place(YOGINI_NAKS[(k + 1).rem_euclid(8) as usize], if k == 15 { 20 } else { YOGINI_NAKS[(k + 2).rem_euclid(8) as usize] });
    (yogini, mrityu)
}

/// ChakraOptions, as the request model reads them.
struct Options {
    show: Vec<String>,
    planet_varga: i64,
    base_point: Option<i64>,
    base_division: i64,
    base_star: Option<i64>,
    chart_kind: Option<i64>,
}

fn options(b: &Value) -> Result<Options> {
    let mut o = Options { show: vec!["planets".into()], planet_varga: 1, base_point: None, base_division: 1, base_star: None, chart_kind: None };
    let m = match b.get("options") {
        None => return Ok(o),
        Some(Value::Object(m)) => m,
        Some(_) => return Err(Error::Invalid("options: an object".into())),
    };
    let bad = |k: &str| Error::Invalid(format!("options.{k}: not a valid value"));
    if let Some(v) = m.get("show") {
        let a = v.as_array().ok_or_else(|| bad("show"))?;
        o.show = a.iter().map(|x| x.as_str().filter(|s| ["planets", "yogini", "trisphuta", "upagrahas", "lagnas", "sahams"].contains(s))
            .map(str::to_string).ok_or_else(|| bad("show"))).collect::<Result<_>>()?;
    }
    let division = |k: &str| -> Result<i64> {
        match m.get(k) {
            None => Ok(1),
            Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| bad(k)),
        }
    };
    o.planet_varga = division("planet_varga")?;
    o.base_division = division("base_division")?;
    let optional = |k: &str, lo: i64, hi: i64| -> Result<Option<i64>> {
        match m.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => coerce::int(v).filter(|x| (lo..=hi).contains(x)).map(Some).ok_or_else(|| bad(k)),
        }
    };
    o.base_point = optional("base_point", 0, 12)?;
    o.base_star = optional("base_star", 0, 27)?;
    o.chart_kind = optional("chart_kind", i64::MIN, i64::MAX)?;
    Ok(o)
}

fn special_lagna(c: &Ctx, k: &str) -> f64 {
    c.ch.special.as_ref().and_then(|sp| sp.special_lagnas.iter().find(|x| x.0 == k)).map_or(0.0, |x| x.1)
}

/// chakras._bodies: (label, longitude in D-`d`) of the chosen sets; the lagna and grahas are always the `planets` set.
fn bodies(c: &Ctx, shown: &[String], d: i64) -> Result<Vec<(String, f64)>> {
    let opt = c.varga_options();
    let at = |x: f64| V::varga_longitude(x, d, &opt);
    let has = |k: &str| shown.iter().any(|s| s == k);
    let sp = c.ch.special.as_ref().ok_or_else(|| Error::Internal("a chart without its special points".into()))?;
    let mut out = Vec::new();
    if has("planets") {
        out.push(("As".to_string(), at(c.ch.lagna_lon)?));
        for (p, a) in PLANETS.iter().zip(PLANET_ABBR) {
            out.push((a.to_string(), at(c.lon(p))?));
        }
    }
    if has("trisphuta") {
        for (a, k) in SPHUTAS {
            out.push((a.to_string(), at(sp.sphutas.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1))?));
        }
    }
    if has("upagrahas") {
        for (a, k) in UPAGRAHAS {
            out.push((a.to_string(), at(sp.upagrahas.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1))?));
        }
    }
    if has("lagnas") {
        for (a, k) in LAGNAS {
            out.push((a.to_string(), at(special_lagna(c, k))?));
        }
    }
    if has("sahams") {
        let mut lons = vec![c.ch.lagna_lon];
        lons.extend(PLANETS[..7].iter().map(|p| c.lon(p)));
        let is_day = day_lords(&mut swisseph::lock(), &c.birth, &c.cfg, true, 0, 1)?["is_day"].as_bool().unwrap_or(true);
        for (n, x) in crate::sahams::SAHAMA_NAMES.iter().rev().zip(crate::sahams::saham_longitudes(&lons, is_day)) {
            out.push((n.chars().take(3).collect(), at(x)?));
        }
    }
    Ok(out)
}

/// chakras._base_star: the star the wheel turns from: the fully customized one, a point in a varga, or the wheel's default.
fn base_star(natal: &Ctx, o: &Options, default: i64) -> Result<i64> {
    if let Some(s) = o.base_star {
        return Ok(s);
    }
    let Some(p) = o.base_point else { return Ok(default) };
    let name = BASE_POINTS[p as usize];
    let lon = if p == 0 {
        natal.ch.lagna_lon
    } else if PLANETS.contains(&name) {
        natal.lon(name)
    } else if let Some((_, x)) = natal.outer.iter().find(|(n, _)| *n == name) {
        *x
    } else {
        return Ok(default); // the Surya Siddhanta has no outer planets: the wheel's default
    };
    Ok(nak28(V::varga_longitude(lon, o.base_division, &natal.varga_options())?))
}

/// The 28-star wheel's special nakshatras from a point: (name, meaning, star's name, its lord).
fn special_taras(lon: f64) -> Vec<(&'static str, &'static str, &'static str)> {
    let n28 = nakshatras_28();
    let k = nak28(lon);
    SPECIAL_TARAS.iter().map(|&(n, m, d)| (n, m, n28[(k + d).rem_euclid(28) as usize])).collect()
}

/// chakras.avakahada: the Avakahada chakra's reading of the natal Moon: its pada (0..107) and what its star and sign make
/// of the native.
fn avakahada(moon: f64) -> Result<Value> {
    let nak = py::floordiv(py::rem(moon, 360.0), NAK) as i64;
    let rasi = py::floordiv(moon, 30.0) as i64;
    let suffix = match rasi {
        10 => " and Rahu",
        7 => " and Ketu",
        _ => "",
    }; // the nodes co-lord Aquarius and Scorpio
    if !(0..27).contains(&nak) || !(0..12).contains(&rasi) {
        return Err(Error::Internal("IndexError: list index out of range".into()));
    }
    let (n, r) = (nak as usize, rasi as usize);
    Ok(json!({"pada": py::floordiv(py::rem(moon, 360.0), NAK / 4.0) as i64, "rasi_lord": format!("{}{}", SIGN_LORD[r], suffix),
              "nak_lord": TARA_LORDS[n % 9], "varna": CT::VARNA_NAMES[CT::VARNA_BY_RASI[r]], "vashya": CT::VASHYA_NAMES[CT::vashya_class(rasi, Some(moon))],
              "yoni": CT::YONI_NAMES[CT::NAKSHATRA_YONI[n]], "gana": CT::GANA_NAMES[CT::NAKSHATRA_GANA[n]], "nadi": CT::NADI_NAMES[CT::NAKSHATRA_NADI[n]],
              "tatva": TATVAS[r % 4]}))
}

/// chakras.ghataka_day: the moment's weekday (0 Sunday), tithi (0..29), the Moon's star (0..26) and sign, and the Amanta
/// month (0 Chaitra).
fn ghataka_day(c: &Ctx, weekday: i64) -> Result<Value> {
    let pc = panchanga(&mut swisseph::lock(), &c.birth, c.lon("Sun"), c.lon("Moon"), py::index(c.ch.lagna_lon, 30.0), &c.cfg)?;
    let k = pc["tithi"].as_i64().unwrap_or(0);
    let month = (pc["lunar_month"].as_i64().unwrap_or(0) + 1).rem_euclid(12); // the panchanga counts from Vaishakha
    let name = *at(&TITHI_NAMES, k)?;
    Ok(json!({"weekday": weekday.rem_euclid(7), "tithi": k,
              "tithi_name": if k == 14 || k == 29 { name.to_string() } else { format!("{} {}", if k < 15 { "Shukla" } else { "Krishna" }, name) },
              "nakshatra": pc["nakshatra"], "moon_sign": py::index(c.lon("Moon"), 30.0), "month": month, "month_name": LUNAR_MONTHS[month as usize]}))
}

fn day_of(c: &Ctx, birth: &Birth) -> Result<Value> {
    day_lords(&mut swisseph::lock(), birth, &c.cfg, c.s.bool("kaala_day_night_separate"), c.s.int("weekday_definition"), c.s.int("mahakala_definition"))
}

/// chakras.wheels: the wheels of chart `c`; the rotating ones turn from the natal Sun's star (or, in Tajaka and Tithi
/// Pravesha charts, the chart's lagna's); Kota from the natal Moon's.
fn wheels(natal: &Ctx, c: &Ctx, o: &Options) -> Result<Value> {
    let shown: Vec<String> = if o.show.is_empty() { vec!["planets".into()] } else { o.show.clone() };
    let day = day_of(c, &c.birth)?;
    let weekday = day["weekday"].as_i64().unwrap_or(0);
    let (yogini, mrityu) = yogini_mrityu(day["janma_ghatis"].as_f64().unwrap_or(0.0), weekday.rem_euclid(7) as usize);
    let bodies = bodies(c, &shown, o.planet_varga)?;
    let (mut on_star, mut on_sign, mut on_star27, mut on_pada) =
        (vec![Vec::<String>::new(); 28], vec![Vec::<String>::new(); 12], vec![Vec::<String>::new(); 27], vec![Vec::<String>::new(); 108]);
    for (label, lon) in &bodies {
        at_mut(&mut on_pada, py::floordiv(py::rem(*lon, 360.0), NAK / 4.0) as i64)?.push(label.clone());
        at_mut(&mut on_star, nak28(*lon))?.push(label.clone());
        at_mut(&mut on_sign, py::floordiv(*lon, 30.0) as i64)?.push(label.clone());
        at_mut(&mut on_star27, py::floordiv(py::rem(*lon, 360.0), NAK) as i64)?.push(label.clone());
    }
    if shown.iter().any(|s| s == "yogini") {
        on_star[yogini as usize].push("Yo".into());
        on_star[mrityu as usize].push("Mr".into());
    }
    let (natal_sun, natal_moon) = (natal.lon("Sun"), natal.lon("Moon"));
    let n28 = nakshatras_28();
    let turned = |base: i64, lagna: bool| -> Value {
        Value::Array((0..28).map(|i| {
            let k = (i + base).rem_euclid(28) as usize;
            json!({"star": n28[k], "bodies": on_star[k].iter().filter(|x| lagna || *x != "As").collect::<Vec<_>>()})
        }).collect())
    };
    let default_sun = if o.chart_kind.is_some_and(|k| TAJAKA_KINDS.contains(&k)) { nak28(c.ch.lagna_lon) } else { nak28(natal_sun) };
    let sun = base_star(natal, o, default_sun)?;
    let moon27 = (natal_moon * 0.075) as usize;
    let rings = [("Lagna", c.ch.lagna_lon), ("Moon", c.lon("Moon")), ("Sun", c.lon("Sun"))];
    let lagna_sign = py::floordiv(c.ch.lagna_lon, 30.0) as i64;
    let (from_moon, from_lagna) = (special_taras(natal_moon), special_taras(natal.ch.lagna_lon));
    // who kicks and who aspects each star, for the Sarvatobhadra's highlights: Sun .. Rahu (Ketu has none of these)
    let mut latta: Vec<(&str, Vec<&str>)> = n28.iter().map(|s| (*s, Vec::new())).collect();
    let mut aspect: Vec<(&str, Vec<&str>)> = n28.iter().map(|s| (*s, Vec::new())).collect();
    for p in 0..8 {
        let lon = c.lon(PLANETS[p]);
        latta[latta_star(p, lon) as usize].1.push(PLANET_ABBR[p]);
        for cnt in NAK_ASPECTS[p] {
            aspect[(nak28(lon) + cnt - 1).rem_euclid(28) as usize].1.push(PLANET_ABBR[p]);
        }
    }
    let moon_group = (py::floordiv(natal_moon, NAK) as i64 - 2).rem_euclid(27) / 3;
    // the first special tithi's paksha index (key_info.special_tithis, seed 1)
    let x = py::rem(py::rem(natal_moon - natal_sun, 360.0) * 1.0, 360.0);
    let n = (x / 12.0) as i64 + 1;
    let paksha_index = if n > 15 { n - 15 } else { n };
    let natal_weekday = day_of(c, &natal.birth)?["weekday"].as_i64().unwrap_or(0);
    let refs = json!({"moon_star": n28[nak28(natal_moon) as usize], "lagna_sign": at(&SIGNS, py::floordiv(natal.ch.lagna_lon, 30.0) as i64)?,
                      "tithi_group": TITHI_GROUPS[(paksha_index - 1).rem_euclid(5) as usize], "weekday": WEEKDAYS[natal_weekday.rem_euclid(7) as usize]});
    let pos = planet_positions(c.birth.jd_ut(), &c.cfg, Some(&c.birth), false)?;
    // how a graha moves, which picks its main vedha in the Sarvatobhadra: retrograde the right, fast the left, at its usual
    // pace the front; the Sun and Moon always fast, Rahu and Ketu retrograde while they move backwards
    let motion: Map<String, Value> = PLANETS.iter().zip(PLANET_ABBR).enumerate().map(|(i, (p, a))| {
        let v = pos.iter().find(|(n, _)| n == p).map_or(0.0, |x| x.1.speed);
        let m = match *p {
            "Rahu" | "Ketu" => if v < 0.0 { "retro" } else { "normal" },
            "Sun" | "Moon" => "fast",
            _ => if v < 0.0 { "retro" } else if v > MEAN_DAILY_SPEEDS[i] { "fast" } else { "normal" },
        };
        (a.to_string(), json!(m))
    }).collect();
    let kota_base = base_star(natal, o, nak28(natal_moon))?;
    let stars: Map<String, Value> = (0..28).map(|i| (n28[i].to_string(), json!(on_star[i]))).collect();
    let special: Vec<Value> = from_moon.iter().zip(&from_lagna).map(|(m, l)| json!([m.0, m.2, l.2])).collect();
    let listed = |v: &[(&str, Vec<&str>)]| -> Map<String, Value> { v.iter().map(|(k, x)| (k.to_string(), json!(x))).collect() };
    let regions: Vec<Value> = (0..9).map(|g| {
        let idx: Vec<usize> = (0..3).map(|j| ((2 + 3 * g + j) % 27) as usize).collect();
        json!({"dir": KURMA_DIRS[g], "stars": idx.iter().map(|&k| NAKSHATRAS_27[k]).collect::<Vec<_>>(),
               "bodies": idx.iter().flat_map(|&k| on_star27[k].iter().cloned()).collect::<Vec<_>>()})
    }).collect();
    let retro: Vec<&str> = PLANETS.iter().zip(PLANET_ABBR).filter(|(p, _)| c.retrograde(p)).map(|(_, a)| a).collect();
    // each ring starts its sign at the sector just above 3 o'clock and runs clockwise through the reverse zodiac
    let sudarsana: Vec<Value> = rings.iter().map(|(name, lon)| {
        let s0 = py::floordiv(*lon, 30.0) as i64;
        json!({"from": name, "sectors": (0..12).map(|k| {
            let g = (s0 + 2 - k).rem_euclid(12) as usize;
            json!({"sign": SIGNS[g], "bodies": on_sign[g]})
        }).collect::<Vec<_>>()})
    }).collect();
    let every: Vec<Value> = (0..108).map(|i| avakahada((i as f64 + 0.5) * NAK / 4.0)).collect::<Result<_>>()?;
    let tripataki: Vec<Value> = (0..12).map(|k| {
        let g = (lagna_sign - k).rem_euclid(12) as usize;
        json!({"sign": SIGNS[g], "bodies": on_sign[g]})
    }).collect();
    Ok(json!({
        "motion": motion,
        "kalachakra": turned(sun, false),
        "surya_kalanala": turned(sun, true),
        "chandra_kalanala": turned(sun, true),
        "shoola": turned(sun, true),
        "kota": {"slots": turned(kota_base, false), "swami": at(&SIGN_LORD, py::floordiv(natal_moon, 30.0) as i64)?,
                 "pala": PLANETS[KOTA_PALA[moon27][((natal_moon * 0.3) as i64).rem_euclid(4) as usize] - 1]},
        "sarvatobhadra": {"stars": stars, "special": special, "latta": listed(&latta), "aspect": listed(&aspect), "refs": refs},
        "kurma": {"regions": regions, "janma": moon_group},
        "retro": retro,
        "sudarsana": sudarsana,
        // "every": each pada's reading as if the Moon were in its middle, for a pada picked on Home's Avakahada
        "avakahada": {"padas": on_pada, "native": avakahada(natal_moon)?, "every": every},
        "ghataka": {"moon_sign": py::floordiv(natal_moon, 30.0) as i64, "day": ghataka_day(c, weekday)?},
        // clockwise from top centre, the lagna's sign first
        "tripataki": tripataki,
    }))
}

/// POST /api/chakras: the wheels of the chart `birth`, turned from the chart `natal`.
pub fn chakras(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let o = options(&b)?;
    let natal_v = b.get("natal").ok_or_else(|| Error::Invalid("natal: required".into()))?;
    let c = ctx::from_body(&b)?;
    let natal = ctx::raw(natal_v, b.get("settings"))?;
    ctx::apply_process_wide(&c.s);
    wheels(&natal, &c, &o)
}

/// chakras._natal_point: a point of the chart in D-`d`.
fn natal_point(c: &Ctx, name: &str, d: i64) -> Result<f64> {
    let opt = c.varga_options();
    let nine = c.nine();
    let signs: Vec<i64> = nine.iter().map(|&x| V::varga_sign(x, d, &opt)).collect::<Result<_>>()?;
    if PLANETS.contains(&name) {
        return V::varga_longitude(c.lon(name), d, &opt);
    }
    match name {
        "Lagna" => V::varga_longitude(c.ch.lagna_lon, d, &opt),
        "Arudha lagna" | "Upapada lagna" => {
            let a = SS::bhava_arudhas(&signs, &nine, c.s.bool("arudha_exceptions_bhava"), c.s.bool("arudha_nodes"));
            Ok(a[if name == "Arudha lagna" { 0 } else { 11 }] as f64 * 30.0)
        }
        "Varnada lagna" => V::varga_longitude(c.ch.special.as_ref().map_or(0.0, |sp| sp.varnada_lagnas[0]), d, &opt),
        _ => {
            let first = name.split(' ').next().unwrap_or("");
            let key = format!("{}{}_Lagna", first[..1].to_uppercase(), first[1..].to_lowercase());
            V::varga_longitude(special_lagna(c, &key), d, &opt)
        }
    }
}

/// POST /api/chakras/special_point: what a Sarvatobhadra special point highlights, {stars, signs, tithi}; `star` counts
/// from that star instead of the natal Moon.
pub fn special_point(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let kind = b.get("kind").and_then(Value::as_str).filter(|k| ["tara", "special_nakshatra", "tithi", "house", "planet"].contains(k))
        .ok_or_else(|| Error::Invalid("kind: tara, special_nakshatra, tithi, house or planet".into()))?.to_string();
    let value = match b.get("value") {
        None => 0,
        Some(v) => coerce::int(v).filter(|x| (0..=35).contains(x)).ok_or_else(|| Error::Invalid("value: 0 to 35".into()))?,
    };
    let d = match b.get("division") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("division: one of the divisions".into()))?,
    };
    let point = match b.get("point") {
        None => "Moon".to_string(),
        Some(v) => v.as_str().filter(|p| HOUSE_POINTS.contains(p)).ok_or_else(|| Error::Invalid("point: one of the points".into()))?.to_string(),
    };
    let star = match b.get("star") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => return Err(Error::Invalid("star: a string".into())),
    };
    let c = ctx::from_body(&b)?;
    let opt = c.varga_options();
    let moon = V::varga_longitude(c.lon("Moon"), d, &opt)?;
    let seed = match star.as_deref().and_then(|s| NAKSHATRAS_27.iter().position(|n| *n == s)) {
        Some(k) => (k as f64 + 0.5) * NAK,
        None => moon,
    };
    let index_error = || Error::Internal("IndexError: list index out of range".into());
    Ok(match kind.as_str() {
        "tara" => {
            if value >= 9 {
                return Err(index_error());
            }
            let k = super::transit::nak27(seed);
            json!({"stars": (0..3).map(|j| NAKSHATRAS_27[(k + value + 9 * j).rem_euclid(27) as usize]).collect::<Vec<_>>()})
        }
        "special_nakshatra" => json!({"stars": [special_taras(seed).get(value as usize).ok_or_else(index_error)?.2]}),
        "tithi" => {
            let sun = V::varga_longitude(c.lon("Sun"), d, &opt)?;
            const SPECIAL: [&str; 12] = ["Janma", "Dhana", "Bhratri", "Matri", "Putra", "Satru", "Kalatra", "Mrityu", "Bhagya", "Karma", "Laabha", "Vyaya"];
            let k = value + 1;
            let x = py::rem(py::rem(moon - sun, 360.0) * k as f64, 360.0);
            let n = (x / 12.0) as i64 + 1;
            let mut name = format!("{} tithi", SPECIAL[((k - 1) % 12) as usize]);
            if k > 12 {
                name += &format!(" (cycle {})", (k - 1) / 12 + 1);
            }
            json!({"tithi": TITHI_GROUPS[((if n > 15 { n - 15 } else { n }) - 1).rem_euclid(5) as usize], "text": format!("{}: {}", name, tithi_name(n))})
        }
        "house" => json!({"signs": [SIGNS[(py::floordiv(natal_point(&c, &point, d)?, 30.0) as i64 + value).rem_euclid(12) as usize]]}),
        _ => json!({"stars": [nakshatras_28()[nak28(natal_point(&c, &point, d)?) as usize]]}),
    })
}

/// key_info.tithi_name: tithi `n` (1 .. 30).
fn tithi_name(n: i64) -> String {
    const NAMES: [&str; 14] = ["Pratipat", "Dwitiya", "Tritiya", "Chaturthi", "Panchami", "Shashthi", "Sapthami", "Ashtami", "Navami", "Dasami",
                               "Ekadasi", "Dwadasi", "Trayodasi", "Chaturdasi"];
    match n {
        15 => "Pournimasya".into(),
        30 => "Amavasya".into(),
        _ => format!("{}{}", if n < 15 { "Sukla " } else { "Krishna " }, NAMES[(n - 1).rem_euclid(15) as usize]),
    }
}
