//! The list views that are one table each (server/tables.py): the Key Info modes and the Strengths lists, each
//! {columns, rows} of text. POST /api/table answers one view, GET /api/tables lists them. The sources are the
//! calculations' own (key_info.py: taras, special nakshatras and latta PVR ch. 26; special tithis; JUS 2.1; PM 8.61, 9.4;
//! BJ ch. 27; the avasthas BPHS 45; Shadbala BPHS 27; Tajaka's balas).

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANETS, PLANET_ABBR, SIGNS};
use super::keyinfo::point_order;
use super::transit::{anga_graha, kakshyas, latta_star, murthis, nak27, nak28, nakshatras_28, NAK, NAKSHATRAS_27, NAK_ASPECTS,
                     SPECIAL_TARAS};
use super::{body, panel, strengths, Request};
use crate::coerce;
use crate::dasa::DasaChart;
use crate::ephemeris::{day_lords, planet_positions};
use crate::error::{Error, Result};
use crate::jchart::JChart;
use crate::natal as N;
use crate::py;
use crate::shadbala::{self as SB, Shadbala};
use crate::strength as SS;
use crate::vargas as V;

const BODIES: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
const SEVEN: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
const ORDINAL: [&str; 12] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];
const SIGN_LORD: [&str; 12] = ["Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Saturn", "Jupiter"];
const TARA_LORDS: [&str; 9] = ["Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury"];
const CLASS_NAMES: [&str; 6] = ["Self", "Great friend", "Friend", "Neutral", "Enemy", "Great enemy"];
const LONGITUDE_DIVISIONS: [i64; 23] = [1, 9, 10, 2, 3, 4, 7, 12, 16, 20, 24, 27, 30, 40, 45, 60, 5, 6, 8, 11, 81, 108, 144];

type Rows = Vec<Vec<String>>;

fn table(columns: &[String], rows: Rows) -> Value {
    json!({"columns": columns, "rows": rows})
}

fn cols(c: &[&str]) -> Vec<String> {
    c.iter().map(|s| s.to_string()).collect()
}

fn check(on: bool) -> String {
    (if on { "Yes" } else { "-" }).to_string()
}

fn index_error() -> Error {
    Error::Internal("IndexError: list index out of range".into())
}

/// Python's round() of a float, to an int.
fn round(x: f64) -> Result<i64> {
    if x.is_finite() { Ok(x.round_ties_even() as i64) } else { Err(Error::Value("cannot convert float to integer".into())) }
}

/// tables._lon: the longitude text, rounded to 0.01 arc second.
fn lon_text(x: f64) -> Result<String> {
    let h = round(py::rem(x, 360.0) * 360000.0)?.rem_euclid(129_600_000);
    Ok(format!("{} {} {:02}' {:05.2}\"", (h / 360_000) % 30, SIGNS[(h / 10_800_000) as usize], h % 360_000 / 6000, (h % 6000) as f64 / 100.0))
}

/// The lagna and Sun .. Ketu.
fn lons(c: &Ctx) -> [f64; 10] {
    c.nine()
}

fn point_of(pts: &[(String, f64)], name: &str) -> f64 {
    pts.iter().find(|(n, _)| n == name).map_or(0.0, |x| x.1)
}

fn is_varnada(name: &str) -> bool {
    name == "Varnada Lagna" || (name.starts_with('V') && name.len() > 1 && name[1..].chars().all(|ch| ch.is_ascii_digit()))
}

fn hora_lagna(c: &Ctx) -> f64 {
    c.ch.special.as_ref().and_then(|sp| sp.special_lagnas.iter().find(|x| x.0 == "Hora_Lagna")).map_or(0.0, |x| x.1)
}

/// tables._sign_in: a body's sign in division `d`; each varga has its own Varnada Lagnas, from its own lagna and hora lagna.
fn sign_in(c: &Ctx, pts: &[(String, f64)], name: &str, d: i64, opt: &V::VargaOptions) -> Result<i64> {
    if is_varnada(name) {
        let house = if name == "Varnada Lagna" { 0 } else { name[1..].parse::<usize>().unwrap_or(1) - 1 };
        let v = crate::lagnas::varnada_lagnas(V::varga_sign(c.ch.lagna_lon, d, opt)? as f64 * 30.0, V::varga_sign(hora_lagna(c), d, opt)? as f64 * 30.0);
        return Ok(py::index(v[house], 30.0));
    }
    V::varga_sign(point_of(pts, name), d, opt)
}

fn latitudes(c: &Ctx) -> Result<Value> {
    let pos = planet_positions(c.birth.jd_ut(), &c.cfg, Some(&c.birth), false)?;
    let rows = PLANETS[..8].iter().map(|p| {
        let x = &pos.iter().find(|(n, _)| n == p).expect("a graha's place").1;
        vec![p.to_string(), format!("{:.3} deg", x.lon), format!("{:.3} deg/day", x.speed), format!("{:.3} deg", x.lat),
             format!("{:.3} deg/day", x.lat_speed), format!("{:.4} AU", x.dist), format!("{:.6} AU/day", x.dist_speed)]
    }).collect();
    Ok(table(&cols(&["Graha", "Longitude", "Lon Speed", "Latitude", "Lat Speed", "Distance", "Dist Speed"]), rows))
}

fn varga_longitudes(c: &Ctx) -> Result<Value> {
    let opt = c.varga_options();
    let pts = c.points();
    // the minutes are rounded alone: 3Cn60
    let text = |x: f64| -> Result<String> {
        let h = py::rem(x, 360.0);
        let sign = SIGNS.get(py::floordiv(h, 30.0) as usize).ok_or_else(index_error)?;
        Ok(format!("{}{}{:02}", py::rem(h, 30.0) as i64, sign, round(py::rem(h, 1.0) * 60.0)?))
    };
    let lon_in = |n: &str, d: i64| -> Result<f64> {
        let x = V::varga_longitude(point_of(&pts, n), d, &opt)?;
        // the varga's own sign (see sign_in), with the degrees of the rasi Varnada in that varga
        if is_varnada(n) { Ok(sign_in(c, &pts, n, d, &opt)? as f64 * 30.0 + py::rem(x, 30.0)) } else { Ok(x) }
    };
    let mut columns = vec!["Body".to_string()];
    columns.extend(LONGITUDE_DIVISIONS.iter().map(|d| format!("D-{d}")));
    let rows = point_order().iter().map(|n| {
        let mut r = vec![n.clone()];
        for &d in &LONGITUDE_DIVISIONS {
            r.push(text(lon_in(n, d)?)?);
        }
        Ok(r)
    }).collect::<Result<_>>()?;
    Ok(table(&columns, rows))
}

fn rasis(c: &Ctx) -> Result<Value> {
    let opt = c.varga_options();
    let pts = c.points();
    let mut columns = vec!["Body".to_string()];
    columns.extend(V::DIVISIONS.iter().map(|d| format!("D-{d}")));
    let rows = point_order().iter().map(|n| {
        let mut r = vec![n.clone()];
        for &d in &V::DIVISIONS {
            r.push(SIGNS[sign_in(c, &pts, n, d, &opt)?.rem_euclid(12) as usize].to_string());
        }
        Ok(r)
    }).collect::<Result<_>>()?;
    Ok(table(&columns, rows))
}

/// key_info.nava_taras: (tara, meaning, lord, star 1, star 2, star 3) from a point's star.
fn nava(lon: f64) -> Value {
    const NAVA_TARAS: [(&str, &str); 9] = [("Janma", "Birth"), ("Sampat", "Wealth"), ("Vipat", "Danger"), ("Kshema", "Well-being"),
                                           ("Pratyak", "Obstacles"), ("Saadhana", "Achievement"), ("Naidhana", "Death"), ("Mitra", "Friend"),
                                           ("Parama Mitra", "Good friend")];
    let k = nak27(lon);
    let rows = NAVA_TARAS.iter().enumerate().map(|(i, (name, mean))| {
        let mut r = vec![name.to_string(), mean.to_string(), TARA_LORDS[(k + i as i64).rem_euclid(9) as usize].to_string()];
        r.extend((0..3).map(|j| NAKSHATRAS_27[(k + i as i64 + 9 * j).rem_euclid(27) as usize].to_string()));
        r
    }).collect();
    table(&cols(&["Tara", "Meaning", "Lord", "Nakshatra 1", "Nakshatra 2", "Nakshatra 3"]), rows)
}

/// key_info._lord28: the Vimsottari lord of a star of the 28-star wheel; Abhijit's is shown as Uttarashadha's.
fn lord28(k: i64) -> &'static str {
    TARA_LORDS[(if k > 21 { k - 1 } else { k.min(20) }).rem_euclid(9) as usize]
}

/// key_info.special_taras: (name, meaning, star, its lord) on the 28-star wheel.
fn special(lon: f64) -> Value {
    let n28 = nakshatras_28();
    let k = nak28(lon);
    let rows = SPECIAL_TARAS.iter().map(|&(name, mean, d)| {
        let star = (k + d).rem_euclid(28);
        vec![name.to_string(), mean.to_string(), n28[star as usize].to_string(), lord28(star).to_string()]
    }).collect();
    table(&cols(&["Special tara", "Meaning", "Nakshatra", "Lord"]), rows)
}

fn nakshatra_aspects(c: &Ctx) -> Value {
    let n28 = nakshatras_28();
    let l = lons(c);
    let rows = (0..8).map(|p| {
        let lon = l[p + 1];
        let asp: Vec<&str> = NAK_ASPECTS[p].iter().map(|cnt| n28[(nak28(lon) + cnt - 1).rem_euclid(28) as usize]).collect();
        vec![PLANETS[p].to_string(), n28[latta_star(p, lon) as usize].to_string(), n28[nak28(lon) as usize].to_string(), asp.join(" ")]
    }).collect();
    table(&cols(&["Graha", "Latta on", "Occupied Star", "Aspected Stars"]), rows)
}

fn murthis_view(c: &Ctx) -> Result<Value> {
    let l = lons(c);
    let signs: Vec<i64> = l.iter().map(|&x| py::index(x, 30.0)).collect();
    let m = murthis(c.birth.jd_ut(), &signs, py::index(l[2], 30.0), &c.cfg, None, &[])?;
    let rows = (1..10).map(|p| vec![PLANETS[p - 1].to_string(), m[p].clone()]).collect();
    Ok(table(&cols(&["Graha", "Murthi"]), rows))
}

fn anga_grahas(c: &Ctx) -> Value {
    let l = lons(c);
    let natal = &l[1..10];
    let (m, la, u) = (anga_graha(natal, l[2]), anga_graha(natal, l[0]), anga_graha(natal, l[1]));
    let rows = (0..9).map(|i| {
        vec![PLANETS[i].to_string(), m[i].0.into(), m[i].1.into(), la[i].0.into(), la[i].1.into(), u[i].0.into(), u[i].1.into()]
    }).collect();
    table(&cols(&["Graha", "Limb (Moon)", "Result (from Moon)", "Limb (lagna)", "Result (from lagna)", "Limb (Sun)", "Result (from Sun)"]), rows)
}

fn kakshyas_view(c: &Ctx) -> Value {
    let rows = kakshyas(&lons(c)).into_iter().map(|r| {
        r.as_array().map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
    }).collect();
    table(&cols(&["Graha", "Sign", "Kakshya", "Span", "Kakshya lord"]), rows)
}

fn yogi(c: &Ctx) -> Result<Value> {
    let l = lons(c);
    let y = py::rem(l[1] + l[2] + 93.0 + 1.0 / 3.0, 360.0);
    let a = py::rem(y + 186.0 + 2.0 / 3.0, 360.0);
    let lord = |x: f64| TARA_LORDS[(py::floordiv(x, NAK) as i64).rem_euclid(9) as usize].to_string();
    let rows = vec![
        vec!["Yogi".into(), lord(y), lon_text(y)?],
        vec!["Sahayogi".into(), SIGN_LORD.get(py::floordiv(y, 30.0) as usize).ok_or_else(index_error)?.to_string(), "-".into()],
        vec!["Avayogi".into(), lord(a), lon_text(a)?],
    ];
    Ok(table(&cols(&["Title", "Graha in this chart", "Longitude"]), rows))
}

/// tables.HOUSE_ROWS: the grahas, Maandi, the lagna and the 2nd .. 12th bhavas.
fn house_rows() -> Vec<String> {
    let mut v: Vec<String> = PLANETS.iter().map(|s| s.to_string()).collect();
    v.push("Maandi".into());
    v.push("Lagna".into());
    v.extend((1..12).map(|i| format!("{} bhava", ORDINAL[i])));
    v
}

/// tables._house_points: the bodies and cusps of the Pushkara and Mrityu Bhaga lists: (label, the table's row, longitude).
fn house_points(c: &Ctx) -> Result<Vec<(String, String, f64)>> {
    let pts = c.points();
    let middle = c.s.bool("house_cusp_in_middle");
    let cusps: Vec<f64> = panel::bhavas(c, 0)?.iter().map(|&(s, m, _)| if middle { m } else { s }).collect();
    Ok(house_rows().into_iter().map(|n| {
        if n.ends_with("bhava") {
            let i = ORDINAL.iter().position(|o| n.split(' ').next() == Some(*o)).unwrap_or(0);
            (n, "Lagna".to_string(), cusps[i])
        } else {
            let x = point_of(&pts, &n);
            (n.clone(), n, x)
        }
    }).collect())
}

fn pushkaras(c: &Ctx) -> Result<Value> {
    let rows = house_points(c)?.into_iter().map(|(name, _, lon)| {
        let (amsa, bhaga, d) = N::pushkara_position(lon, c.s.bool("pushkara_patel"));
        vec![name, check(amsa), check(bhaga), format!("{d:.4} deg")]
    }).collect();
    Ok(table(&cols(&["Body", "In Pushkaramsa?", "In Pushkara Bhaga?", "From Pushkara Bhaga Center"]), rows))
}

fn mrityu_bhaga(c: &Ctx) -> Result<Value> {
    let rows = house_points(c)?.into_iter().map(|(name, row, lon)| {
        let (d, within) = N::mrityu_bhaga_distance(&row, lon, c.s.bool("mrityu_second_table"), c.s.int("mrityu_location"));
        vec![name, format!("{d:.4} deg"), check(within)]
    }).collect();
    Ok(table(&cols(&["Body", "From Mrityu Bhaga Center", "Within the Trimsamsa (degree)"]), rows))
}

/// key_info.DREKKANA_LABELS: the forms of the 36 drekkanas (BJ ch. 27).
const DREKKANA_LABELS: [[&str; 3]; 12] = [
    ["Ayudha (weapon), Kroora (cruel)", "Mriga (animal), Subha (auspicious)", "Ayudha (weapon), Misra (mixed)"],
    ["Agni (fire), Misra (mixed)", "Mriga (animal)", "-"],
    ["-", "Pakshi (bird)", "Ayudha (weapon)"],
    ["Chatushpada (quadruped)", "Sarpa (snake)", "Sarpa (snake)"],
    ["Chatushpada (quadruped), Kroora (cruel), Pakshi (bird)", "Ayudha (weapon)", "Ayudha (weapon), Kroora (cruel)"],
    ["Agni (fire)", "-", "-"],
    ["-", "Pakshi (bird)", "Ayudha (weapon), Chatushpada (quadruped)"],
    ["Sarpa (snake), Kroora (cruel)", "Sarpa (snake), Kroora (cruel)", "Chatushpada (quadruped), Kroora (cruel)"],
    ["Ayudha (weapon), Chatushpada (quadruped)", "-", "Ayudha (weapon)"],
    ["Nigala, Kroora (cruel), Chatushpada (quadruped)", "-", "Ayudha (weapon)"],
    ["Pakshi (bird), Kroora (cruel)", "Agni (fire)", "-"],
    ["-", "-", "Sarpa (snake)"],
];

pub(super) fn drekkana_labels(lon: f64) -> Result<&'static str> {
    let x = py::rem(lon, 360.0);
    DREKKANA_LABELS.get(py::floordiv(x, 30.0) as usize).and_then(|r| r.get(py::floordiv(py::rem(x, 30.0), 10.0) as usize)).copied()
        .ok_or_else(index_error)
}

fn drekkanas(c: &Ctx) -> Result<Value> {
    let pts = c.points();
    let rows = house_rows().into_iter().enumerate().map(|(i, n)| {
        let lon = if n.ends_with("bhava") { c.ch.lagna_lon + 30.0 * (i as f64 - 10.0) } else { point_of(&pts, &n) };
        Ok(vec![n, drekkana_labels(lon)?.to_string()])
    }).collect::<Result<_>>()?;
    Ok(table(&cols(&["Body", "Drekkana occupied"]), rows))
}

/// tables.ORDINAL_TEXT: 1st, 2nd, 3rd, 4th .. 11th, 12th, 13th .. 20th, 21st, 22nd.
fn ordinal_text(n: i64) -> String {
    let k = if n < 20 { n } else { n.rem_euclid(10) };
    format!("{n}{}", match k {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    })
}

fn special_tithis(c: &Ctx) -> Value {
    const NAMES: [&str; 14] = ["Pratipat", "Dwitiya", "Tritiya", "Chaturthi", "Panchami", "Shashthi", "Sapthami", "Ashtami", "Navami", "Dasami",
                               "Ekadasi", "Dwadasi", "Trayodasi", "Chaturdasi"];
    const DEITIES: [&str; 15] = ["Kaameswari", "Bhaga Maalini", "Nitya Klinna", "Bherunda", "Vahni Vaasini", "Vajreswari", "Siva Dooti", "Tvarita",
                                 "Kula Sundari", "Nitya", "Neela Pataaka", "Vijaya", "Sarva Mangala", "Jwaalaa Maalini", "Chitra"];
    const TITHI_PLANETS: [&str; 8] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu"];
    const SEEDS_31_36: [i64; 6] = [3, 6, 4, 2, 1, 4];
    const SPECIAL: [&str; 12] = ["Janma", "Dhana", "Bhratri", "Matri", "Putra", "Satru", "Kalatra", "Mrityu", "Bhagya", "Karma", "Laabha", "Vyaya"];
    let tithi_name = |n: i64| match n {
        15 => "Pournimasya".to_string(),
        30 => "Amavasya".to_string(),
        _ => format!("{}{}", if n < 15 { "Sukla " } else { "Krishna " }, NAMES[((n - 1).rem_euclid(15)) as usize]),
    };
    let tithi_lord = |n: i64| if n == 30 { "Rahu" } else { TITHI_PLANETS[((n - 1).rem_euclid(15)).rem_euclid(8) as usize] };
    let (moon, sun) = (c.lon("Moon"), c.lon("Sun"));
    let rows = (1..37i64).map(|k| {
        let x = py::rem(py::rem(moon - sun, 360.0) * k as f64, 360.0);
        let n = (x / 12.0) as i64 + 1;
        let mut name = format!("{} tithi", SPECIAL[((k - 1) % 12) as usize]);
        if k > 12 {
            name += &format!(" (cycle {})", (k - 1) / 12 + 1);
        }
        let seed = if k <= 30 { k } else { SEEDS_31_36[(k - 31) as usize] };
        let left = (12.0 * n as f64 - x) / 12.0;
        let paksha_index = if n > 15 { n - 15 } else { n };
        vec![name, seed.to_string(), tithi_name(n), format!("{}%", (left * 100.0) as i64), tithi_lord(n).to_string(),
             DEITIES[((n - 1).rem_euclid(15)) as usize].to_string(), ordinal_text(n),
             format!("{} in {} half", ordinal_text(paksha_index), if n <= 15 { "Brighter" } else { "Darker" })]
    }).collect();
    table(&cols(&["Special Tithi", "Seed", "Name", "% left", "Lord", "Deity", "Index", "Index in paksha"]), rows)
}

pub(super) fn karakas(c: &Ctx) -> Value {
    let l = lons(c);
    let signs: Vec<i64> = l.iter().map(|&x| py::index(x, 30.0)).collect();
    let slots = N::chara_karaka_slots(&l, &signs, c.s.int("chara_karakas"));
    let meanings = crate::data::string_tables()["karaka_meanings"].as_array().cloned().unwrap_or_default();
    let rows = N::KARAKA_SLOTS.iter().zip(meanings.iter()).zip(slots.iter()).filter(|(_, &i)| i != 0)
        .map(|((k, m), &i)| vec![k.to_string(), BODIES[i].to_string(), m.as_str().unwrap_or("").to_string()]).collect();
    table(&cols(&["Chara karaka", "Graha", "Meaning of portfolio"]), rows)
}

fn retro(c: &Ctx) -> Vec<bool> {
    std::iter::once(false).chain(PLANETS.iter().map(|p| c.retrograde(p))).collect()
}

fn combustion(c: &Ctx) -> Value {
    let l = lons(c);
    let r = retro(c);
    let classical = c.s.bool("combustion_classical");
    let rows = (if classical { 2 } else { 3 }..8).map(|p| {
        vec![BODIES[p].to_string(), check(N::is_combust(p, &l, &r, c.s.bool("combustion_by_motion"), classical))]
    }).collect();
    table(&cols(&["Graha", "Combust?"]), rows)
}

fn graha_yuddha(c: &Ctx) -> Value {
    let war = N::planetary_war(&lons(c));
    let rows = war.iter().map(|&(p, (wins, loses))| vec![BODIES[p].to_string(), check(wins), check(loses)]).collect();
    table(&cols(&["Graha", "Wins?", "Loses?"]), rows)
}

fn brahma_rudra(c: &Ctx) -> Result<Value> {
    let jc = JChart::with_options(&c.ch, &c.varga_options())?;
    let dc = DasaChart::new(jc, &c.ch, Value::Null, c.nakshatra_correction);
    let (b, r, m) = super::longevity::brahma_rudra_maheswara(&dc);
    let rows = [("Brahma", b), ("Rudra", r), ("Maheswara", m)].iter().map(|(n, p)| vec![n.to_string(), BODIES[*p].to_string()]).collect();
    Ok(table(&cols(&["Special Deity", "Graha in this chart"]), rows))
}

fn malicious(c: &Ctx) -> Result<Value> {
    let rows = super::longevity::malicious_divisions(c.ch.lagna_lon, c.lon("Moon"))?.into_iter().map(|(n, l)| vec![n, l.to_string()]).collect();
    Ok(table(&cols(&["Malicious Division", "Lord"]), rows))
}

fn sahams(c: &Ctx) -> Result<Value> {
    let is_day = day_lords(&mut swisseph::lock(), &c.birth, &c.cfg, true, 0, 1)?["is_day"].as_bool().unwrap_or(true);
    let l = lons(c);
    let xs = crate::sahams::saham_longitudes(&l[..8], is_day);
    let meanings = crate::data::string_tables()["sahama_meanings"].as_array().cloned().unwrap_or_default();
    let rows = crate::sahams::SAHAMA_NAMES.iter().rev().zip(xs.iter()).zip(meanings.iter()).map(|((n, &x), m)| {
        let star = crate::data::string_tables()["nakshatra_abbr"].get((x * 0.075) as usize).and_then(Value::as_str).ok_or_else(index_error)?;
        Ok(vec![format!("{n} Sahama"), lon_text(x)?, star.to_string(), m.as_str().unwrap_or("").to_string()])
    }).collect::<Result<_>>()?;
    Ok(table(&cols(&["Sahama name", "Position", "Nakshatra", "Meaning of sahama"]), rows))
}

/// The options of Planetary Aspect Evaluation: the chart and the varga of the aspecting grahas and of the aspected points.
struct AspectOptions {
    natal: Option<Ctx>,
    aspecting_varga: i64,
    aspected_varga: i64,
    aspecting_natal: bool,
    aspected_natal: bool,
}

fn aspect_evaluation(c: &Ctx, o: &AspectOptions) -> Result<Value> {
    let opt = c.varga_options();
    let chart_of = |natal: bool| if natal { o.natal.as_ref().unwrap_or(c) } else { c };
    let source = |natal: bool, d: i64| -> Result<Vec<f64>> { lons(chart_of(natal)).iter().map(|&x| V::varga_longitude(x, d, &opt)).collect() };
    let from_planets = source(o.aspecting_natal, o.aspecting_varga)?;
    let l = source(o.aspected_natal, o.aspected_varga)?;
    // the aspecting and aspected grahas are the same chart's
    let same = o.aspecting_varga == o.aspected_varga && (o.aspecting_natal == o.aspected_natal || o.natal.is_none());
    let row = |label: String, target: f64, skip: usize| -> Result<Vec<String>> {
        let mut r = vec![label, lon_text(target)?];
        for p in 1..10 {
            let v = SB::aspect_value(target - from_planets[p], p as i64, true);
            r.push(if v != 0.0 && p != skip { format!("{v:.2}%") } else { "-".into() });
        }
        Ok(r)
    };
    let mut rows = Vec::new();
    // Rahu and Ketu don't count on each other: none from Ketu on Rahu's own row, nor from Rahu on Ketu's; the nodes count backward
    for (k, name) in BODIES.iter().enumerate() {
        for h in 0..12 {
            let label = if h == 0 { name.to_string() } else { format!("{} from {}", ORDINAL[h], name) };
            let step = if k >= 8 { -30.0 } else { 30.0 };
            let skip = if same && h == 0 && k >= 8 { 17 - k } else { 0 };
            rows.push(row(label, l[k] + step * h as f64, skip)?);
        }
    }
    let pts = chart_of(o.aspected_natal).points();
    for n in point_order().iter().skip(10) {
        let x = V::varga_longitude(pts.iter().find(|(m, _)| m == n).map_or(0.0, |x| x.1), o.aspected_varga, &opt)?;
        rows.push(row(n.clone(), x, 0)?);
    }
    let mut columns = vec!["Aspected Body".to_string(), format!("Longitude (in D-{})", o.aspected_varga)];
    columns.extend(PLANETS.iter().map(|p| p.to_string()));
    Ok(table(&columns, rows))
}

// The Strengths lists

/// tables._avasthas: the avasthas of Sun .. Ketu, the alertness and mood in D-`varga`.
pub(super) fn avasthas_of(c: &Ctx, varga: i64) -> Result<Vec<(&'static str, Map<String, Value>)>> {
    let opt = c.varga_options();
    let points = lons(c);
    let r = retro(c);
    // as ayurdaya.Natal.combust: Mars .. Saturn by the fixed-orb rule, the Moon within 12 degrees
    let combust: Vec<bool> = (1..10).map(|p| {
        if p == 2 {
            py::rem(points[2] - points[1], 360.0).min(py::rem(points[1] - points[2], 360.0)) <= 12.0
        } else {
            N::is_combust(p, &points, &r, c.s.bool("combustion_by_motion"), c.s.bool("combustion_classical"))
        }
    }).collect();
    let day = strengths_day(c)?;
    let varga_signs: Option<Vec<i64>> = if varga == 1 {
        None
    } else {
        Some(PLANETS.iter().map(|p| V::varga_sign(c.lon(p), varga, &opt)).collect::<Result<_>>()?)
    };
    Ok(crate::avasthas::graha_avasthas(&points[1..], c.ch.lagna_lon, day["janma_ghatis"].as_f64().unwrap_or(0.0), c.s.bool("avastha_compound"),
                                       varga_signs.as_deref(), Some(&combust)))
}

fn strengths_day(c: &Ctx) -> Result<Value> {
    day_lords(&mut swisseph::lock(), &c.birth, &c.cfg, c.s.bool("kaala_day_night_separate"), c.s.int("weekday_definition"), c.s.int("mahakala_definition"))
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => (if *b { "True" } else { "False" }).into(),
        v => v.to_string(),
    }
}

pub(super) fn avasthas(c: &Ctx, varga: i64) -> Result<Value> {
    let av = avasthas_of(c, varga)?;
    let rows = av.iter().map(|(p, m)| vec![p.to_string(), text_of(&m["age_name"]), text_of(&m["alertness_name"]), text_of(&m["mood_names"])]).collect();
    Ok(table(&[s("Graha"), s("Age"), format!("Alertness (D-{varga})"), format!("Mood (D-{varga})")], rows))
}

fn s(x: &str) -> String {
    x.to_string()
}

/// tables.sign_dignity: exalted, debilitated, moolatrikona or own sign, or "": by BPHS degrees in the rasi, by the sign
/// alone for the nodes and in a varga (`lon` None).
pub(super) fn sign_dignity(p: usize, lon: Option<f64>, sign: i64) -> &'static str {
    if let (true, Some(lon)) = (p <= 7, lon) {
        let d = N::graha_dignity(PLANETS[p - 1], lon);
        return if ["Exalted", "Debilitated", "Moolatrikona", "Own Sign"].contains(&d) { d } else { "" };
    }
    if SS::exaltation(p) == sign {
        "Exalted"
    } else if SS::debilitation(p) == sign {
        "Debilitated"
    } else if lon.is_none() && SS::moolatrikona(p) == sign {
        "Moolatrikona"
    } else if SS::owns_sign(p, sign) {
        "Own Sign"
    } else {
        ""
    }
}

fn avasthas_parashara(c: &Ctx, varga: i64) -> Result<Value> {
    let av = avasthas_of(c, varga)?;
    let opt = c.varga_options();
    let rasi = |i: usize, p: &str| sign_dignity(i, Some(c.lon(p)), py::index(c.lon(p), 30.0).rem_euclid(12));
    let rows = av.iter().enumerate().map(|(k, (p, m))| {
        let i = k + 1;
        let vrg = if varga == 1 { rasi(i, p) } else { sign_dignity(i, None, V::varga_sign(c.lon(p), varga, &opt)?) };
        let why: Vec<String> = m["parashara_mood_why"].as_array().map(|a| a.iter().map(text_of).collect()).unwrap_or_default();
        Ok(vec![p.to_string(), text_of(&m["age_name"]), text_of(&m["parashara_alertness_name"]), text_of(&m["parashara_mood_names"]),
                rasi(i, p).to_string(), vrg.to_string(), text_of(&m["age_why"]), text_of(&m["parashara_alertness_why"]), why.join("; ")])
    }).collect::<Result<_>>()?;
    Ok(table(&[s("Graha"), s("Age"), format!("Alertness (D-{varga})"), format!("Mood (D-{varga})"), s("Dignity (D-1)"), format!("Dignity (D-{varga})"),
               s("Why age"), s("Why alertness"), s("Why mood")], rows))
}

pub(super) fn sayanadi(c: &Ctx) -> Result<Value> {
    let av = avasthas_of(c, 1)?;
    let rows = av.iter().map(|(p, m)| {
        let mut r = vec![p.to_string(), text_of(&m["activity_name"])];
        r.extend(m["intensity_names"].as_array().map(|a| a.iter().map(text_of).collect::<Vec<_>>()).unwrap_or_default());
        r
    }).collect();
    let mut columns = vec![s("Graha"), s("Activity")];
    columns.extend((1..6).map(|i| format!("Intensity {i}")));
    Ok(table(&columns, rows))
}

pub(super) fn vaiseshikamsa(c: &Ctx) -> Result<Value> {
    let vai = strengths::vaiseshikamsa_of(c, &strengths_day(c)?)?;
    let name = |n: i64, t: &str| -> Result<String> {
        if n < 2 {
            return Ok(String::new());
        }
        let x = crate::data::string_tables()[t].get((n - 2) as usize).and_then(Value::as_str).ok_or_else(index_error)?;
        Ok(py::strip(x).to_string())
    };
    // vaiseshikamsa_of gives [shad, sapta, dasa, shodasa]
    let rows = PLANETS.iter().zip(vai.iter()).map(|(p, v)| {
        Ok(vec![p.to_string(), name(v[2], "vaiseshikamsa_dasa")?, name(v[3], "vaiseshikamsa_shodasa")?, name(v[1], "vaiseshikamsa_sapta")?,
                name(v[0], "vaiseshikamsa_shad")?])
    }).collect::<Result<_>>()?;
    Ok(table(&cols(&["Vaiseshikamsas", "Dasa Varga (10)", "Shodasa Varga (16)", "Sapta Varga (7)", "Shad Varga (6)"]), rows))
}

fn shadbala(c: &Ctx) -> Result<Shadbala> {
    SB::chart_shadbala(&mut swisseph::lock(), &c.birth, &c.ch, &c.cfg)
}

fn tajaka_balas(c: &Ctx) -> Result<Vec<(&'static str, Value)>> {
    let jc = JChart::with_options(&c.ch, &c.varga_options())?;
    let sb = shadbala(c)?;
    let uchcha: [f64; 7] = std::array::from_fn(|i| sb.get(SEVEN[i], "uchcha"));
    let is_day = day_lords(&mut swisseph::lock(), &c.birth, &c.cfg, true, 0, 1)?["is_day"].as_bool().unwrap_or(true);
    Ok(crate::tajika::tajaka_balas(&jc.signs, &jc.lons, &uchcha, is_day))
}

fn f2(v: &Value) -> String {
    format!("{:.2}", v.as_f64().unwrap_or(0.0))
}

/// Sun .. Saturn's Tajaka balas, by name.
fn seven_balas(c: &Ctx) -> Result<Vec<(&'static str, Value)>> {
    let tb = tajaka_balas(c)?;
    Ok(SEVEN.iter().map(|p| (*p, tb.iter().find(|(n, _)| n == p).map_or(Value::Null, |x| x.1.clone()))).collect())
}

fn pancha(c: &Ctx) -> Result<Value> {
    let tb = seven_balas(c)?;
    let rows = tb.iter().map(|(p, m)| vec![p.to_string(), f2(&m["pancha_vargeeya"]), text_of(&m["pancha_class"])]).collect();
    Ok(table(&cols(&["Graha", "Pancha-vargeeya", "Classification"]), rows))
}

fn dwadasa(c: &Ctx) -> Result<Value> {
    let tb = seven_balas(c)?;
    let rows = tb.iter().map(|(p, m)| {
        let n = m["dwadasa_vargeeya"].as_i64().unwrap_or_else(|| m["dwadasa_vargeeya"].as_f64().unwrap_or(0.0) as i64);
        vec![p.to_string(), format!("{n} (out of 12)")]
    }).collect();
    Ok(table(&cols(&["Graha", "Dwadasa-vargeeya"]), rows))
}

fn harsha(c: &Ctx) -> Result<Value> {
    let tb = seven_balas(c)?;
    let rows = tb.iter().map(|(p, m)| vec![p.to_string(), text_of(&m["harsha"]), text_of(&m["harsha_class"])]).collect();
    Ok(table(&cols(&["Graha", "Harsha Bala", "Bala"]), rows))
}

fn rashmis(c: &Ctx) -> Result<Value> {
    let ra = SB::rashmis_ishta_kashta(&shadbala(c)?);
    let keys = ["uchcha_rashmi", "cheshta_rashmi", "subha", "asubha", "ishta", "kashta"];
    let rows = SEVEN.iter().map(|p| {
        let m = &ra.iter().find(|(n, _)| n == p).expect("a graha's rashmis").1;
        std::iter::once(p.to_string()).chain(keys.iter().map(|k| f2(&m[*k]))).collect()
    }).collect();
    Ok(table(&cols(&["Graha", "Uchcha Rashmi", "Cheshta Rashmi", "Subha Rashmi", "Asubha Rashmi", "Ishta (Parasara)", "Kashta (Parasara)"]), rows))
}

fn shadbala_view(c: &Ctx, columns: &[&str], keys: &[&str]) -> Result<Value> {
    let sb = shadbala(c)?;
    let rows = SEVEN.iter().map(|p| std::iter::once(p.to_string()).chain(keys.iter().map(|k| format!("{:.2}", sb.get(p, k)))).collect()).collect();
    let mut cs = vec![s("Graha")];
    cs.extend(columns.iter().map(|x| x.to_string()));
    Ok(table(&cs, rows))
}

/// charts.relationships in the rasi chart: the class (0 self .. 5 great enemy) of each of Sun .. Ketu to `planet`.
fn friends(c: &Ctx, kind: &str) -> Result<Value> {
    let opt = c.varga_options();
    let signs: Vec<i64> = PLANETS.iter().map(|p| V::varga_sign(c.lon(p), 1, &opt)).collect::<Result<_>>()?;
    let comp = SB::compound_relationships(&signs);
    let rows = (0..9).map(|me| {
        let row: Vec<i64> = match kind {
            "permanent" => SB::NATURAL_RELATIONS_9[me].to_vec(),
            "temporary" => (0..9).map(|j| if j == me { 0 } else if [1, 2, 3, 9, 10, 11].contains(&(signs[j] - signs[me]).rem_euclid(12)) { 2 } else { 4 }).collect(),
            _ => comp[me].clone(),
        };
        std::iter::once(PLANETS[me].to_string()).chain(row.iter().map(|&k| CLASS_NAMES[k as usize].to_string())).collect()
    }).collect();
    let mut columns = vec![s("Graha")];
    columns.extend(PLANET_ABBR.iter().map(|a| a.to_string()));
    Ok(table(&columns, rows))
}

/// (key, name) of the Key Info modes and the Strengths lists, in their menus' order (tables.KEY_INFO, STRENGTH_LISTS).
const KEY_INFO: [(&str, &str); 23] = [
    ("latitudes", "Latitudes, speeds etc"), ("aspects", "Graha Aspect Evaluation"), ("varga_longitudes", "All Divisional Longitudes"),
    ("rasis", "Rasis occupied in all vargas"), ("nava_moon", "Nava Taras (from Moon)"), ("nava_lagna", "Nava Taras (from lagna)"),
    ("special_moon", "Special Taras (from Moon)"), ("special_lagna", "Special Taras (from lagna)"), ("nak_aspects", "Nakshatra Aspects & Latta"),
    ("yogi", "Yogi, Sahayogi, Avayogi"), ("pushkaras", "Pushkaramsas and Pushkara Bhagas"), ("tithis", "Special Tithis"), ("karakas", "Chara Karakas"),
    ("combustion", "Combustion"), ("yuddha", "Graha Yuddha"), ("brahma", "Brahma, Rudra, Maheswara"), ("mrityu", "Distances from Mrityu Bhaga"),
    ("drekkanas", "Graha drekkanas"), ("malicious", "Lords of the 64th navamsa and 22nd drekkana"), ("sahams", "Sahamas"),
    ("friends_natural", "Friendships: natural"), ("friends_temporal", "Friendships: temporary"), ("friends_compound", "Friendships: compound"),
];
const STRENGTH_LISTS: [(&str, &str); 13] = [
    ("sthana", "Shadbala: Sthana"), ("kaala", "Shadbala: Kaala"), ("dig", "Shadbala: Dig"), ("cheshta", "Shadbala: Cheshta"), ("drig", "Shadbala: Drik"),
    ("naisargika", "Shadbala: Naisargika"), ("rashmis", "Ishta-Kashta and Rashmis"), ("vaiseshikamsa", "Vaiseshikamsas"), ("avasthas", "Basic Avasthas"),
    ("sayanadi", "Sayanadi Avasthas"), ("pancha", "Pancha-vargeeya Bala"), ("dwadasa", "Dwadasa-vargeeya Bala"), ("harsha", "Harsha Bala"),
];
/// Starlight's views, in no list
const OTHER_VIEWS: [&str; 4] = ["avasthas_parashara", "murthis", "anga_grahas", "kakshyas"];

fn known(view: &str) -> bool {
    KEY_INFO.iter().chain(STRENGTH_LISTS.iter()).any(|(k, _)| *k == view) || OTHER_VIEWS.contains(&view)
}

fn view_of(c: &Ctx, view: &str, varga: i64, aspects: &AspectOptions) -> Result<Value> {
    Ok(match view {
        "latitudes" => latitudes(c)?,
        "aspects" => aspect_evaluation(c, aspects)?,
        "varga_longitudes" => varga_longitudes(c)?,
        "rasis" => rasis(c)?,
        "nava_moon" => nava(c.lon("Moon")),
        "nava_lagna" => nava(c.ch.lagna_lon),
        "special_moon" => special(c.lon("Moon")),
        "special_lagna" => special(c.ch.lagna_lon),
        "nak_aspects" => nakshatra_aspects(c),
        "yogi" => yogi(c)?,
        "pushkaras" => pushkaras(c)?,
        "tithis" => special_tithis(c),
        "karakas" => karakas(c),
        "combustion" => combustion(c),
        "yuddha" => graha_yuddha(c),
        "brahma" => brahma_rudra(c)?,
        "mrityu" => mrityu_bhaga(c)?,
        "drekkanas" => drekkanas(c)?,
        "malicious" => malicious(c)?,
        "sahams" => sahams(c)?,
        "friends_natural" => friends(c, "permanent")?,
        "friends_temporal" => friends(c, "temporary")?,
        "friends_compound" => friends(c, "compound")?,
        "sthana" => shadbala_view(c, &["Sthana Bala", "Uchcha", "Saptavargaja", "Oja Yugma", "Kendra", "Drekkana"],
                                  &["sthana", "uchcha", "saptavargaja", "oja_yugma", "kendra", "drekkana"])?,
        "kaala" => shadbala_view(c, &["Kaala Bala", "Natonnata", "Paksha", "Tribhaga", "Abda", "Maasa", "Vaara", "Hora", "Ayana", "Yuddha"],
                                 &["kala", "natonnata", "paksha", "tribhaga", "abda", "masa", "vara", "hora", "ayana", "yuddha"])?,
        "dig" => shadbala_view(c, &["DigBala"], &["dig"])?,
        "cheshta" => shadbala_view(c, &["Cheshta Bala"], &["cheshta"])?,
        "drig" => shadbala_view(c, &["DrikBala"], &["drig"])?,
        "naisargika" => shadbala_view(c, &["Naisargika Bala"], &["naisargika"])?,
        "rashmis" => rashmis(c)?,
        "vaiseshikamsa" => vaiseshikamsa(c)?,
        "avasthas" => avasthas(c, varga)?,
        "avasthas_parashara" => avasthas_parashara(c, varga)?,
        "sayanadi" => sayanadi(c)?,
        "pancha" => pancha(c)?,
        "dwadasa" => dwadasa(c)?,
        "harsha" => harsha(c)?,
        "murthis" => murthis_view(c)?,
        "anga_grahas" => anga_grahas(c),
        "kakshyas" => kakshyas_view(c),
        _ => return Err(Error::Invalid("view: one of the tables".into())),
    })
}

/// A TableReq's `options` (the aspect evaluation's), checked as the request model checks them: an object whose keys are
/// the aspect evaluation's. A value the Python would take in a way of its own (not a division, not a flag) is left to it.
fn options_of(b: &Value) -> Result<Option<&Map<String, Value>>> {
    let m = match b.get("options") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Object(m)) => m,
        Some(_) => return Err(Error::Invalid("options: an object".into())),
    };
    let allowed = ["aspecting_varga", "aspected_varga", "aspecting_natal", "aspected_natal", "natal"];
    if m.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err(Error::Invalid("options: unknown options".into()));
    }
    Ok(Some(m))
}

/// service.table's options for the aspect evaluation; the natal chart under the request's settings.
fn aspect_options(m: Option<&Map<String, Value>>, settings: Option<&Value>) -> Result<AspectOptions> {
    let mut o = AspectOptions { natal: None, aspecting_varga: 1, aspected_varga: 1, aspecting_natal: false, aspected_natal: false };
    let Some(m) = m.filter(|m| !m.is_empty()) else { return Ok(o) };
    let not_ported = || Error::NotPorted("an aspect evaluation option of another type");
    for (k, v) in m {
        match k.as_str() {
            "aspecting_varga" | "aspected_varga" => {
                let d = v.as_i64().filter(|d| V::DIVISIONS.contains(d)).ok_or_else(not_ported)?;
                if k == "aspecting_varga" { o.aspecting_varga = d } else { o.aspected_varga = d }
            }
            "aspecting_natal" | "aspected_natal" => {
                let f = v.as_bool().ok_or_else(not_ported)?;
                if k == "aspecting_natal" { o.aspecting_natal = f } else { o.aspected_natal = f }
            }
            _ => {}
        }
    }
    o.natal = match m.get("natal") {
        None | Some(Value::Null) => None,
        // a natal birth the Python can't read is its ValidationError inside the route: a 500
        Some(n) => Some(ctx::raw(n, settings).map_err(|e| match e {
            Error::Invalid(m) => Error::Internal(m),
            e => e,
        })?),
    };
    Ok(o)
}

/// POST /api/table: one list view of the chart.
pub fn table_view(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let view = b.get("view").and_then(coerce::string).filter(|v| known(v)).ok_or_else(|| Error::Invalid("view: one of the tables".into()))?.to_string();
    let varga = match b.get("varga") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("varga: one of the divisions".into()))?,
    };
    let options = options_of(&b)?;
    let c = ctx::from_body(&b)?;
    let aspects = if view == "aspects" { aspect_options(options, b.get("settings"))? } else { aspect_options(None, None)? };
    ctx::apply_process_wide(&c.s); // a natal chart read for the options set them too
    view_of(&c, &view, varga, &aspects)
}

/// GET /api/tables: the Key Info modes and the Strengths lists.
pub fn listing(_req: &Request) -> Result<Value> {
    let list = |l: &[(&str, &str)]| -> Vec<Value> { l.iter().map(|(k, n)| json!({"key": k, "name": n})).collect() };
    Ok(json!({"key_info": list(&KEY_INFO), "strengths": list(&STRENGTH_LISTS)}))
}
