//! The Progressions form's arcs (core_logic/miscellany.py; docs/SOURCES.md section 9): the Sun's arc of life and what
//! each progression makes of it.

use crate::error::{Error, Result};
use crate::py;

/// Sun .. Saturn's divisors of the Bhrigu progression (a convention; no text found)
pub const BHRIGU_DIVISORS: [f64; 7] = [19.0, 45.0, 14.0, 46.0, 83.0, 27.0, 30.0];

/// The Sun's arc since birth of the progressions (miscellany.progression_sun_arc): (Sun now - natal Sun) + (years - 4)
/// x 360, raised by 360 until within 30 deg of the mean motion `days` x 0.98564736 (`years` = progressed year - birth
/// year, `days` since birth). A Sun already moved off its course (a mode's moved chart, whose Sun is not where the Sun
/// was) never meets that window, and the Python raised it for ever: past the window, the turn nearest the mean motion.
pub fn sun_arc(natal_sun: f64, sun_now: f64, years: i64, days: f64) -> Result<f64> {
    let mean = days * 0.9856473590852141;
    let mut arc = (sun_now - natal_sun) + (years - 4) as f64 * 360.0;
    while arc - mean < -30.0 {
        arc += 360.0;
    }
    while arc - mean > 180.0 {
        arc -= 360.0;
    }
    if !arc.is_finite() {
        return Err(Error::Value("the Sun's arc is not a number".into()));
    }
    Ok(arc)
}

/// "Progressed (30 deg)": the true solar years (definition 3) the birth chart is advanced, the Sun's arc / 360 years of
/// life at 30 / `division` degrees a year.
pub fn solar_progression_years(natal_sun: f64, sun_now: f64, years: i64, days: f64, division: i64) -> Result<f64> {
    Ok(sun_arc(natal_sun, sun_now, years, days)? * (30.0 / division as f64) / 129600.0)
}

/// "Progressed (Bhrigu)": Sun .. Saturn moved on from their natal (chosen varga) longitudes by the Sun's arc over their
/// divisors.
pub fn bhrigu(natal: &[f64; 7], natal_sun: f64, sun_now: f64, years: i64, days: f64) -> Result<[f64; 7]> {
    let arc = sun_arc(natal_sun, sun_now, years, days)?;
    Ok(std::array::from_fn(|i| py::norm360(natal[i] + arc / BHRIGU_DIVISORS[i])))
}

/// "Sudarsana Chakra Dasa Progression" (BPHS 74; PVR ch. 31): the Sun's arc of life, a sign a year (1/12 of it, the
/// cycle of 4320 degrees).
pub fn sudarsana_arc(natal_sun: f64, sun_now: f64, years: i64, days: f64) -> Result<f64> {
    Ok(py::rem(sun_arc(natal_sun, sun_now, years, days)?, 4320.0) / 12.0)
}
