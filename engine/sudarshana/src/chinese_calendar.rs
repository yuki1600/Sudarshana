//! The Chinese lunisolar date of a civil day, for Zi Wei Dou Shu (core_logic/chinese_calendar.py; the Traditions tab).
//!
//! Months run from new moon to new moon; the eleventh holds the winter solstice; a year of thirteen months (eleventh to
//! eleventh) repeats, as a leap month, its first month that holds no principal term (zhongqi, the Sun at a multiple of
//! 30 degrees); every boundary is reckoned on the date in China (UTC+8). The Sun and the Moon are the app's own, under
//! the chosen ephemeris. Source: H. Aslaksen, "The Mathematics of the Chinese Calendar" (2010), sections 3-4;
//! docs/SOURCES.md section 19.

use crate::ephemeris::{jd_to_calendar, Config};
use crate::error::{Error, Result};
use crate::search::{self as S, Mode};

/// China Standard Time, UTC+8
const CHINA: f64 = 8.0 / 24.0;

/// The date in China of a moment, as a Julian day number.
fn day(jd_ut: f64) -> i64 {
    (jd_ut + CHINA + 0.5).floor() as i64
}

/// The last moment (UT) of a China date.
fn end(day: i64) -> f64 {
    day as f64 + 0.5 - CHINA
}

/// A Chinese lunar date: `year` is the Gregorian year its new year fell in (its stem and branch give the lunar year's).
pub struct LunarDate {
    pub year: i64,
    pub month: i64,
    pub leap: i64,
    pub day: i64,
}

/// The Chinese lunar date of the civil date `local_day` (a Julian day number).
pub fn lunar_date(local_day: i64, cfg: &Config) -> Result<LunarDate> {
    let trop = Config { ayanamsa: "TROPICAL".into(), siddhanta: 0, ..cfg.clone() };
    let sun = S::longitude_func("Sun", &trop, None)?;
    let event = |jd: f64, a: usize, target: f64, b: Option<usize>, backward: bool| {
        S::longitude_event(jd, a, target, b, Mode::Diff, backward, &trop, None, None)
    };
    // the China date of the last new moon on or before `d`, and of the first after it
    let new_moon_by = |d: i64| event(end(d), 2, 0.0, Some(1), true).map(day);
    let next_new_moon = |d: i64| event(end(d), 2, 0.0, Some(1), false).map(day);
    let solstice = day(event(end(local_day), 1, 270.0, None, true)?);
    let following = day(event(end(solstice) + 1.0, 1, 270.0, None, false)?);
    let (first, last) = (new_moon_by(solstice)?, new_moon_by(following)?);
    let mut starts = vec![first];
    while starts[starts.len() - 1] < last {
        if starts.len() > 20 {
            return Err(Error::Internal("a lunar year of more than twenty months".into()));
        }
        starts.push(next_new_moon(starts[starts.len() - 1])?);
    }
    let n_starts = starts.len() as i64;
    let mut leap_at: i64 = -1;
    if n_starts - 1 == 13 {
        // thirteen months: the first without a principal term is the leap one (the Sun's 30-degree part at the date's start)
        let term = |d: i64| -> Result<i64> { Ok((sun.at(d as f64 - 0.5 - CHINA)? / 30.0).floor() as i64) };
        for i in 1..13usize {
            if term(starts[i + 1])? == term(starts[i])? {
                leap_at = i as i64;
                break;
            }
        }
    }
    let k = new_moon_by(local_day)?;
    let mut index = (0..n_starts).min_by_key(|&i| (starts[i as usize] - k).abs()).unwrap_or(0);
    if index == n_starts - 1 {
        // the next eleventh month already begun
        index = 0;
        leap_at = -1;
    }
    let before_leap = |i: i64| i64::from(0 < leap_at && leap_at <= i);
    let month = (10 + index - before_leap(index)).rem_euclid(12) + 1; // 0 is the eleventh month
    let year_start = (0..n_starts)
        .find(|&i| (10 + i - before_leap(i)).rem_euclid(12) + 1 == 1 && i != leap_at)
        .ok_or_else(|| Error::Internal("StopIteration".into()))?;
    let year = i64::from(jd_to_calendar(starts[year_start as usize] as f64, true).0) - i64::from(index < year_start);
    Ok(LunarDate { year, month, leap: i64::from(index == leap_at), day: local_day - k + 1 })
}
