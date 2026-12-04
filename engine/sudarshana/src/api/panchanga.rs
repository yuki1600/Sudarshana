//! The Panchanga tab and its Copy menu (server/miscellany.py): POST /api/panchanga, days of the panchanga from the
//! chart's date as the tab prints them; POST /api/panchanga/text, the monthly panchanga, its DP format, the ephemeris at
//! 5:30 am and the planetary movements, as text for the clipboard.

use serde_json::{json, Value};

use super::{body, ctx, found, Request};
use crate::coerce;
use crate::data::string;
use crate::ephemeris::{build_chart, day_lords, house_cusps, jd_to_calendar, julian_day_ut, planet_positions, sunrise_sunset, Birth, Config};
use crate::error::{Error, Result};
use crate::panchanga::{civil_day_panchanga, CivilDay};
use crate::py;
use crate::search::{self as S, Mode};

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
                            "December"];
const SIGNS: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
const PLANETS: [&str; 9] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
const PLANET_ABBR: [&str; 9] = ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];

/// Python's round() of a float, to an int.
fn round(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// "h:mm", a '*' marking a time after midnight.
fn text(mins: i64) -> String {
    format!("{}:{:02}{}", mins.div_euclid(60).rem_euclid(24), mins.rem_euclid(60), if mins >= 1440 { "*" } else { "" })
}

/// miscellany.panchanga_day: one day as the Panchanga tab prints it.
fn panchanga_day(birth: &Birth, y: i32, m: i32, d: i32, cfg: &Config) -> Result<Value> {
    let r = civil_day_panchanga(birth, y, m, d, cfg)?;
    let midnight = julian_day_ut(y, m, d, -birth.tz_east_hours, birth.gregorian);
    // kalams, muhurtas, rises and sets: rounded to the minute
    let at = |jd: f64| text(round((jd - midnight) * 1440.0));
    // ends of the five elements, horas and choghadiyas: cut to the minute
    let cut = |jd: f64| text(((jd - midnight) * 1440.0).floor() as i64);
    let span = |v: (f64, f64)| format!("{} - {}", at(v.0), at(v.1));
    let ends = |now: &[(i64, f64)], first: i64, name: &dyn Fn(i64) -> String, suffix: &str| -> Vec<String> {
        if now.is_empty() {
            return vec![format!("{}{suffix} (whole day)", name(first))];
        }
        now.iter().map(|&(i, end)| format!("{}{suffix} till {}", name(i), cut(end))).collect()
    };
    let table = |t: &'static str| move |i: i64| string(t, i as usize).to_string();
    let karana = |i: i64| string("karanas", crate::ephemeris::day::karana_index(i) as usize).to_string();
    let moon = ends(&r.moon_sign_ends, r.moon_sign, &|s| format!("Moon in {}", SIGNS[s as usize]), "");
    let mut first = vec![string("weekdays", r.weekday as usize).to_string()];
    first.extend(ends(&r.tithi_ends, r.tithi, &table("tithis"), ""));
    let mut second = ends(&r.nakshatra_ends, r.nakshatra, &table("nakshatras"), "");
    second.extend(ends(&r.yoga_ends, r.yoga, &table("yogas"), " yoga"));
    let mut fifth = Vec::new();
    if !r.varjya.is_empty() {
        fifth.push(format!("Varjya: {}", r.varjya.iter().map(|&v| span(v)).collect::<Vec<_>>().join(", ")));
    }
    fifth.push(format!("Durmuhurta: {}", r.durmuhurta.iter().map(|&v| span(v)).collect::<Vec<_>>().join(", ")));
    let mut sixth = vec![format!("Sunrise at {}", at(r.sunrise)), format!("Sunset at {}", at(r.sunset))];
    sixth.extend(moon);
    let lines = [first, second, ends(&r.karana_ends, r.karana, &karana, " karana"),
                 vec![format!("RahuK: {}", span(r.rahu_kala)), format!("GulikaK: {}", span(r.gulika_kala)), format!("YamaG: {}", span(r.yamaganda))],
                 fifth, sixth];
    Ok(json!({
        "date": format!("{} {d}, {y}", MONTHS[(m - 1) as usize]),
        "lines": lines.iter().map(|ln| ln.join(", ")).collect::<Vec<_>>(),
        "horas": r.horas.iter().map(|&(lord, _, end)| json!([PLANET_ABBR[(lord - 1) as usize], cut(end)])).collect::<Vec<_>>(),
        "gouri": r.day_parts.iter().map(|&(i, _, end)| json!([string("gouri_periods", i as usize), cut(end)])).collect::<Vec<_>>(),
    }))
}

/// miscellany.panchanga: `days` days from `offset` days after the chart's date.
fn panchanga_days(birth: &Birth, cfg: &Config, offset: i64, days: i64) -> Result<Value> {
    let noon = julian_day_ut(birth.year, birth.month, birth.day, 12.0, birth.gregorian) + offset as f64;
    let mut out = Vec::new();
    for k in 0..days {
        let (y, m, d, _) = jd_to_calendar(noon + k as f64, birth.gregorian);
        out.push(panchanga_day(birth, y, m, d, cfg)?);
    }
    Ok(Value::Array(out))
}

fn clock(hours: f64) -> String {
    let secs = round(hours * 3600.0).rem_euclid(86400);
    format!("{}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// Copy monthly ephemeris: each day at 5:30 am of the chart's zone, tab-separated.
fn ephemeris_text(birth: &Birth, cfg: &Config, year: i32, month: i32, day: i32, days: i64) -> Result<String> {
    let mut out = vec!["".to_string(), format!("Monthly Ephemeris for {}, {year} (at 5:30 am everyday):", MONTHS[(month - 1) as usize]), "".into(),
                       "Date\tDay\tSunrise\tSunset   \tSidTime    \tSun    \tMoon   \tMars   \tMercury \tJupiter  \tVenus   \tSaturn   \tRahu".into()];
    let first = julian_day_ut(year, month, day, 5.5 - birth.tz_east_hours, birth.gregorian);
    for k in 0..days {
        let (y, m, d, _) = jd_to_calendar(first + k as f64 + birth.tz_east_hours / 24.0, birth.gregorian);
        let at = Birth { year: y, month: m, day: d, hour_local: 5.5, ..birth.clone() };
        let sun = sunrise_sunset(&mut swisseph::lock(), &at, cfg)?;
        let pos = planet_positions(at.jd_ut(), cfg, None, false)?;
        let sid = house_cusps(&mut swisseph::lock(), at.jd_ut(), birth.latitude, birth.longitude_east, "PORPHYRY", cfg)?.armc / 15.0;
        let mut cells = vec![format!("{d}")];
        let weekday = day_lords(&mut swisseph::lock(), &at, cfg, true, 0, 1)?["weekday"].as_i64().unwrap_or(0);
        cells.push(string("weekdays", weekday as usize).to_string());
        cells.extend([clock(sun.sunrise_hours), clock(sun.sunset_hours), clock(sid)]);
        for p in &PLANETS[..8] {
            let lon = pos.iter().find(|(n, _)| n == p).map_or(0.0, |(_, x)| x.lon);
            let secs = round(lon * 3600.0);
            cells.push(format!("{:03}:{:02}:{:02}", secs.div_euclid(3600).rem_euclid(360), secs.rem_euclid(3600).div_euclid(60), secs.rem_euclid(60)));
        }
        out.push(cells.join("\t"));
    }
    Ok(out.join("\n"))
}

fn when(birth: &Birth, jd: f64) -> String {
    let (_, _, d, h) = jd_to_calendar(jd + birth.tz_east_hours / 24.0, birth.gregorian);
    format!("{d}\t{}", clock(h))
}

/// Each planet's "enters" lines of the monthly movements, planet by planet and without the Moon: every move into the
/// next part or, retrograde, the one before, by time.
fn entries(birth: &Birth, cfg: &Config, jd0: f64, jd1: f64, part: f64, names: &'static str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for (i, p) in PLANETS.iter().enumerate() {
        if *p == "Moon" {
            continue;
        }
        let lon = S::body_longitude(i + 1, cfg, Some(birth))?;
        for (j, to) in S::part_entries(&mut |t: f64| lon.at(t), jd0, jd1, part, S::search_step(i + 1, None, false, false), Some(S::max_speed(p)))? {
            out.push(format!("{p}\tenters\t{}\t{}", string(names, to as usize), when(birth, j)));
        }
    }
    Ok(out)
}

/// The body pairs the movements skip: Rahu and Ketu are always opposite, and the Sun, Mercury and Venus cannot get far
/// enough apart.
const NO_ASPECT: [(usize, usize); 4] = [(1, 4), (1, 6), (4, 6), (8, 9)];
/// lon(a) - lon(b), and the label for b counted from a, then for a counted from b (only the 4/10 and 5/9 pairs list the second)
const ASPECTS: [(f64, &str, Option<&str>); 6] = [(270.0, "[4]", Some("[10]")), (150.0, "[8]", None), (240.0, "[5]", Some("[9]")),
                                                 (120.0, "[9]", Some("[5]")), (300.0, "[3]", None), (90.0, "[10]", Some("[4]"))];

/// "Planetary aspects of Jyotish" of the monthly movements: every moment in the span two of the nine are exactly conjunct
/// [C], opposite [S] or in the angles of ASPECTS, by time.
fn aspects(birth: &Birth, cfg: &Config, jd0: f64, jd1: f64) -> Result<Vec<String>> {
    let hits = |a: usize, b: usize, target: f64| -> Result<Vec<f64>> {
        let mut out = Vec::new();
        let mut j = jd0;
        loop {
            j = S::longitude_event(j, a, target, Some(b), Mode::Diff, false, cfg, Some(birth), Some(jd1))?;
            if j > jd1 {
                return Ok(out);
            }
            out.push(j);
        }
    };
    let ab = |p: usize| PLANET_ABBR[p - 1];
    let mut out: Vec<(f64, String)> = Vec::new();
    for a in 1..10 {
        for b in a + 1..10 {
            if (a, b) == (8, 9) {
                continue;
            }
            for j in hits(a, b, 0.0)? {
                out.push((j, format!("{}\t[C]\t{}\t{}", ab(a), ab(b), when(birth, j))));
            }
            if !NO_ASPECT.contains(&(a, b)) {
                for j in hits(a, b, 180.0)? {
                    out.push((j, format!("{}\t[S]\t{}\t{}", ab(a), ab(b), when(birth, j))));
                }
            }
        }
    }
    for a in 1..10 {
        for &(target, first, second) in &ASPECTS {
            for b in 1..10 {
                if a == b || NO_ASPECT.contains(&(a.min(b), a.max(b))) {
                    continue;
                }
                for j in hits(a, b, target)? {
                    out.push((j, format!("{}\t{first}\t{}\t{}", ab(a), ab(b), when(birth, j))));
                    if let Some(s) = second {
                        out.push((j, format!("{}\t{s}\t{}\t{}", ab(b), ab(a), when(birth, j))));
                    }
                }
            }
        }
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0)); // stable, as sorted()
    Ok(out.into_iter().map(|r| r.1).collect())
}

/// Copy monthly planetary movements.
fn movements(birth: &Birth, cfg: &Config, year: i32, month: i32, day: i32, days: i64) -> Result<String> {
    let jd0 = julian_day_ut(year, month, day, -birth.tz_east_hours, birth.gregorian);
    let jd1 = jd0 + days as f64;
    let mut out = vec!["".to_string(), format!("Graha Movements for {}, {year}:", MONTHS[(month - 1) as usize]), "".into(),
                       "Entry of grahas into signs".into(), "".into()];
    out.extend(entries(birth, cfg, jd0, jd1, 30.0, "signs")?);
    out.extend(["".to_string(), "Entry of grahas in nakshatras".into(), "".into()]);
    out.extend(entries(birth, cfg, jd0, jd1, 360.0 / 27.0, "nakshatras")?);
    out.extend(["".to_string(), "Graha aspects of Jyotish:".into(), "".into()]);
    out.extend(aspects(birth, cfg, jd0, jd1)?);
    Ok(out.join("\n"))
}

/// The monthly panchanga, DP format: one tab-separated line a day
const DP_HEAD: &str = "Gregorian Date\tYear\tMonth\tFullDate\tYearName\tAyana\tRitu\tSidSolarMonth\tLunarMonth\tPaksha\tTithi\tTithiEndTime\t\
RahuKala\tDay\tNakshatra\tNakshatraEndTime\tYoga\tKarana\tVarjya1Start\tVarjya1End\tVarjya2Start\tVarjya2End\tDurMuhurta1Start\t\
DurMuhurta1End\tDurMuhurta2Start\tDurMuhurta2End\tSunrise\tSunset\tR1\tL1\tR2\tL2\tR3\tL3\tR4\tL4\tR5\tL5\tR6\tL6\tR7\tL7\tR8\tL8\tR9\tL9\t\
R10\tL10\tR11\tL11\tR12\tL12\t";
const RITUS: [&str; 6] = ["Vasanta", "Grishma", "Varsha", "Sharad", "Hemanta", "Sisira"];

/// One line of the DP format (the Python's shortcut: the columns read from the Panchanga tab's tables; R1 .. L12 are the
/// rising signs and their end times).
fn dp_line(birth: &Birth, y: i32, m: i32, d: i32, cfg: &Config) -> Result<String> {
    let r: CivilDay = civil_day_panchanga(birth, y, m, d, cfg)?;
    let midnight = julian_day_ut(y, m, d, -birth.tz_east_hours, birth.gregorian);
    let at = |jd: f64| {
        let n = round((jd - midnight) * 1440.0);
        format!("{}:{:02}", n.div_euclid(60).rem_euclid(24), n.rem_euclid(60))
    };
    let noon = Birth { year: y, month: m, day: d, hour_local: 12.0, ..birth.clone() };
    let ch = build_chart(&mut swisseph::lock(), &noon, cfg, "PORPHYRY", true)?;
    let p = crate::ephemeris::panchanga(&mut swisseph::lock(), &noon, ch.lon("Sun"), ch.lon("Moon"), crate::lagnas::sign_of(ch.lagna_lon), cfg)?;
    let sun = ch.lon("Sun");
    let trop = py::rem(sun + ch.ayanamsa, 360.0);
    let ayana = if trop >= 270.0 || trop < 90.0 { "Uttarayana" } else { "Dakshinayana" };
    let pairs = |v: &[(f64, f64)], n: usize| -> Vec<String> {
        let mut o: Vec<String> = v.iter().take(n).flat_map(|s| [at(s.0), at(s.1)]).collect();
        o.extend(std::iter::repeat_n(String::new(), 2 * n - 2 * n.min(v.len())));
        o
    };
    let (tithi, tithi_end) = r.tithi_ends.first().map_or((r.tithi, None), |&(i, e)| (i, Some(e)));
    let (star, star_end) = r.nakshatra_ends.first().map_or((r.nakshatra, None), |&(i, e)| (i, Some(e)));
    let end_text = |e: Option<f64>| e.filter(|&x| x != 0.0).map_or(String::new(), at);
    let yoga = r.yoga_ends.first().map_or(r.yoga, |x| x.0);
    let karana = r.karana_ends.first().map_or(r.karana, |x| x.0);
    let int = |k: &str| p[k].as_i64().unwrap_or(0) as usize;
    let mut cells = vec![
        format!("{m}-{d:02}-{y:04}"), format!("{y:04}"), MONTHS[(m - 1) as usize].to_string(), d.to_string(), string("samvatsaras", int("samvatsara")).to_string(),
        ayana.to_string(), RITUS[py::floordiv(py::rem(trop + 30.0, 360.0), 60.0) as usize].to_string(), SIGNS[py::floordiv(sun, 30.0) as usize].to_string(),
        string("lunar_months", int("lunar_month")).to_string(), if tithi < 15 { "Sukla" } else { "Krishna" }.to_string(),
        string("tithis", tithi as usize).to_string(), end_text(tithi_end), format!("{} - {}", at(r.rahu_kala.0), at(r.rahu_kala.1)),
        string("weekdays", r.weekday as usize).to_string(), string("nakshatras", star as usize).to_string(), end_text(star_end),
        string("yogas", yoga as usize).to_string(), string("karanas", crate::ephemeris::day::karana_index(karana) as usize).to_string(),
    ];
    cells.extend(pairs(&r.varjya, 2));
    cells.extend(pairs(&r.durmuhurta, 2));
    cells.extend([at(r.sunrise), at(r.sunset)]);
    let (mut j, end) = (midnight, midnight + 1.0);
    let mut rises: Vec<String> = Vec::new();
    for _ in 0..14 {
        if j >= end {
            break;
        }
        let b = Birth { hour_local: (j - midnight) * 24.0, ..noon.clone() };
        let sign = crate::lagnas::sign_of(build_chart(&mut swisseph::lock(), &b, cfg, "PORPHYRY", true)?.lagna_lon);
        let window = match S::varga_window(j, 0, 1.0, cfg, Some(&b)) {
            Ok(w) => w,
            // past the polar circles, where a sign can rise in a moment or not at all: the rest of the day by the Muhurta
            // tab's scan (an engine change after the port: the Python's "no crossing found", 422)
            Err(Error::Value(m)) if m == "no crossing found" => {
                for (s, _, to) in super::muhurta::lagna_table(&noon, cfg, j, end)? {
                    rises.extend([SIGNS[s as usize].to_string(), at(to)]);
                }
                break;
            }
            Err(e) => return Err(e),
        };
        j += window.1 + 1.0 / 1440.0;
        rises.extend([SIGNS[sign.rem_euclid(12) as usize].to_string(), at(if end < j { end } else { j })]);
    }
    rises.resize(rises.len().max(24), String::new());
    rises.truncate(24);
    cells.extend(rises);
    Ok(cells.join("\t"))
}

/// miscellany.monthly_text: what Copy puts on the clipboard from the Panchanga menu, from a date.
fn monthly_text(birth: &Birth, cfg: &Config, kind: &str, year: i32, month: i32, day: i32, days: i64) -> Result<String> {
    match kind {
        "ephemeris" => return ephemeris_text(birth, cfg, year, month, day, days),
        "movements" => return movements(birth, cfg, year, month, day, days),
        _ => {}
    }
    let noon = julian_day_ut(year, month, day, 12.0, birth.gregorian);
    let mut out = if kind == "dp" { vec![DP_HEAD.to_string()] } else { Vec::new() };
    for k in 0..days {
        let (y, m, d, _) = jd_to_calendar(noon + k as f64, birth.gregorian);
        if kind == "dp" {
            out.push(dp_line(birth, y, m, d, cfg)?);
        } else {
            let r = panchanga_day(birth, y, m, d, cfg)?;
            let lines: Vec<String> = r["lines"].as_array().into_iter().flatten().map(|l| format!("    {},", l.as_str().unwrap_or(""))).collect();
            let pairs = |k: &str| r[k].as_array().into_iter().flatten().map(|p| format!("{} {}", p[0].as_str().unwrap_or(""), p[1].as_str().unwrap_or("")))
                .collect::<Vec<_>>().join(", ");
            out.push(format!("{}:\n{}\n    Horas: {}\n    Gouri Panchanga: {}", r["date"].as_str().unwrap_or(""), lines.join("\n"), pairs("horas"), pairs("gouri")));
        }
    }
    Ok(out.join(if kind == "dp" { "\n" } else { "\n\n" }))
}

fn int_field(b: &Value, key: &str, default: Option<i64>, lo: i64, hi: i64) -> Result<i64> {
    match b.get(key) {
        None => default.ok_or_else(|| Error::Invalid(format!("{key}: required"))),
        Some(v) => coerce::int(v).filter(|x| (lo..=hi).contains(x)).ok_or_else(|| Error::Invalid(format!("{key}: a whole number from {lo} to {hi}"))),
    }
}

/// POST /api/panchanga (PanchangaReq: a chart, an offset in days from its date and how many days).
pub fn panchanga(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let offset = int_field(&b, "offset", Some(0), -36500, 36500)?;
    let days = int_field(&b, "days", Some(7), 1, 31)?;
    let c = super::found(ctx::from_body(&b))?;
    found(panchanga_days(&c.birth, &c.cfg, offset, days))
}

/// POST /api/panchanga/text (PanchangaTextReq: a chart, the kind of text and the dates).
pub fn panchanga_text(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let kind = b.get("kind").and_then(Value::as_str).filter(|k| ["panchanga", "dp", "ephemeris", "movements"].contains(k))
        .ok_or_else(|| Error::Invalid("kind: panchanga, dp, ephemeris or movements".into()))?.to_string();
    let year = int_field(&b, "year", None, i64::MIN, i64::MAX)?;
    if i32::try_from(year).is_err() {
        return Err(Error::NotPorted("a year past 32 bits"));
    }
    let month = int_field(&b, "month", None, 1, 12)?;
    let day = int_field(&b, "day", Some(1), 1, 31)?;
    let days = int_field(&b, "days", Some(31), 1, 366)?;
    let c = super::found(ctx::from_body(&b))?;
    Ok(json!({"text": found(monthly_text(&c.birth, &c.cfg, &kind, year as i32, month as i32, day as i32, days))?}))
}
