//! The Basics page (server/basics.py): POST /api/basics, the Key Info list, the Core Info lines, the small ashtakavarga
//! and the rasi and navamsa placements; POST /api/amsa, which ruler's part each body falls in (Basics > Amsa rulers).

use serde_json::{json, Map, Value};

use super::av;
use super::ctx::{self, Ctx, PLANETS, PLANET_ABBR, SIGNS};
use super::keyinfo::{point_order, points_table, user_points};
use super::{body, Request};
use crate::ashtakavarga as A;
use crate::coerce;
use crate::data::point_abbr;
use crate::ephemeris::{day_lords, day_night_span, panchanga, sun::shifted_day, sunrise_sunset};
use crate::error::{Error, Result};
use crate::py;
use crate::pydt::DateTime;
use crate::vargas as V;
use crate::vargas_tables::{AMSA_NATURE, D60_MALEFIC, D60_MEANINGS};

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
                            "December"];

/// Python's round() of a float, to an int (half to even); NaN and the infinities are its ValueError and OverflowError.
fn round(x: f64) -> Result<i64> {
    if x.is_finite() { Ok(x.round_ties_even() as i64) } else { Err(Error::Value("cannot convert float to integer".into())) }
}

/// basics._hms: "h:mm:ss", the seconds rounded; `wrap` keeps it within a day.
fn hms(hours: f64, wrap: bool) -> Result<String> {
    let mut s = round(hours * 3600.0)?;
    if wrap {
        s = s.rem_euclid(86400);
    }
    Ok(format!("{}:{:02}:{:02}", s.div_euclid(3600), s.rem_euclid(3600) / 60, s.rem_euclid(60)))
}

/// basics._hms12: "h:mm:ss AM".
fn hms12(hours: f64, wrap: bool) -> Result<String> {
    let mut s = round(hours * 3600.0)?;
    if wrap {
        s = s.rem_euclid(86400);
    }
    let h24 = s.div_euclid(3600);
    let (m, sec) = (s.rem_euclid(3600) / 60, s.rem_euclid(60));
    let h12 = match h24.rem_euclid(12) {
        0 => 12,
        h => h,
    };
    Ok(format!("{}:{:02}:{:02} {}", h12, m, sec, if h24 < 12 { "AM" } else { "PM" }))
}

/// basics._ordinal: 1st, 2nd, 3rd, 4th .. 11th .. 21st.
fn ordinal(n: i64) -> String {
    let suf = if (10..=20).contains(&n.rem_euclid(100)) {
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

/// basics._dms: degrees, minutes and seconds of an angle's size, the seconds rounded.
fn dms(deg: f64) -> Result<(i64, i64, i64)> {
    let s = round(deg.abs() * 3600.0)?;
    Ok((s.div_euclid(3600), s.rem_euclid(3600) / 60, s.rem_euclid(60)))
}

fn table(name: &str, i: i64) -> Result<&'static str> {
    crate::data::string_tables()[name].get(i as usize).and_then(Value::as_str)
        .ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))
}

fn abbr(i: i64) -> Result<&'static str> {
    point_abbr().get(i as usize).map(String::as_str).ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))
}

/// basics.core_info: the [label, value] lines of the Core Info text.
pub fn core_info(c: &Ctx) -> Result<Vec<[String; 2]>> {
    let b = &c.birth;
    let mut sw = swisseph::lock();
    let p = panchanga(&mut sw, b, c.lon("Sun"), c.lon("Moon"), py::index(c.ch.lagna_lon, 30.0), &c.cfg)?;
    let d = day_lords(&mut sw, b, &c.cfg, c.s.bool("kaala_day_night_separate"), c.s.int("weekday_definition"), c.s.int("mahakala_definition"))?;
    let planet = ["", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu"];
    let int = |v: &Value| v.as_i64().unwrap_or(0);
    let left = |tab: &str, k: &str| -> Result<String> {
        Ok(format!("{} ({}) ({:.2}% left)", table(tab, int(&p[k]))?, abbr(int(&p[format!("{k}_lord")]))?,
                   p[format!("{k}_left")].as_f64().unwrap_or(0.0) * 100.0))
    };
    let span = day_night_span(&mut sw, b, &c.cfg, false)?;
    let shifted = span.vedic_sunrise_hours < 0.0; // born before that day's sunrise: the previous day's is shown
    let sun = sunrise_sunset(&mut sw, &shifted_day(b, if shifted { -1 } else { 0 }), &c.cfg)?;
    drop(sw);
    let day_label = if shifted {
        let prev = DateTime::date(b.year as i64, b.month as i64, b.day as i64)?.plus(-86_400_000_000)?;
        format!(" ({} {})", MONTHS[(prev.month - 1) as usize], prev.day)
    } else {
        String::new()
    };
    let (lon_d, lon_m, lon_s) = dms(b.longitude_east)?;
    let (lat_d, lat_m, lat_s) = dms(b.latitude)?;
    let ay_s = c.ch.ayanamsa.abs() * 3600.0;
    let tz = format!("{} ({} of GMT)", hms(b.tz_east_hours.abs(), false)?, if b.tz_east_hours >= 0.0 { "East" } else { "West" });
    let planet_of = |v: &Value| -> Result<&str> { planet.get(int(v) as usize).copied().ok_or_else(|| Error::Internal("IndexError".into())) };
    let int_of = |x: f64| -> Result<i64> { py::trunc(x).ok_or_else(|| Error::Value("cannot convert float to integer".into())) };
    let lines: Vec<(&str, String)> = vec![
        ("Date", format!("{} {} {}", ordinal(b.day as i64), MONTHS[(b.month - 1) as usize], b.year)),
        ("Time", hms12(b.hour_local, false)?), // the zone has its own row
        ("Time Zone", tz),
        ("Place", format!("{} {} {:02}' {:02}\", {} {} {:02}' {:02}\"", lon_d, if b.longitude_east >= 0.0 { "E" } else { "W" }, lon_m, lon_s,
                          lat_d, if b.latitude >= 0.0 { "N" } else { "S" }, lat_m, lat_s)),
        ("Altitude", format!("{:.2} meters", b.altitude_m)),
        ("Lunar Yr-Mo", format!("{} - {}{}", table("samvatsaras", int(&p["samvatsara"]))?, ["", "Nija ", "Adhika "][int(&p["adhika"]) as usize],
                                table("lunar_months", int(&p["lunar_month"]))?)),
        ("Tithi", left("tithis", "tithi")?),
        ("Vedic Weekday", format!("{} ({})", table("weekdays", int(&d["weekday"]))?, abbr(int(&d["weekday"]) + 1)?)),
        ("Nakshatra", left("nakshatras", "nakshatra")?),
        ("Yoga", left("yogas", "yoga")?),
        ("Karana", left("karanas", "karana")?),
        ("Hora Lord", format!("{} (5 min sign: {})", planet_of(&d["hora_lord"])?, SIGNS[int(&d["hora_5min_sign"]).rem_euclid(12) as usize])),
        ("Mahakala Hora", format!("{} (5 min sign: {})", planet_of(&d["mahakala_hora_lord"])?,
                                  SIGNS[int(&d["mahakala_hora_5min_sign"]).rem_euclid(12) as usize])),
        ("Kaala Lord", format!("{} (Mahakala: {})", planet_of(&d["kaala_lord"])?, planet_of(&d["mahakala_kaala_lord"])?)),
        ("Sunrise", hms12(sun.sunrise_hours, true)? + &day_label),
        ("Sunset", hms12(sun.sunset_hours, true)? + &day_label),
        ("Janma Ghatis", format!("{:.4}", d["janma_ghatis"].as_f64().unwrap_or(0.0))),
        // "%d-%02d-%05.2f": the degrees and minutes floored as floats, then cut to ints
        ("Ayanamsa", format!("{}-{:02}-{:05.2}", int_of(py::floordiv(ay_s, 3600.0))?, int_of(py::floordiv(py::rem(ay_s, 3600.0), 60.0))?,
                             py::rem(ay_s, 60.0))),
        ("Sidereal Time", hms(c.ch.local_sidereal_time_hours, true)?),
    ];
    Ok(lines.into_iter().map(|(k, v)| [k.to_string(), v]).collect())
}

/// basics.small_av: the lagna and Sun .. Saturn's signs, their BAV and SAV.
fn small_av(c: &Ctx) -> Value {
    let mut signs = vec![py::index(c.ch.lagna_lon, 30.0)];
    signs.extend(PLANETS[..7].iter().map(|p| py::index(c.lon(p), 30.0)));
    let (parasara, definition, bhava_driven) = av::options(&c.s);
    let r = A::ashtakavarga_tables(&signs, &parasara, definition, bhava_driven, false);
    json!({"signs": signs, "bav": r.bav, "sav": r.sav})
}

/// Twelve empty boxes, keyed "0" .. "11" as the Python's dict of ints is written.
fn boxes() -> Vec<Vec<String>> {
    vec![Vec::new(); 12]
}

fn boxes_json(b: Vec<Vec<String>>) -> Value {
    Value::Object(b.into_iter().enumerate().map(|(i, v)| (i.to_string(), json!(v))).collect::<Map<String, Value>>())
}

/// A sign as a box's key; one past the twelve is the Python's KeyError.
fn slot(sign: i64) -> Result<usize> {
    if (0..12).contains(&sign) { Ok(sign as usize) } else { Err(Error::Internal(format!("KeyError: {sign}"))) }
}

/// basics.sign_boxes: the rasi chart's placements, the lagna as "As", a retrograde graha with an R.
fn sign_boxes(c: &Ctx) -> Result<Value> {
    let mut b = boxes();
    b[slot(py::index(c.ch.lagna_lon, 30.0))?].push("As".into());
    for (p, a) in PLANETS.iter().zip(PLANET_ABBR) {
        b[slot(py::index(c.lon(p), 30.0))?].push(format!("{a}{}", if c.retrograde(p) { "R" } else { "" }));
    }
    if let Some(pl) = c.adjusted.as_ref().and_then(|a| a.prasna_lagna) {
        b[slot(py::index(pl, 30.0))?].push("PLag".into());
    }
    Ok(boxes_json(b))
}

/// POST /api/basics: basics.basics.
pub fn basics(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let c = ctx::from_body(&b)?;
    let name = b.get("name").and_then(Value::as_str).unwrap_or("");
    let pts = points_table(&c, 1, &user_points(&c)?, &[])?;
    // by name, the last row of a name winning as the Python's dict has it
    let nav_of = |n: &str| pts.iter().rev().find(|r| r["name"] == n).and_then(|r| r["navamsa"].as_i64()).unwrap_or(0);
    let mut nav = boxes();
    nav[slot(nav_of("Lagna"))?].push("As".into());
    for (p, a) in PLANETS.iter().zip(PLANET_ABBR) {
        nav[slot(nav_of(p))?].push(a.to_string());
    }
    if c.adjusted.as_ref().is_some_and(|a| a.prasna_lagna.is_some()) {
        nav[slot(nav_of("Prasna Lagna"))?].push("PLag".into());
    }
    Ok(json!({"name": name, "points": pts, "core": core_info(&c)?, "av": small_av(&c), "rasi": sign_boxes(&c)?, "navamsa": boxes_json(nav)}))
}

/// basics.AMSA_DIVISIONS: a division of the Amsa rulers form, its varga index (varga_charts.DIVISIONS; D-150 is 25).
fn amsa_index(division: i64) -> Option<usize> {
    if division == 150 {
        return Some(25);
    }
    if ![9, 2, 3, 4, 7, 10, 12, 16, 20, 24, 27, 30, 40, 45, 60].contains(&division) {
        return None;
    }
    V::DIVISIONS.iter().position(|&d| d == division)
}

/// basics.amsa_rulers: which ruler's part each body of the Key Info list falls in, and how kind that ruler is.
pub fn amsa_rulers(c: &Ctx, division: i64) -> Result<Vec<Value>> {
    let varga = amsa_index(division).ok_or_else(|| Error::Invalid("division: an amsa division".into()))?;
    let lons = c.points();
    let opt = c.varga_options();
    let d150_names = c.s.int("d150_names");
    let mut rows = Vec::new();
    for name in point_order() {
        let lon = lons.iter().find(|(n, _)| *n == name).map_or(0.0, |x| x.1);
        let (part, idx, ruler) = V::amsa_ruler(lon, varga, &opt, d150_names);
        let mut row = json!({"name": name, "division": part + 1, "index": idx + 1, "ruler": ruler});
        if division == 60 {
            row["tone"] = json!(if D60_MALEFIC.contains(&(idx + 1)) { "bad" } else { "good" });
            row["meaning"] = json!(D60_MEANINGS[idx as usize]);
        } else if let Some(&(_, _, tone, meaning)) = AMSA_NATURE.iter().find(|n| n.0 == varga && n.1 == ruler) {
            row["tone"] = if tone.is_empty() { Value::Null } else { json!(tone) };
            row["meaning"] = json!(meaning);
        }
        rows.push(row);
    }
    Ok(rows)
}

/// POST /api/amsa.
pub fn amsa(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let division = match b.get("division") {
        None => 9,
        Some(v) => coerce::int(v).filter(|&d| amsa_index(d).is_some()).ok_or_else(|| Error::Invalid("division: an amsa division".into()))?,
    };
    let c = ctx::from_body(&b)?;
    Ok(json!(amsa_rulers(&c, division)?))
}

/// Chakras > Many Vargas, in the order of its panels: title, division (basics.MANY_VARGAS)
const MANY_VARGAS: [(&str, i64); 12] = [("Rasi", 1), ("Navamsa", 9), ("Trimsamsa", 30), ("Drekkana", 3), ("Dasamsa", 10), ("Shashtyamsa", 60),
                                        ("Saptamsa", 7), ("Dwadasamsa", 12), ("Vimsamsa", 20), ("Siddhamsa", 24), ("Shodasamsa", 16), ("Hora", 2)];

/// basics.VARGA_NAMES: each division's name.
fn varga_name(n: i64) -> &'static str {
    if let Some((t, _)) = MANY_VARGAS.iter().find(|(_, d)| *d == n) {
        return t;
    }
    match n {
        4 => "Chaturthamsa",
        5 => "Panchamsa",
        6 => "Shashthamsa",
        8 => "Ashtamsa",
        11 => "Rudramsa",
        27 => "Nakshatramsa",
        40 => "Khavedamsa",
        45 => "Akshavedamsa",
        81 => "Navanavamsa",
        108 => "Ashtottaramsa",
        _ => "Dwadasa-Dwadasamsa",
    }
}

/// POST /api/vargas: basics.many_vargas, the lagna and nine grahas in each panel, in the chosen scheme of each division.
pub fn vargas(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let divisions: Vec<i64> = match b.get("divisions") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.iter().map(|v| coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("divisions: the divisions".into())))
            .collect::<Result<_>>()?,
        Some(_) => return Err(Error::Invalid("divisions: a list".into())),
    };
    let c = ctx::from_body(&b)?;
    let opt = c.varga_options();
    let mut lons = vec![("As", c.ch.lagna_lon)];
    lons.extend(PLANETS.iter().zip(PLANET_ABBR).map(|(p, a)| (a, c.lon(p))));
    let ns: Vec<i64> = if divisions.is_empty() { MANY_VARGAS.iter().map(|x| x.1).collect() } else { divisions };
    let panels = ns.iter().map(|&n| {
        let mut b = boxes();
        for (label, lon) in &lons {
            b[slot(V::varga_sign(*lon, n, &opt)?)?].push(label.to_string());
        }
        let title = varga_name(n);
        Ok(json!({"title": if n == 1 { title.to_string() } else { format!("{title} D-{n}") }, "lagna": V::varga_sign(c.ch.lagna_lon, n, &opt)?,
                  "boxes": boxes_json(b)}))
    }).collect::<Result<Vec<_>>>()?;
    Ok(Value::Array(panels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_python_formats_them() {
        assert_eq!(hms12(0.0, false).unwrap(), "12:00:00 AM");
        assert_eq!(hms12(12.5, false).unwrap(), "12:30:00 PM");
        assert_eq!(hms12(25.0, false).unwrap(), "1:00:00 PM"); // past midnight after DST: h24 25
        assert_eq!(hms12(-1.0, true).unwrap(), "11:00:00 PM");
        assert_eq!(hms(5.5, false).unwrap(), "5:30:00");
        assert_eq!(ordinal(1), "1st");
        assert_eq!(ordinal(12), "12th");
        assert_eq!(ordinal(22), "22nd");
        assert_eq!(dms(-77.5).unwrap(), (77, 30, 0));
        assert!(!crate::data::string("tithis", 0).is_empty());
    }
}
