//! Houses, the lagna, sunrise and sunset, and the day or night a moment falls in. A port of core_logic/ephemeris/houses.py
//! and sunrise.py (docs/SOURCES.md sections 1.3 and 1.4); in the Surya Siddhanta model, its own lagna, meridian and
//! sunrise.

use swisseph::{self as swe, Swe};

use super::{ayanamsa_value, calc, calc_flags, julian_day_ut, jd_to_calendar, with_delta_t, Birth, Config};
use crate::error::{Error, Result};
use crate::py;

/// Settings > Bhavas' systems and their Swiss Ephemeris letters (None: worked out here, from the equal houses).
pub const HOUSE_SYSTEMS: [(&str, Option<u8>); 11] = [
    ("RASI", Some(b'W')), ("EQUAL", Some(b'E')), ("EQUAL_PADA", None), ("PORPHYRY", Some(b'O')), ("PLACIDUS", Some(b'P')),
    ("KOCH", Some(b'K')), ("REGIOMONTANUS", Some(b'R')), ("CAMPANUS", Some(b'C')), ("AXIAL_ROTATION", Some(b'X')),
    ("POLICH_PAGE", Some(b'T')), ("ALCABITUS", Some(b'B')),
];

/// Twelve sidereal cusps, the lagna and the MC (houses.py `house_cusps`).
#[derive(Debug, Clone, PartialEq)]
pub struct Houses {
    pub system: String,
    pub cusps: [f64; 12],
    pub ascendant: f64,
    pub mc: f64,
    pub armc: f64,
    pub vertex: f64,
}

/// The cusps of `system` (a key of [`HOUSE_SYSTEMS`]) through swe_houses; equal-by-pada starts the first house at the start
/// of the ascendant's nakshatra pada (docs/SOURCES.md section 1.4).
pub fn house_cusps(s: &mut Swe, jd_ut: f64, latitude: f64, longitude_east: f64, system: &str, cfg: &Config) -> Result<Houses> {
    let key = system.to_uppercase();
    let letter = HOUSE_SYSTEMS.iter().find(|(k, _)| *k == key).map(|(_, l)| l.unwrap_or(b'E')).ok_or_else(|| {
        Error::Value(format!("unknown bhava system {system:?}; choose from {:?}", HOUSE_SYSTEMS.iter().map(|h| h.0).collect::<Vec<_>>()))
    })?;
    let (asc, mc, mut cusps, armc, vertex, ay);
    if cfg.siddhanta == 1 {
        // SSS mode: the SSS lagna and meridian, Porphyry split, whatever the system
        let c = super::sss_chart(s, jd_ut, cfg, Some(longitude_east), Some(latitude))?;
        (asc, mc, cusps, armc, vertex, ay) = (c.lagna, c.mc, c.cusps, c.sidereal_time * 15.0, 0.0, 0.0);
    } else {
        ay = ayanamsa_value(s, jd_ut, cfg, Some(longitude_east))?;
        let (cusps_t, ascmc) = with_delta_t(s, jd_ut, cfg, |s| Ok(s.houses(jd_ut, latitude, longitude_east, letter)?))?;
        asc = py::norm360(ascmc[0] - ay);
        mc = py::norm360(ascmc[1] - ay);
        cusps = cusps_t.map(|c| py::norm360(c - ay));
        (armc, vertex) = (ascmc[2], ascmc[3]);
    }
    if key == "RASI" {
        let first = py::index(asc, 30.0);
        cusps = std::array::from_fn(|i| ((first + i as i64).rem_euclid(12)) as f64 * 30.0);
    } else if key == "EQUAL_PADA" {
        let pada = 360.0 / 108.0;
        let start = (asc / pada).floor() * pada;
        cusps = std::array::from_fn(|i| py::norm360(start + 30.0 * i as f64));
    }
    Ok(Houses { system: key, cusps, ascendant: asc, mc, armc, vertex: py::norm360(vertex - ay) })
}

/// The sidereal ascendant at `jd_ut` for the birth's place.
pub fn lagna_at(s: &mut Swe, jd_ut: f64, birth: &Birth, cfg: &Config) -> Result<f64> {
    Ok(house_cusps(s, jd_ut, birth.latitude, birth.longitude_east, "RASI", cfg)?.ascendant)
}

/// The Sun's rise, set and transits of the local civil day: decimal local hours (from local midnight) and Julian days.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunTimes {
    pub sunrise_hours: f64,
    pub sunset_hours: f64,
    pub sunrise_jd: f64,
    pub sunset_jd: f64,
    pub upper_transit_hours: f64,
    pub lower_transit_hours: f64,
    pub upper_transit_jd: f64,
    pub lower_transit_jd: f64,
}

/// SSS mode (sunrise.py `_sss_sunrise_sunset`): the moment the SSS lagna reaches the Sun's longitude less the depression
/// (the Sun on the horizon, SS 3.46-49), searched back from the end of the civil day, then forward to the lagna at Sun +
/// 180 + depression (sunset); time_search.longitude_event's search, on the model's lagna and Sun of one chart a moment.
/// No transits: the model computes sunrise and sunset only.
/// The SSS lagna's passage of the Sun + `target` that the search `found` should be: an hourly scan from `from`, back
/// (`direction` -1) or on (1), to the first hour the lagna passes it. Lagna less Sun runs once round in a day, so its
/// folded difference falls only there; `found` when it lies in that hour, else bisection of the hour. Near the polar circle
/// a sign rises in seconds and the search's two-hour steps miss the turn: sunrises a day or a month away (from about 62
/// deg; an engine change after the port).
fn sss_crossing(f: &mut dyn FnMut(f64, f64) -> Result<f64>, target: f64, found: Option<f64>, from: f64, direction: f64) -> Result<f64> {
    let (mut prev_t, mut prev_f) = (from, f(from, target)?);
    for k in 1..=48 {
        let t = from + direction * k as f64 / 24.0;
        let ft = f(t, target)?;
        let (a, b, fa, fb) = if direction > 0.0 { (prev_t, t, prev_f, ft) } else { (t, prev_t, ft, prev_f) };
        if fb < fa {
            if let Some(x) = found {
                if a - 1.0 / 1440.0 <= x && x <= b + 1.0 / 1440.0 {
                    return Ok(x);
                }
            }
            let (mut a, mut b) = (a, b);
            for _ in 0..64 {
                let mid = (a + b) * 0.5;
                if mid <= a || mid >= b {
                    break;
                }
                if f(mid, target)? >= fa {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            return Ok((a + b) * 0.5);
        }
        (prev_t, prev_f) = (t, ft);
    }
    found.ok_or_else(|| Error::Value("no crossing found".into()))
}

fn sss_sunrise_sunset(s: &mut Swe, birth: &Birth, cfg: &Config) -> Result<SunTimes> {
    let dep = match cfg.sunrise_definition {
        0 | 3 => 0.0,
        1 => 0.2680986783777464,
        _ => 0.834765345044413,
    };
    let midnight = julian_day_ut(birth.year, birth.month, birth.day, 0.0 - birth.tz_east_hours, birth.gregorian);
    let mut lagna_less_sun = |t: f64, target: f64| -> Result<f64> {
        let c = super::sss_chart(s, t, cfg, Some(birth.longitude_east), Some(birth.latitude))?;
        Ok(py::rem(c.lagna - c.positions[0].1 - target, 360.0))
    };
    let step = 1.0 / 12.0;
    let found = |r: Result<f64>| match r {
        Ok(t) => Ok(Some(t)),
        Err(Error::Value(_)) => Ok(None),
        Err(e) => Err(e),
    };
    let rise0 = found(crate::search::crossing(&mut |t| lagna_less_sun(t, -dep), midnight + 1.0, -step, crate::search::LAGNA_TOL, None, None))?;
    let rise = sss_crossing(&mut lagna_less_sun, -dep, rise0, midnight + 1.0, -1.0)?;
    let set0 = found(crate::search::crossing(&mut |t| lagna_less_sun(t, 180.0 + dep), rise, step, crate::search::LAGNA_TOL, None, None))?;
    let set = sss_crossing(&mut lagna_less_sun, 180.0 + dep, set0, rise, 1.0)?;
    Ok(SunTimes { sunrise_hours: (rise - midnight) * 24.0, sunset_hours: (set - midnight) * 24.0, sunrise_jd: rise, sunset_jd: set,
                  upper_transit_hours: f64::NAN, lower_transit_hours: f64::NAN, upper_transit_jd: f64::NAN, lower_transit_jd: f64::NAN })
}

/// Sunrise and sunset of the local civil day (sunrise.py `sunrise_sunset`). `cfg.sunrise_definition` (Settings > Sunrise
/// is when): 0 centre of the disc on the true horizon (the Surya Siddhanta's, 2.60-63), 1 its tip, 2 the tip on the
/// apparent horizon, 3 the centre on the apparent horizon. The transits too: local noon and midnight after local midnight.
pub fn sunrise_sunset(s: &mut Swe, birth: &Birth, cfg: &Config) -> Result<SunTimes> {
    // kept: a request asks for one day's sunrise many times (the day's lords and span, the strengths, the dasas' chart,
    // the insights), and the chart's next request again. It reads the date, the place and its air, and the settings
    // (Delta-T included: with_delta_t sets it from them and puts it back), never the clock time or the place's name.
    type Kept = (std::collections::HashMap<String, SunTimes>, std::collections::HashMap<String, SunTimes>);
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Kept>> = std::sync::OnceLock::new();
    let id = format!("{:?}", (Birth { hour_local: 0.0, place: String::new(), ..birth.clone() }, cfg));
    let kept = KEPT.get_or_init(Default::default);
    {
        let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = k.0.get(&id).copied() {
            return Ok(t);
        }
        if let Some(t) = k.1.remove(&id) {
            k.0.insert(id, t); // asked again: into the newer half
            return Ok(t);
        }
    }
    let t = sunrise_sunset_of(s, birth, cfg)?;
    let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
    if k.0.len() >= 4096 {
        // the older half goes; the newer becomes the older
        k.1 = std::mem::take(&mut k.0);
    }
    k.0.insert(id, t);
    Ok(t)
}

fn sunrise_sunset_of(s: &mut Swe, birth: &Birth, cfg: &Config) -> Result<SunTimes> {
    if cfg.siddhanta == 1 {
        return sss_sunrise_sunset(s, birth, cfg);
    }
    let d = cfg.sunrise_definition;
    let mut bits = 0;
    if d == 0 || d == 3 {
        bits |= swe::BIT_DISC_CENTER;
    }
    if d == 0 || d == 1 {
        bits |= swe::BIT_NO_REFRACTION;
    }
    let midnight = julian_day_ut(birth.year, birth.month, birth.day, 0.0 - birth.tz_east_hours, birth.gregorian);
    let geo = [birth.longitude_east, birth.latitude, birth.altitude_m];
    let mut jds = [0.0; 4];
    for (i, (label, rs)) in [("sunrise", swe::CALC_RISE), ("sunset", swe::CALC_SET), ("upper_transit", swe::CALC_MTRANSIT),
                             ("lower_transit", swe::CALC_ITRANSIT)].into_iter().enumerate() {
        let start = if i == 0 { midnight } else { jds[0] }; // set and transits are searched from the sunrise
        jds[i] = with_delta_t(s, start, cfg, |s| {
            let (ret, tret) = s.rise_trans(start, swe::SUN, None, rs | bits, geo, birth.pressure_hpa, birth.temperature_c,
                                           swe::ephe_flag(start))?;
            if ret != 0 {
                // the texts assume the Sun rises and sets, so this is the app's own rule (docs/SOURCES.md section 1.3):
                // under the midnight Sun the day runs from lower transit to lower transit; in the polar night it has no
                // length, at the upper transit
                return polar_day_edge(s, start, geo, label, cfg);
            }
            sun_altitude_flags_step(s, tret[0], geo, cfg)
        })?;
    }
    let h = |jd: f64| (jd - midnight) * 24.0;
    Ok(SunTimes { sunrise_hours: h(jds[0]), sunset_hours: h(jds[1]), sunrise_jd: jds[0], sunset_jd: jds[1],
                  upper_transit_hours: h(jds[2]), lower_transit_hours: h(jds[3]), upper_transit_jd: jds[2], lower_transit_jd: jds[3] })
}

/// Sunrise or sunset where the Sun does not cross the horizon (see [`sunrise_sunset`]).
fn polar_day_edge(s: &mut Swe, start: f64, geo: [f64; 3], label: &str, cfg: &Config) -> Result<f64> {
    let noon = s.rise_trans(start, swe::SUN, None, swe::CALC_MTRANSIT, geo, 0.0, 0.0, swe::ephe_flag(start))?.1[0];
    let x = calc(s, cfg, noon, swe::SUN, swe::ephe_flag(noon), None)?;
    let midnight_sun = s.azalt(noon, swe::ECL2HOR, geo, 0.0, 0.0, [x[0], x[1], x[2]])[1] > 0.0;
    if !midnight_sun {
        return Ok(if label == "sunset" { start } else { noon }); // the sunset search starts from the sunrise found
    }
    let low = s.rise_trans(start - 1.0, swe::SUN, None, swe::CALC_ITRANSIT, geo, 0.0, 0.0, swe::ephe_flag(start))?.1[0];
    Ok(if label == "sunrise" { low } else { low + 1.0 })
}

/// With swisseph_202: the position flags (TRUEPOS ...) reach swe_rise_trans, which Swiss Ephemeris 2.02 honours and 2.10
/// ignores (an apparent Sun, ~1.5 s earlier at sunrise). Moves the event to where the Sun computed with the configured
/// flags has the altitude the apparent Sun had.
fn sun_altitude_flags_step(s: &mut Swe, jd: f64, geo: [f64; 3], cfg: &Config) -> Result<f64> {
    let eph = swe::ephe_flag(jd);
    let flags = (calc_flags(cfg, jd) & !swe::FLG_SPEED) | swe::FLG_EQUATORIAL | swe::FLG_TOPOCTR;
    if !cfg.swisseph_202 || flags == eph | swe::FLG_EQUATORIAL | swe::FLG_TOPOCTR {
        return Ok(jd); // apparent positions: rise_trans already used them
    }
    s.set_topo(geo[0], geo[1], geo[2]);
    let topo = Some((geo[0], geo[1], geo[2]));
    let alt = |s: &mut Swe, t: f64, f: i32| -> Result<f64> {
        let x = calc(s, cfg, t, swe::SUN, f, topo)?;
        Ok(s.azalt(t, swe::EQU2HOR, geo, 0.0, 0.0, [x[0], x[1], x[2]])[1])
    };
    let target = alt(s, jd, eph | swe::FLG_EQUATORIAL | swe::FLG_TOPOCTR)?;
    let dt = 1.0 / 86400.0;
    let mut jd = jd;
    for _ in 0..2 {
        let a = alt(s, jd, flags)?;
        let rate = (alt(s, jd + dt, flags)? - a) / dt;
        jd -= (a - target) / rate;
    }
    Ok(jd)
}

fn local_jd(birth: &Birth, hour_local: f64) -> f64 {
    julian_day_ut(birth.year, birth.month, birth.day, hour_local - birth.tz_east_hours, birth.gregorian)
}

/// The birth `days` civil days later (sunrise.py `_shifted_day`).
pub fn shifted_day(birth: &Birth, days: i64) -> Birth {
    let (y, m, d, _) = jd_to_calendar(local_jd(birth, 12.0) + days as f64, birth.gregorian);
    Birth { year: y, month: m, day: d, ..birth.clone() }
}

/// The day (sunrise .. sunset) or night (sunset .. next sunrise) of the birth moment, in local hours of the birth date (a
/// night that began the evening before starts below 0), and the Vedic weekday (it turns at sunrise; 0 = Sunday).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DaySpan {
    pub start_hours: f64,
    pub end_hours: f64,
    pub is_night: bool,
    pub weekday: i64,
    pub vedic_sunrise_hours: f64,
}

/// sunrise.py `day_night_span`; `lmt_6am`: 6 am and 6 pm local mean time instead of sunrise and sunset
/// (UpagrahaDayDefinition).
pub fn day_night_span(s: &mut Swe, birth: &Birth, cfg: &Config, lmt_6am: bool) -> Result<DaySpan> {
    let lmt_minus_zone = birth.longitude_east / 15.0 - birth.tz_east_hours;
    let rise_set = |s: &mut Swe, k: i64| -> Result<(f64, f64)> {
        if lmt_6am {
            return Ok((6.0 - lmt_minus_zone + 24.0 * k as f64, 18.0 - lmt_minus_zone + 24.0 * k as f64));
        }
        let sun = sunrise_sunset(s, &shifted_day(birth, k), cfg)?;
        Ok((sun.sunrise_hours + 24.0 * k as f64, sun.sunset_hours + 24.0 * k as f64))
    };
    let civil_weekday = (swe::day_of_week(local_jd(birth, 12.0)) as i64 + 1).rem_euclid(7); // swe: Monday = 0
    let t = birth.hour_local;
    let (rise0, set0) = rise_set(s, 0)?;
    Ok(if t < rise0 {
        let before = rise_set(s, -1)?;
        DaySpan { start_hours: before.1, end_hours: rise0, is_night: true, weekday: (civil_weekday - 1).rem_euclid(7),
                  vedic_sunrise_hours: before.0 }
    } else if t < set0 {
        DaySpan { start_hours: rise0, end_hours: set0, is_night: false, weekday: civil_weekday, vedic_sunrise_hours: rise0 }
    } else {
        DaySpan { start_hours: set0, end_hours: rise_set(s, 1)?.0, is_night: true, weekday: civil_weekday, vedic_sunrise_hours: rise0 }
    })
}
