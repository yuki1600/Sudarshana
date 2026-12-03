//! The Tajaka and Pravesha modes (server/modes.py `tajaka`, `tithi_pravesha`, `tithi_pravesha_months`, `pravesha`;
//! core_logic/tajika.py `tajaka_period`, `muntha_position`; core_logic/tithi_pravesha.py, the method of P. V. R.
//! Narasimha Rao, docs/SOURCES.md section 14).

use serde_json::{json, Value};

use super::modes::{at, found_or_overflow, moment_on};
use super::mundane::chart;
use super::{body, ctx, Request};
use crate::coerce;
use crate::dasa::Clock;
use crate::ephemeris::{body_place, day_night_span, planet_positions, Birth, Config};
use crate::error::{Error, Result};
use crate::jchart::JChart;
use crate::py;
use crate::pydt::{self, DateTime};
use crate::search::{self as S, Mode};

/// days: a search from a derived chart starts this many days away from it, so it moves on
const STEP: f64 = 0.0035;
/// chart kinds of dasa_systems.event_year_definition
const TAJAKA: i64 = 1;
const PRAVESHA: i64 = 2;

const TAJAKA_LEVELS: [&str; 6] = ["annual", "monthly", "2.5 day", "5 hr", "25 min", "2 min"];
/// 1, 1/12, 1/144 .. of a year
const TAJAKA_LEVEL_YEARS: [f64; 6] = [1.0, 0.08333333333333333, 0.006944444444444444, 0.0005787037037037037, 4.8225308641975306e-05,
                                      4.018775720164609e-06];

/// tajika.tajaka_period: (level name, start and end in years since birth, counts per level). Each level is 1/12 of the
/// one above; a negative month borrows a year.
fn tajaka_period(years: i64, months: i64, finer: [i64; 4]) -> (&'static str, f64, f64, Vec<i64>) {
    let (mut start, mut counts, mut name) = (years as f64, vec![years], TAJAKA_LEVELS[0]);
    for (lvl, n) in std::iter::once(months).chain(finer).enumerate().map(|(i, n)| (i + 1, n)) {
        if n == 0 {
            break;
        }
        let k = if lvl == 1 { n } else { n - 1 };
        start += k as f64 * TAJAKA_LEVEL_YEARS[lvl];
        counts.push(k);
        name = TAJAKA_LEVELS[lvl];
    }
    if counts.len() > 1 && counts[1] < 0 {
        counts[0] -= 1;
        counts[1] += 12;
    }
    let end = start + TAJAKA_LEVEL_YEARS[counts.len() - 1];
    (name, start, end, counts)
}

/// tajika.muntha_position from the lagna (TN; Settings > Tajaka > Muntha): its longitude and its sign in each varga.
/// Method 2 with more than one count asks the lords' signs, which the Python's mode doesn't give (its TypeError).
fn muntha_position(ref_lon: f64, ref_signs: &[i64], counts: &[i64], method: i64) -> Result<(f64, Vec<i64>)> {
    match method {
        0 => {
            let lon = 0.0 * 30.0 + ref_lon;
            Ok((py::rem(lon, 360.0), vec![((lon * 0.03333333333333333) as i64).rem_euclid(12); ref_signs.len()]))
        }
        1 => {
            let total: i64 = counts.iter().sum();
            Ok((py::rem(total as f64 * 30.0 + ref_lon, 360.0), ref_signs.iter().map(|s| (s + total).rem_euclid(12)).collect()))
        }
        _ => {
            if counts.len() > 1 && !ref_signs.is_empty() {
                return Err(Error::Internal("TypeError: 'NoneType' object is not callable".into()));
            }
            let first = *counts.first().ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?;
            let out: Vec<i64> = ref_signs.iter().map(|s| (s + first).rem_euclid(12)).collect();
            let lon = py::rem((out[0] - ref_signs[0]) as f64 * 30.0 + ref_lon, 360.0);
            Ok((lon, out))
        }
    }
}

/// The sunrise that begins the Vedic day of a moment.
fn sunrise_of(birth: &Birth, t: &DateTime, cfg: &Config) -> Result<DateTime> {
    let b = at(birth, t);
    let hours = day_night_span(&mut swisseph::lock(), &b, cfg, false)?.vedic_sunrise_hours;
    pydt::when(i64::from(b.year), i64::from(b.month), i64::from(b.day), hours)
}

fn sunrise_title(t: &str) -> String {
    match t {
        "Tajaka" => "Taj ann sunrise",
        "Tajaka monthly" => "Taj mon sunrise",
        "Tajaka 2.5 day" => "Taj 2.5d sunrise",
        "Tajaka 5 hr" => "Taj 5hr sunrise",
        "Tajaka 25 min" => "Taj 25min sunrise",
        "Tajaka 2 min" => "Taj 2min sunrise",
        other => other,
    }
    .to_string()
}

fn int_field(b: &Value, key: &str, default: Option<i64>, ok: impl Fn(i64) -> bool) -> Result<i64> {
    match b.get(key) {
        None => default.ok_or_else(|| Error::Invalid(format!("{key}: required"))),
        Some(v) => coerce::int(v).filter(|x| ok(*x)).ok_or_else(|| Error::Invalid(format!("{key}: not a valid value"))),
    }
}

/// POST /api/modes/tajaka (TajakaReq): the Tajaka chart of `year`; `month` (calendar month, 0 = none) and the finer
/// periods (1-12, 0 = none, each needs the one above) narrow it. Also its Muntha. `sunrise`: from the sunrise of that day
/// to the sunrise of the end's day.
pub fn tajaka(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let year = int_field(&b, "year", None, |_| true)?;
    let sunrise = match b.get("sunrise") {
        None => false,
        Some(v) => coerce::boolean(v).ok_or_else(|| Error::Invalid("sunrise: a boolean".into()))?,
    };
    let month = int_field(&b, "month", Some(0), |x| (0..=12).contains(&x))?;
    let mut finer = [0i64; 4];
    for (i, k) in ["d25", "h5", "m25", "m2"].iter().enumerate() {
        finer[i] = int_field(&b, k, Some(0), |x| (0..=12).contains(&x))?;
    }
    let c = ctx::from_body(&b)?;
    let s = &c.s;
    found_or_overflow((|| {
        let birth = &c.birth;
        if !(i64::from(birth.year) <= year && year <= 9000) {
            return Err(Error::Value(format!("year must be {} to 9000", birth.year)));
        }
        let (name, start, end, counts) = tajaka_period(year - i64::from(birth.year), if month != 0 { month - i64::from(birth.month) } else { 0 }, finer);
        // the Tajaka year (Settings > Tajaka): 3 the true sidereal solar year, 6 mean sidereal, 7 true tropical, 0 mean tropical
        let definition = match (s.bool("tajaka_tropical"), s.bool("tajaka_true_year")) {
            (true, true) => 7,
            (true, false) => 0,
            (false, true) => 3,
            (false, false) => 6,
        };
        let clock = Clock::of(birth, &c.cfg, definition, s.float("year_length"))?;
        let natal = JChart::with_options(&c.ch, &c.varga_options())?;
        let ref_signs: Vec<i64> = natal.signs.iter().map(|v| v[0]).collect();
        let (lon, signs) = muntha_position(natal.lons[0], &ref_signs, &counts, s.int("muntha_method"))?;
        let (mut begin, mut finish) = (clock.date(start)?, clock.date(end)?);
        let mut title = if name == "annual" { "Tajaka".to_string() } else { format!("Tajaka {name}") }; // the year chart is just "Tajaka"
        if sunrise {
            begin = sunrise_of(birth, &begin, &c.cfg)?;
            finish = sunrise_of(birth, &finish, &c.cfg)?;
            title = sunrise_title(&title);
        }
        // the birth carries the Muntha, so the chart panels and the points table show it
        let mut bj = crate::birth::to_json(&at(birth, &begin));
        bj.as_object_mut().expect("a birth").insert("adjust".into(), json!({"muntha": lon, "muntha_signs": signs}));
        let span = (finish.minus(&begin) as f64 / 1e6) / 86400.0;
        Ok(json!({"title": title, "birth": bj, "start": begin.isoformat(), "end": finish.isoformat(), "muntha": {"lon": lon, "sign": py::floordiv(lon, 30.0) as i64},
                  "event": {"kind": TAJAKA, "name": title, "span_days": span, "counts": counts}}))
    })())
}

fn sun_moon(jd: f64, cfg: &Config) -> Result<(f64, f64)> {
    let pos = planet_positions(jd, cfg, None, false)?;
    let lon = |n: &str| pos.iter().find(|(m, _)| *m == n).map_or(0.0, |(_, p)| p.lon);
    Ok((lon("Sun"), lon("Moon")))
}

fn sun_sign(jd: f64, cfg: &Config) -> Result<i64> {
    Ok(py::floordiv(body_place(&mut swisseph::lock(), jd, cfg, None, "Sun")?.lon, 30.0) as i64)
}

/// The Moon - Sun angle reaching `target` after `jd`.
fn tithi_event(jd: f64, target: f64, cfg: &Config) -> Result<f64> {
    S::longitude_event(jd, 2, target, Some(1), Mode::Diff, false, cfg, None, None)
}

/// tithi_pravesha.annual_tithi_pravesha: the UT moments of the annual chart `years` after birth and of the next one.
/// From birth + (years + 0.2464) x 365.24219 days search back for Moon - Sun at its natal value, until the Sun is in its
/// natal sign (`solar_month`; else until the lunar month is the natal one); if the other of the two then differs, the
/// previous recurrence when both match there. The lunar month is the Sun's sign at the new moon before.
fn annual_tithi_pravesha(birth: &Birth, years: i64, cfg: &Config, solar_month: bool) -> Result<(f64, f64)> {
    let (sun0, moon0) = sun_moon(birth.jd_ut(), cfg)?;
    let target = py::rem(moon0 - sun0, 360.0);
    let month = |jd: f64| -> Result<i64> { sun_sign(S::longitude_event(jd, 2, 0.0, Some(1), Mode::Diff, true, cfg, None, None)?, cfg) };
    let (sign0, month0) = (sun_sign(birth.jd_ut(), cfg)?, month(birth.jd_ut())?);
    let by_sign = |jd: f64| -> Result<bool> { Ok(sun_sign(jd, cfg)? == sign0) };
    let by_month = |jd: f64| -> Result<bool> { Ok(month(jd)? == month0) };
    let (first, second): (&dyn Fn(f64) -> Result<bool>, &dyn Fn(f64) -> Result<bool>) =
        if solar_month { (&by_sign, &by_month) } else { (&by_month, &by_sign) };
    let find = |y: i64| -> Result<f64> {
        let mut start = birth.jd_ut() + (y as f64 + 0.24641183977130354) * 365.24219;
        let mut jd;
        loop {
            jd = S::longitude_event(start, 2, target, Some(1), Mode::Diff, true, cfg, None, None)?;
            start = jd - 0.0035;
            if first(jd)? {
                break;
            }
        }
        if !second(jd)? {
            let prev = S::longitude_event(start, 2, target, Some(1), Mode::Diff, true, cfg, None, None)?;
            if sun_sign(prev, cfg)? == sign0 && month(prev)? == month0 {
                jd = prev;
            }
        }
        Ok(jd)
    };
    Ok((find(years)?, find(years + 1)?))
}

/// The natal Moon - Sun angle (modes._tithi_return's target).
fn natal_tithi(birth: &Birth, cfg: &Config) -> Result<f64> {
    let (sun, moon) = sun_moon(birth.jd_ut(), cfg)?;
    Ok(py::rem(moon - sun, 360.0))
}

fn year_ok(birth: &Birth, year: i64) -> Result<()> {
    if !(i64::from(birth.year) <= year && year <= 9000) {
        return Err(Error::Value(format!("year must be {} to 9000", birth.year)));
    }
    Ok(())
}

/// POST /api/modes/tithi_pravesha (TithiPraveshaReq): the annual chart of `year`; with `month` (1st .. 13th) the
/// month-th recurrence of the tithi after it; with `day` (1 .. 30) the day-th tithi counted from that.
pub fn tithi_pravesha(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let year = int_field(&b, "year", None, |_| true)?;
    let month = int_field(&b, "month", Some(0), |x| (0..=13).contains(&x))?;
    let day = int_field(&b, "day", Some(0), |x| (0..=30).contains(&x))?;
    let c = ctx::from_body(&b)?;
    found_or_overflow((|| {
        let (birth, cfg) = (&c.birth, &c.cfg);
        year_ok(birth, year)?;
        let (start, end) = annual_tithi_pravesha(birth, year - i64::from(birth.year), cfg, c.s.bool("tp_solar_month"))?;
        if month == 0 {
            return chart(birth, start, end, "Annual TP", PRAVESHA);
        }
        let target = natal_tithi(birth, cfg)?;
        let mut jd = start;
        for _ in 0..month - 1 {
            jd = tithi_event(jd + STEP, target, cfg)?;
        }
        if day == 0 {
            return chart(birth, jd, tithi_event(jd + STEP, target, cfg)?, "Monthly TP", PRAVESHA);
        }
        let a = tithi_event(jd - STEP, py::rem(target + (day - 1) as f64 * 12.0, 360.0), cfg)?;
        chart(birth, a, tithi_event(a + STEP, py::rem(target + day as f64 * 12.0, 360.0), cfg)?, "Daily TP", PRAVESHA)
    })())
}

/// POST /api/modes/tithi_pravesha/months: the Amanta lunar month of each monthly chart of the Tithi Pravesha year: 12, or
/// 13 with an Adhika month.
pub fn tithi_pravesha_months(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let year = int_field(&b, "year", None, |_| true)?;
    int_field(&b, "month", Some(0), |x| (0..=13).contains(&x))?;
    int_field(&b, "day", Some(0), |x| (0..=30).contains(&x))?;
    let c = ctx::from_body(&b)?;
    found_or_overflow((|| {
        let (birth, cfg) = (&c.birth, &c.cfg);
        year_ok(birth, year)?;
        let (start, end) = annual_tithi_pravesha(birth, year - i64::from(birth.year), cfg, c.s.bool("tp_solar_month"))?;
        let target = natal_tithi(birth, cfg)?;
        let mut names: Vec<String> = Vec::new();
        let mut jd = start;
        // end is the next annual chart; a day's slack for the search
        while jd < end - 1.0 && names.len() < 13 {
            // only the name is used, so the tithi and Gregorian date (for the eras) are moot
            let m = super::muhurta::lunar_month(jd, 0, cfg, 2000, 1)?;
            let kshaya = m["kshaya"].as_str().unwrap_or("");
            names.push(format!("{}{}{}", if m["adhika"].as_bool() == Some(true) { "Adhika " } else { "" }, m["amanta"].as_str().unwrap_or(""),
                               if kshaya.is_empty() { String::new() } else { format!(" (Kshaya {kshaya})") }));
            jd = tithi_event(jd + STEP, target, cfg)?;
        }
        Ok(json!(names))
    })())
}

/// tithi_pravesha.next_pravesha: the first chart after `jd_from` of a kind ("tithi": Moon - Sun at its natal value,
/// "nakshatra": the Moon at its natal longitude, "yoga": Moon + Sun at its natal value) and period ("annual": the Sun in
/// its natal sign too, "monthly", "fortnightly": the natal value or 180 degrees from it, "daily": modulo a tithi).
fn next_pravesha(birth: &Birth, jd_from: f64, kind: &str, period: &str, cfg: &Config) -> Result<f64> {
    let (sun, moon) = sun_moon(birth.jd_ut(), cfg)?;
    let sign0 = py::floordiv(sun, 30.0) as i64;
    let (target, event): (f64, Box<dyn Fn(f64, f64) -> Result<f64>>) = match kind {
        "nakshatra" => (moon, Box::new(move |jd, t| S::reaches(jd, 2, t, false, cfg, None))),
        "yoga" => (py::rem(moon + sun, 360.0), Box::new(move |jd, t| S::sum_event(jd, 2, 1, t, false, cfg, None))),
        _ => (py::rem(moon - sun, 360.0), Box::new(move |jd, t| tithi_event(jd, t, cfg))),
    };
    if period == "fortnightly" {
        let (a, b) = (event(jd_from, target)?, event(jd_from, py::rem(target + 180.0, 360.0))?);
        return Ok(if b < a { b } else { a });
    }
    if period == "daily" {
        let (s, m) = sun_moon(jd_from, cfg)?;
        let elong = py::rem(m - s, 360.0);
        let step = py::rem(target, 12.0);
        let k = py::floordiv(elong - step, 12.0) as i64 + 1;
        return event(jd_from, py::rem(step + k as f64 * 12.0, 360.0));
    }
    let mut jd = event(jd_from, target)?;
    while period == "annual" && sun_sign(jd, cfg)? != sign0 {
        jd = event(jd + 0.0035, target)?;
    }
    Ok(jd)
}

/// POST /api/modes/pravesha (PraveshaReq): the first chart of the kind and period after the moment typed into the form
/// (`before`: the last one before it), until the next one.
pub fn pravesha(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let kind = match b.get("kind") {
        None => "tithi",
        Some(v) => v.as_str().filter(|k| ["tithi", "nakshatra", "yoga"].contains(k)).ok_or_else(|| Error::Invalid("kind: tithi, nakshatra or yoga".into()))?,
    };
    let period = match b.get("period") {
        None => "annual",
        Some(v) => v.as_str().filter(|p| ["annual", "monthly", "fortnightly", "daily"].contains(p))
            .ok_or_else(|| Error::Invalid("period: annual, monthly, fortnightly or daily".into()))?,
    };
    let before = match b.get("before") {
        None => false,
        Some(v) => coerce::boolean(v).ok_or_else(|| Error::Invalid("before: a boolean".into()))?,
    };
    if b.get("name").is_some_and(|n| !n.is_string()) {
        return Err(Error::Invalid("name: a string".into()));
    }
    let birth = crate::birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?.birth;
    crate::settings::Settings::from_request(b.get("settings"))?;
    let w = moment_on(&b, &birth)?;
    let c = ctx::from_body(&b)?;
    found_or_overflow((|| {
        let jd_from = w.jd_ut();
        // how far back a chart of each period surely lies (a year, 2 months, 3 weeks, 3 days)
        let back = match period {
            "annual" => 400.0,
            "monthly" => 62.0,
            "fortnightly" => 21.0,
            _ => 3.0,
        };
        let mut start = next_pravesha(&c.birth, if before { jd_from - back } else { jd_from }, kind, period, &c.cfg)?;
        // next_pravesha only searches forward: walk up to the date
        while before {
            let following = next_pravesha(&c.birth, start + STEP, kind, period, &c.cfg)?;
            if following >= jd_from {
                break;
            }
            start = following;
        }
        let end = next_pravesha(&c.birth, start + STEP, kind, period, &c.cfg)?;
        let p = match kind {
            "tithi" => "TP",
            "nakshatra" => "NP",
            _ => "YP",
        };
        let title = match period {
            "annual" => format!("Annual {p}"),
            "monthly" => format!("Monthly {p}"),
            "fortnightly" => format!("Fortntly{p}"),
            _ => format!("Daily {p}"),
        };
        chart(&c.birth, start, end, &title, PRAVESHA)
    })())
}
