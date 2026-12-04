//! The Sri Surya Siddhanta planetary model (Settings > Graha model, Siddhanta = 1) and its ayanamsa, in the
//! "generalized Makaranda" form: the Surya Siddhanta's mean motions with the bija corrections of the Makaranda tables.
//! A port of core_logic/surya_siddhanta.py, statement by statement; verses from Burgess's translation (docs/SOURCES.md
//! section 1.2):
//!
//! * [`precession`]: libration of the equinoxes, 27 deg amplitude, 600 librations a yuga = 7200 years (SS 3.9-10)
//! * [`mean_and_true`]: mean planet from the ahargana (days since the Kali epoch, local mean time; SS 1.45-53), its apsis
//!   (SS 1.41-44) and anomaly, then the true planet by the manda and sighra corrections (SS 2.39-45)
//! * `true_days`: local mean -> true solar time; [`sunrise_hours`]: sunrise in local true hours (SS 2.60-63)
//! * `ascension` / `rising_minutes`: right and oblique ascension (SS 3.42-45), `horizon_point` (the lagna, SS
//!   3.46-49; the meridian), `day_arc` (the day's length)
//! * [`chart`], [`ayanamsa`]: the planets, lagna, house cusps and the SSS ayanamsa in this model
//!
//! Days count from the Kali epoch (JD 588465.5, midnight at Ujjain; Burgess's note to SS 1.34) in local time;
//! `desantara` is the longitude east of Ujjain (75.7684565 deg, SS 1.62) in degrees. Where the Python raises (the square
//! root of a negative number past the polar circles, a division by zero), this answers the same error; where it would
//! iterate for ever, an error after many steps.

use crate::error::{Error, Result};
use crate::py::{self, norm360};

/// JD - days since the Kali epoch (JD 588465.5)
pub const KALI_OFFSET: f64 = 2415022.0 - 1826556.5;
/// the prime meridian of SS 1.62, degrees east
pub const UJJAIN: f64 = 75.7684565;
const D2R: f64 = 0.017453292519943295;
const R2D: f64 = 57.29577951308232;
/// radius in arc minutes (SS 2.15-22: 3438')
const RADIUS: f64 = 3437.746770784939;
/// replaces an anomaly of exactly 0
const EPS: f64 = 1e-11;
/// revolutions in a mahayuga, Sun .. Saturn, Moon's node (SS 1.29-34; index = body 1..8)
const REVOLUTIONS: [f64; 9] = [0.0, 4320000.0, 57753336.0, 2296832.0, 17937060.0, 364220.0, 7022376.0, 146568.0, -232238.0];
/// bija corrections (x 1e-10 deg per year since creation), same index
const BIJA: [f64; 9] = [0.0, 0.0, 0.0, 7.1151017357437, 31.215202568113, -15.6076012840565, -23.4114019260847, 23.4114019260847,
                        -7.80380064202824];
/// apsides' revolutions in a kalpa (SS 1.41-44)
const APOGEE_REVOLUTIONS: [u64; 9] = [0, 387, 488203000, 204, 368, 900, 535, 39, 0];
/// Mars, Mercury, Jupiter, Venus, Saturn (body 3..7): sighra / manda epicycles at the end of the even and odd quadrants
/// (degrees), the manda "sin" factor and the sighra anomaly range in which the planet is retrograde
const EPI_EVEN: [[f64; 4]; 5] = [[235.0, 75.0, 75.0, 235.0], [133.0, 30.0, 30.0, 133.0], [70.0, 33.0, 33.0, 70.0], [262.0, 12.0, 12.0, 262.0],
                                 [39.0, 49.0, 49.0, 39.0]];
const EPI_ODD: [[f64; 4]; 5] = [[232.0, 72.0, 72.0, 232.0], [132.0, 28.0, 28.0, 132.0], [72.0, 32.0, 32.0, 72.0], [260.0, 11.0, 11.0, 260.0],
                                [40.0, 48.0, 48.0, 40.0]];
const SIN_FACTOR: [f64; 5] = [5.769713121, 2.229731213, 2.547318183, 0.8753862433, 3.822553729];
const RETRO: [(f64, f64); 5] = [(169.392457108346, 190.607542891654), (145.003089170517, 214.996910829483),
                                (123.999650368356, 236.000349631644), (167.0, 193.0), (114.8, 245.2)];
/// steps after which a convergence the Python would wait on for ever is an error
const MAX_STEPS: usize = 100_000;

/// `math.sqrt`: a ValueError for a negative number
fn sqrt(x: f64) -> Result<f64> {
    if x < 0.0 {
        return Err(Error::Value("math domain error".into()));
    }
    Ok(x.sqrt())
}

/// `a / b` of floats: a ZeroDivisionError for b == 0
fn div(a: f64, b: f64) -> Result<f64> {
    if b == 0.0 {
        return Err(Error::Internal("ZeroDivisionError: float division by zero".into()));
    }
    Ok(a / b)
}

/// `math.trunc` of a float, as a float: a ValueError for nan, an OverflowError for infinity
fn trunc(x: f64) -> Result<f64> {
    if x.is_nan() {
        return Err(Error::Value("cannot convert float NaN to integer".into()));
    }
    if x.is_infinite() {
        return Err(Error::Value("cannot convert float infinity to integer".into()));
    }
    Ok(x.trunc())
}

/// The SSS ayanamsa (SS 3.9-10; with the sign the model uses) at `days` since the Kali epoch.
pub fn precession(days: f64) -> Result<f64> {
    let x = days * 0.002737785151635915 * (1.0 / 7200.0);
    let v = (x - trunc(x)?) * 108.0;
    Ok(if v > 0.0 {
        if v <= 27.0 {
            -v
        } else if v <= 81.0 {
            v - 54.0
        } else if v <= 108.0 {
            108.0 - v
        } else {
            v
        }
    } else if v < 0.0 {
        if v >= -27.0 {
            -v
        } else if v >= -81.0 {
            v + 54.0
        } else if v >= -108.0 {
            -(v + 108.0)
        } else {
            v
        }
    } else {
        v
    })
}

/// Equation of time in days of the tropical mean Sun: Smart's series (Meeus, Astronomical Algorithms eq. 28.3) with
/// y = tan^2 12 deg (the SS obliquity of 24 deg, SS 2.28) and e = 0.018984.
fn equation_of_time(mean_sun: f64, anomaly: f64, ayanamsa: f64) -> f64 {
    let s = norm360(mean_sun + ayanamsa) * D2R;
    let m = norm360(anomaly) * D2R;
    let y = 0.20943951023931953f64.tan().powf(2.0);
    let e = y * py::sin(2.0 * s) - 0.5 * y * y * py::sin(4.0 * s) - 0.037968001610174 * py::sin(m) - 4.504903582094299e-4 * py::sin(2.0 * m)
        + 0.075936003220348 * py::sin(m) * y * py::cos(2.0 * s);
    e * R2D * (1.0 / 360.0)
}

/// atan(r sin u / (R + r cos u)) in degrees, u = x + factor * sin x, r = (even - (even - odd) sin x) / 360 R.
fn sighra_like(x_deg: f64, factor: f64, even: f64, odd: f64, s: f64) -> Result<f64> {
    let u = (s * factor + x_deg) * D2R;
    let r = (even - (even - odd) * s) * (1.0 / 360.0) * RADIUS;
    Ok(div(py::sin(u) * r, py::cos(u) * r + RADIUS)?.atan2(1.0) * R2D)
}

/// The Sun's equation of centre (manda correction, SS 2.39; epicycle 14 deg .. 13 deg 40', SS 2.34).
fn sun_manda(mean: f64, anomaly: f64, sign: i64) -> Result<f64> {
    let a = anomaly * D2R;
    let k = div(6383.39600310841, 1.0 - py::cos(a) * 0.8860136684023698)? * 1.5665642543765852e-4;
    let c = k * (13.962634015954622 - anomaly * 0.003325821600036921) + (anomaly * 0.02276247586910956 + 4904.05431317952);
    let r = c * py::sin(a) * 7.71604938271605e-6;
    Ok(norm360(div(r, sqrt(1.0 - r * r)?)?.atan2(1.0) * R2D * sign as f64 + mean))
}

/// The Moon's equation of centre (epicycle 32 deg .. 31 deg 40', SS 2.34).
fn moon_manda(mean: f64, anomaly: f64, sign: i64) -> Result<f64> {
    let x = if anomaly != 0.0 { anomaly } else { EPS };
    let s = py::sin(x * D2R);
    let u = (x + s * 5.046428631) * D2R;
    let r = (32.0 - s * 0.33333333333333215) * (1.0 / 360.0) * RADIUS;
    Ok(norm360(div(py::sin(u) * r, py::cos(u) * r + RADIUS)?.atan2(1.0) * R2D * sign as f64 + mean))
}

/// The anomaly folded after a correction: (folded anomaly, sign).
fn fold(d: f64, sign: i64) -> (f64, i64) {
    if d <= 180.0 {
        return (d, 1);
    }
    (360.0 - d, if d < 360.0 { -1 } else { sign })
}

/// Half sighra, half manda, full manda, full sighra (SS 2.43-45): (true longitude, retrograde).
fn star_planet(body: usize, base: f64, sighrocca: f64, mandocca: f64, anomaly: f64, sign: i64) -> Result<(f64, bool)> {
    let (even, odd, f) = (EPI_EVEN[body - 3], EPI_ODD[body - 3], SIN_FACTOR[body - 3]);
    let x = if anomaly != 0.0 { anomaly } else { EPS };
    let s = py::sin(x * D2R);
    let v1 = norm360(sighra_like(x, 0.0, even[0], odd[0], s)? * 0.5 * sign as f64 + base);
    let mut d = mandocca - v1;
    if d < 0.0 {
        d += 360.0;
    }
    let (d, sign) = fold(d, sign);
    let x = if d != 0.0 { d } else { EPS };
    let s = py::sin(x * D2R);
    let mut d = mandocca - (sighra_like(x, f, even[1], odd[1], s)? * sign as f64 * 0.5 + v1);
    if d >= 360.0 {
        d -= 360.0;
    }
    if d < 0.0 {
        d += 360.0;
    }
    let (d, sign) = fold(d, sign);
    let x = if d != 0.0 { d } else { EPS };
    let s = py::sin(x * D2R);
    let mut v3 = sighra_like(x, f, even[2], odd[2], s)? * sign as f64 + base;
    if v3 >= 360.0 {
        v3 -= 360.0;
    }
    if v3 < 0.0 {
        v3 += 360.0;
    }
    let mut d = sighrocca - v3;
    if d < 0.0 {
        d += 360.0;
    }
    let (d, sign) = fold(d, sign);
    let (lo, hi) = RETRO[body - 3];
    let retro = lo <= d && d < hi;
    let x = if d != 0.0 { d } else { EPS };
    let s = py::sin(x * D2R);
    Ok((norm360(sighra_like(x, 0.0, even[3], odd[3], s)? * sign as f64 + v3), retro))
}

/// (mean longitude, years since the Kali epoch, years since creation, desantara / 360): the mean planet with its bija and
/// the correction for longitude (SS 1.53, 1.60-61).
fn mean(days: f64, desantara: f64, body: usize) -> Result<(f64, f64, f64, f64)> {
    let y = days * 0.002737785151635919;
    let n = trunc(y - 3179.0)?;
    let rev = REVOLUTIONS[body];
    let revs = if rev != 0.0 { days / (1577917828.0 / rev) } else { 0.0 };
    let years = (y - (n + 3179.0)) + n + 1955883179.0;
    let dd = desantara * (1.0 / 360.0);
    let m = norm360((revs - trunc(revs)?) * 360.0 + BIJA[body] * years * 1e-10) - rev * 2.3148148148148148e-7 * dd;
    Ok((m, y, years, dd))
}

/// A planet in this model: its true and mean longitudes, retrogression (the sighra anomaly's range, SS 2.51-55), apsis
/// and anomaly.
#[derive(Debug, Clone, Copy)]
pub struct Graha {
    pub true_lon: f64,
    pub retrograde: bool,
    pub mean: f64,
    pub apogee: f64,
    pub anomaly: f64,
}

/// Mean and true planet for body 1..8 (Sun .. Saturn, 8 = the node, Rahu = node + 180 deg).
pub fn mean_and_true(days: f64, desantara: f64, body: usize) -> Result<Graha> {
    let (mean_lon, y, years, dd) = mean(days, desantara, body)?;
    let sun = if body == 1 { mean_lon } else { mean(days, desantara, 1)?.0 };
    // ~2e8 revolutions for the Moon's apsis since creation: exact arithmetic keeps the fraction, a double would not
    let mut apogee = norm360(apsis_turn(APOGEE_REVOLUTIONS[body], y)?);
    if body == 2 {
        apogee = apogee - years * 7.80380064202824e-10 - dd * 0.1130099537037037;
    }
    let k = norm360(match body {
        1 | 2 | 8 => apogee - mean_lon,
        3 | 5 | 7 => sun - mean_lon,
        _ => mean_lon - sun,
    });
    let (folded, sign) = if matches!(body, 1 | 2 | 8) {
        if k <= 180.0 {
            (if k > 90.0 { 180.0 - k } else { k }, 1i64)
        } else if k <= 270.0 {
            (k - 180.0, -1)
        } else {
            (360.0 - k, -1)
        }
    } else if k <= 180.0 || k > 360.0 {
        (k, 1)
    } else {
        (360.0 - k, -1)
    };
    let (true_lon, retrograde) = match body {
        1 => (sun_manda(mean_lon, folded, sign)?, false),
        2 => (moon_manda(mean_lon, folded, sign)?, false),
        3 | 5 | 7 => star_planet(body, mean_lon, sun, apogee, folded, sign)?,
        4 | 6 => star_planet(body, sun, mean_lon, apogee, folded, sign)?,
        _ => (mean_lon, false),
    };
    Ok(Graha { true_lon, retrograde, mean: mean_lon, apogee, anomaly: k })
}

/// Local mean time -> local true time (days since the Kali epoch), two equation-of-time passes.
fn true_days(days: f64, desantara: f64, ayanamsa: f64) -> Result<f64> {
    let sun = mean_and_true(days, desantara, 1)?;
    let e = equation_of_time(sun.mean, sun.anomaly, ayanamsa);
    let sun = mean_and_true(e + days, desantara, 1)?;
    Ok(equation_of_time(sun.mean, sun.anomaly, ayanamsa) + days)
}

/// Sunrise of the day `trunc(days)` in local true hours (SS 2.60-63), iterated to 0.1 s.
pub fn sunrise_hours(days: f64, desantara: f64, latitude: f64) -> Result<f64> {
    let s24 = py::sin(0.41887902047863906);
    let tan_lat = (latitude * D2R).tan();
    let (mut days, mut out) = (days, 6.0f64);
    for _ in 0..MAX_STEPS {
        days = trunc(days)? + out * (1.0 / 24.0);
        let mut lon = mean_and_true(days, desantara, 1)?.true_lon + precession(days)?;
        if lon > 360.0 {
            lon -= 360.0;
        }
        let b = if lon <= 90.0 {
            lon
        } else if lon <= 180.0 {
            180.0 - lon
        } else if lon <= 270.0 {
            lon - 180.0
        } else if lon <= 360.0 {
            360.0 - lon
        } else {
            lon
        };
        let sign = if lon <= 180.0 { 1.0 } else { -1.0 };
        let sd = py::sin(b * D2R) * s24;
        let dec = div(sd, sqrt(1.0 - sd * sd)?)?.atan2(1.0) * R2D * D2R;
        let x = dec.tan() * tan_lat;
        let c = if x < 1.0 { div(x, sqrt(1.0 - x * x)?)?.atan2(1.0) * 572.9577951308232 } else { 900.0 };
        let old = out;
        out = (60.0 - (c * (1.0 / 60.0) * sign + 45.0)) * 0.4;
        if (out - old).abs() <= 1.1574074074074074e-06 {
            return Ok(out);
        }
    }
    Err(Error::Internal("the Surya Siddhanta's sunrise does not settle".into()))
}

fn asin(x: f64) -> Result<f64> {
    Ok(div(x, sqrt(1.0 - x * x)?)?.atan2(1.0))
}

/// Right ascension of `lon` (< 90 deg) in time minutes (SS 3.42-45), plus `sign` x the ascensional difference unless
/// `equatorial` (declination 24 deg obliquity; cos(decl) taken as cos(24 sin lon)).
fn ascension(latitude: f64, lon: f64, sign: f64, equatorial: bool) -> Result<f64> {
    let r = 57.29577951308232;
    let s = py::sin(lon / r);
    let sd = py::sin(24.0 / r) * s;
    let dec = div(sd, sqrt(1.0 - sd * sd)?)?.atan2(1.0);
    let x = (dec * r / r).tan() * (latitude / r).tan();
    let asc_diff = asin(x)?;
    let c = div(py::cos(24.0 / r) * s, py::cos(s * 24.0 / r))?;
    let ra = if c == 1.0 {
        360.0
    } else if c == -1.0 {
        -360.0
    } else {
        asin(c)? * r * 4.0
    };
    Ok(if equatorial { ra } else { ra + asc_diff * r * 4.0 * sign })
}

/// (sign, add, half-days) of each quadrant
const QUADRANT: [(f64, bool, f64); 5] = [(-1.0, true, 0.0), (1.0, false, 1.0), (1.0, true, 1.0), (-1.0, false, 2.0), (-1.0, true, 2.0)];

/// Time (minutes, 0..1440) for the ecliptic from 0 deg to `lon` + ayanamsa to rise (or to culminate when `equatorial`).
fn rising_minutes(latitude: f64, lon: f64, ayanamsa: f64, equatorial: bool) -> Result<f64> {
    let x = norm360(lon + ayanamsa);
    let half = ascension(latitude, 90.0, -1.0, equatorial)? + ascension(latitude, 90.0, 1.0, equatorial)?;
    let i = trunc(x * 0.011111111111111112)? as i64;
    let y = match i {
        1 => 180.0 - x,
        2 => x - 180.0,
        3 => 360.0 - x,
        4 => x - 360.0,
        _ => x,
    };
    let (sign, add, k) = *QUADRANT.get(usize::try_from(i).map_err(|_| Error::Internal("IndexError: list index out of range".into()))?)
        .ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?;
    let t = ascension(latitude, y, sign, equatorial)?;
    let t = if add { k * half + t } else { k * half - t };
    Ok(norm360(t * 0.25) * 4.0)
}

/// |a - b| folded to [0, 180].
fn angdist(a: f64, b: f64) -> f64 {
    let mut d = (a - b).abs();
    while d >= 360.0 {
        d -= 360.0;
    }
    if d <= 180.0 {
        d
    } else {
        360.0 - d
    }
}

/// The lagna (SS 3.46-49) / the meridian: the point that rose / culminated `minutes` after the Sun at sunrise, moved by
/// the Sun's motion since sunrise.
fn horizon_point(latitude: f64, sun_now: f64, sun_rise: f64, ayanamsa: f64, minutes: f64, equatorial: bool) -> Result<f64> {
    let target = rising_minutes(latitude, sun_rise, ayanamsa, equatorial)? + minutes;
    let mut guess = norm360(minutes * 0.25 + sun_rise);
    let mut r = rising_minutes(latitude, guess, ayanamsa, equatorial)?;
    let (mut n, mut best, mut stale) = (0, f64::INFINITY, 0);
    loop {
        let off = angdist(r * 0.25, target * 0.25);
        if off <= 2.0833333333333335e-4 {
            break;
        }
        if off < best {
            (best, stale) = (off, 0);
        } else {
            stale += 1;
        }
        if stale > 64 || n > MAX_STEPS {
            // near the polar circle a sign can rise twice as slowly as the step assumes, and the guesses swing between
            // points for ever: when 64 steps come no nearer, the point by bisection (an engine change after the port:
            // the Python never returns)
            guess = horizon_bisection(latitude, ayanamsa, target, equatorial)?;
            break;
        }
        guess = norm360((target - r) * 0.25 + guess);
        r = rising_minutes(latitude, guess, ayanamsa, equatorial)?;
        n += 1;
    }
    Ok(norm360(guess) + sun_now - sun_rise)
}

/// The longitude whose rising (culmination) time is `target` minutes, for [`horizon_point`] where its steps don't settle:
/// the rising times grow with the longitude through the circle (below the polar circle), so the degree where they pass
/// `target` (minutes folded to +-720 about it), then bisection to `horizon_point`'s tolerance.
fn horizon_bisection(latitude: f64, ayanamsa: f64, target: f64, equatorial: bool) -> Result<f64> {
    let off = |lon: f64| -> Result<f64> { Ok(py::rem(rising_minutes(latitude, lon, ayanamsa, equatorial)? - target + 720.0, 1440.0) - 720.0) };
    let mut lo = 0.0;
    let mut f_lo = off(lo)?;
    for k in 1..=360 {
        let hi = k as f64;
        let f_hi = off(hi)?;
        if f_lo <= 0.0 && f_hi > 0.0 && f_hi - f_lo < 720.0 {
            let (mut a, mut b) = (lo, hi);
            for _ in 0..200 {
                let mid = (a + b) * 0.5;
                let f = off(mid)?;
                if f.abs() * 0.25 <= 2.0833333333333335e-4 {
                    return Ok(mid);
                }
                if f <= 0.0 {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            return Ok((a + b) * 0.5);
        }
        lo = hi;
        f_lo = f_hi;
    }
    Err(Error::Internal("the Surya Siddhanta's lagna does not settle".into()))
}

/// The Sun's true longitude at `days` (local true time) and the precession (one step of `day_arc`).
fn true_sun_at(days: f64, desantara: f64) -> Result<(f64, f64)> {
    let prec = precession(days)?;
    let sun = mean_and_true(days, desantara, 1)?;
    let e = equation_of_time(sun.mean, sun.anomaly, prec);
    let sun = mean_and_true(e + days, desantara, 1)?;
    let days = equation_of_time(sun.mean, sun.anomaly, prec) + days;
    Ok((mean_and_true(days, desantara, 1)?.true_lon, prec))
}

/// From sunrise of the day of `days`, the minutes for the ecliptic arc `arc` (180: the day) to rise.
fn day_arc(latitude: f64, days: f64, desantara: f64, arc: f64) -> Result<f64> {
    let s0 = sunrise_hours(days, desantara, latitude)?;
    let s1 = sunrise_hours(days + 1.0, desantara, latitude)?;
    let rate = div(34560.0, s1 + 24.0 - s0)?;
    let mut rise = trunc(days)? + s0 * (1.0 / 24.0);
    let prec = precession(rise)?;
    let sun = mean_and_true(rise, desantara, 1)?;
    rise -= equation_of_time(sun.mean, sun.anomaly, prec);
    let mut want = arc * 4.0;
    for _ in 0..MAX_STEPS {
        let (sun, prec) = true_sun_at(div(want, rate)? + rise, desantara)?;
        let r1 = rising_minutes(latitude, norm360(sun), prec, false)?;
        let mut span = rising_minutes(latitude, norm360(sun + arc), prec, false)? - r1;
        if span < 0.0 {
            span += rate;
        }
        if angdist(span * 0.25, want * 0.25) <= 2.0833333333333335e-4 {
            return Ok(span);
        }
        want = (span - want) * 0.5 + want;
    }
    Err(Error::Internal("the Surya Siddhanta's day does not settle".into()))
}

/// The discs, yojanas (index = body 1..7): the Sun's and the Moon's (SS 4.1), the grahas' on the Moon's orbit (SS 7.13:
/// Mars 30, then a quarter of 30 more each, Saturn, Mercury, Jupiter; Venus 60)
const DISC_YOJANAS: [f64; 8] = [0.0, 6500.0, 480.0, 30.0, 45.0, 52.5, 60.0, 37.5];

/// A body's apparent semi-diameter (degrees) in this model, which gives no distances: its disc (`DISC_YOJANAS`), the
/// Sun's and the Moon's by their true daily motion over the mean (SS 4.2), the Sun's carried to the Moon's orbit, 324,000
/// yojanas, from its own, 4,331,500 (SS 4.3, 12.85-86); a minute of arc on the Moon's orbit is 15 yojanas (SS 4.3, 7.14).
/// The grahas' are their mean discs: SS 7.14's correction by the fourth hypotenuse is left out (Burgess takes the verse
/// for an intrusion). `true_speed`: degrees a day.
pub fn semi_diameter(body: usize, true_speed: f64) -> f64 {
    let mut d = DISC_YOJANAS[body];
    if body == 1 || body == 2 {
        d = d * true_speed / (REVOLUTIONS[body] * 360.0 / 1577917828.0);
    }
    if body == 1 {
        d = d * 324000.0 / 4331500.0;
    }
    d / 1800.0
}

/// The SSS ayanamsa: the precession (SS 3.9-10) at the place's local true time, + `delta`.
pub fn ayanamsa(jd_ut: f64, longitude_east: f64, delta: f64) -> Result<f64> {
    let days = jd_ut - KALI_OFFSET + longitude_east * (1.0 / 360.0);
    let desantara = longitude_east - UJJAIN;
    Ok(precession(true_days(days, desantara, precession(days)? + delta)?)? + delta)
}

/// The local date of `local_jd` at `hours` (swe_revjul + swe_julday).
fn sunrise_jd(local_jd: f64, hours: f64) -> f64 {
    (local_jd + 0.5).floor() - 0.5 + hours / 24.0
}

/// The bodies and houses in the SSS model: the lagna, the meridian, the cusps (Porphyry split of the two), each body's
/// longitude and retrogression (Sun .. Ketu), the ayanamsa, and the sidereal time shown in SSS mode.
#[derive(Debug, Clone)]
pub struct Chart {
    pub lagna: f64,
    pub mc: f64,
    pub cusps: [f64; 12],
    pub positions: [(&'static str, f64, bool); 9],
    pub ayanamsa: f64,
    pub sidereal_time: f64,
}

/// The latitude the model reckons at, at most: its rising times (SS 3.42-45) and day length (SS 2.60-63) have no answer
/// past its polar circle, 66 deg (90 less its 24 deg obliquity), and in the last half degree before it a sign rises in
/// seconds. A convention of the app (docs/SOURCES.md section 1.2), as the modern model's polar days are.
pub const POLAR_LIMIT: f64 = 65.5;

/// The chart at `jd_ut` for the place. `ayanamsa_value`: the chosen ayanamsa, or None for the SSS ayanamsa (precession
/// + `delta`); `ayanamsa_first`: what the equation of time reads in place of the chosen ayanamsa (config.py
/// `_ayanamsa_first`). A place past [`POLAR_LIMIT`] is reckoned at it (an engine change after the port: the Python's
/// math domain error).
pub fn chart(jd_ut: f64, longitude_east: f64, latitude: f64, ayanamsa_value: Option<f64>, delta: f64, ayanamsa_first: Option<f64>) -> Result<Chart> {
    let latitude = latitude.clamp(-POLAR_LIMIT, POLAR_LIMIT);
    let Moment { desantara, days, t, prec, ayan, shift } = moment(jd_ut, longitude_east, ayanamsa_value, delta, ayanamsa_first)?;
    let local_jd = jd_ut + longitude_east * (1.0 / 360.0) + (t - days);
    let n = trunc(t)?;
    let mut rise = sunrise_hours(n + 0.5, desantara, latitude)?;
    let mut rise_jd = sunrise_jd(local_jd, rise);
    let mut rise_next;
    if local_jd < rise_jd {
        rise_next = rise;
        rise = sunrise_hours(n - 0.5, desantara, latitude)?;
        rise_jd = sunrise_jd(local_jd - 1.0, rise);
    } else {
        rise_next = sunrise_hours(n + 1.5, desantara, latitude)?;
    }
    let mut minutes = div((local_jd - rise_jd) * 34560.0, rise_next + 24.0 - rise)?;
    let sun_rise = mean_and_true(rise_jd - local_jd + t, desantara, 1)?.true_lon;
    let sun_now = mean_and_true(t, desantara, 1)?.true_lon;
    let asc = horizon_point(latitude, sun_now, sun_rise, prec, minutes, false)?;
    let mut day = day_arc(latitude, t, desantara, 180.0)?;
    if minutes < day * 0.5 {
        // before local noon: the meridian is timed from the previous sunrise
        rise_next = rise;
        rise = sunrise_hours(n - 0.5, desantara, latitude)?;
        minutes = div((local_jd - sunrise_jd(local_jd - 1.0, rise)) * 34560.0, rise_next + 24.0 - rise)?;
        day = day_arc(latitude, t - 1.0, desantara, 180.0)?;
    }
    let mc = horizon_point(latitude, sun_now, sun_rise, prec, minutes - day * 0.5, true)?;
    let (asc, mc) = (asc + shift, mc + shift);
    let h4 = norm360(mc + 180.0);
    let q = norm360(h4 - asc);
    let h2 = norm360(q / 3.0 + asc);
    let h3 = norm360(q / 3.0 + h2);
    let h5 = norm360((30.0 - q / 6.0) * 2.0 + h4);
    let h6 = norm360((30.0 - q / 6.0) * 2.0 + h5);
    let first = [norm360(asc), h2, h3, h4, h5, h6];
    let cusps = [first[0], h2, h3, h4, h5, h6, norm360(first[0] + 180.0), norm360(h2 + 180.0), norm360(h3 + 180.0), norm360(mc),
                 norm360(h5 + 180.0), norm360(h6 + 180.0)];
    let positions = bodies(t, desantara, shift)?;
    Ok(Chart { lagna: norm360(asc), mc: norm360(mc), cusps, positions, ayanamsa: ayan, sidereal_time: 6.5 })
}

/// A moment in the model: the place's longitude east of Ujjain, the days since the Kali epoch in local mean and true
/// time, the precession, the ayanamsa and the shift from the model's own (what [`chart`] and [`positions`] share).
struct Moment {
    desantara: f64,
    days: f64,
    t: f64,
    prec: f64,
    ayan: f64,
    shift: f64,
}

fn moment(jd_ut: f64, longitude_east: f64, ayanamsa_value: Option<f64>, delta: f64, ayanamsa_first: Option<f64>) -> Result<Moment> {
    let desantara = longitude_east - UJJAIN;
    let days = jd_ut - KALI_OFFSET + longitude_east * (1.0 / 360.0);
    let mut ayan = match ayanamsa_value {
        None => precession(days)? + delta,
        Some(a) => a,
    };
    let t = true_days(days, desantara, ayanamsa_first.unwrap_or(ayan))?;
    let prec = precession(t)?;
    if ayanamsa_value.is_none() {
        ayan = prec + delta;
    }
    Ok(Moment { desantara, days, t, prec, ayan, shift: prec - ayan })
}

/// Each body's longitude and retrogression (Sun .. Ketu) at true time `t`.
fn bodies(t: f64, desantara: f64, shift: f64) -> Result<[(&'static str, f64, bool); 9]> {
    const BODIES: [(&str, usize); 9] = [("Sun", 1), ("Moon", 2), ("Mars", 3), ("Mercury", 4), ("Jupiter", 5), ("Venus", 6), ("Saturn", 7),
                                        ("Rahu", 8), ("Ketu", 9)];
    let mut positions = [("", 0.0, false); 9];
    for (i, (name, body)) in BODIES.into_iter().enumerate() {
        let p = mean_and_true(t, desantara, body.min(8))?;
        let lon = p.true_lon + if body == 8 { 180.0 } else { 0.0 } + shift;
        positions[i] = (name, norm360(lon), p.retrograde);
    }
    Ok(positions)
}

/// [`chart`]'s bodies alone, the same to the bit: the lagna, the houses and the sunrises they are timed from are left
/// out, so a search over the grahas' longitudes doesn't make them at every step.
pub fn positions(jd_ut: f64, longitude_east: f64, ayanamsa_value: Option<f64>, delta: f64, ayanamsa_first: Option<f64>) -> Result<[(&'static str, f64, bool); 9]> {
    let m = moment(jd_ut, longitude_east, ayanamsa_value, delta, ayanamsa_first)?;
    bodies(m.t, m.desantara, m.shift)
}

// ---------------------------------------------------------------------------------------------------------------------
// The apsis in exact arithmetic: Fraction(revolutions) * ((Fraction(y) + 1955880000) * Fraction(2.3148148148148147e-10)),
// its fraction of a turn x 360, rounded once to a float, as Python's Fraction gives it.
// ---------------------------------------------------------------------------------------------------------------------

/// A non-negative integer, its 64-bit words from the least significant.
type Big = Vec<u64>;

fn big_mul(a: &[u64], b: &[u64]) -> Big {
    let mut out = vec![0u64; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        let mut carry: u128 = 0;
        for (j, &y) in b.iter().enumerate() {
            let t = u128::from(out[i + j]) + u128::from(x) * u128::from(y) + carry;
            out[i + j] = t as u64;
            carry = t >> 64;
        }
        out[i + b.len()] = carry as u64;
    }
    out
}

fn big_shl(a: &[u64], bits: u32) -> Big {
    let (words, rest) = ((bits / 64) as usize, bits % 64);
    let mut out = vec![0u64; a.len() + words + 1];
    for (i, &x) in a.iter().enumerate() {
        out[i + words] |= x << rest;
        if rest > 0 {
            out[i + words + 1] |= x >> (64 - rest);
        }
    }
    out
}

/// a + b, or a - b with `sub` (a >= b)
fn big_add(a: &[u64], b: &[u64], sub: bool) -> Big {
    let n = a.len().max(b.len()) + 1;
    let mut out = vec![0u64; n];
    let mut carry: i128 = 0;
    for (i, o) in out.iter_mut().enumerate() {
        let x = i128::from(a.get(i).copied().unwrap_or(0));
        let y = i128::from(b.get(i).copied().unwrap_or(0));
        let t = if sub { x - y + carry } else { x + y + carry };
        *o = t.rem_euclid(1 << 64) as u64;
        carry = t.div_euclid(1 << 64);
    }
    out
}

fn big_cmp(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let n = a.len().max(b.len());
    (0..n).rev().map(|i| a.get(i).copied().unwrap_or(0).cmp(&b.get(i).copied().unwrap_or(0))).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
}

fn big_bits(a: &[u64]) -> u32 {
    a.iter().rposition(|&w| w != 0).map_or(0, |i| i as u32 * 64 + (64 - a[i].leading_zeros()))
}

fn big_bit(a: &[u64], i: u32) -> bool {
    a.get((i / 64) as usize).is_some_and(|w| (w >> (i % 64)) & 1 == 1)
}

/// The low `bits` bits of `a`.
fn big_low(a: &[u64], bits: u32) -> Big {
    let mut out: Big = a.to_vec();
    for (i, w) in out.iter_mut().enumerate() {
        let lo = i as u32 * 64;
        if lo >= bits {
            *w = 0;
        } else if bits - lo < 64 {
            *w &= (1u64 << (bits - lo)) - 1;
        }
    }
    out
}

/// `a` x 2**`exp`, rounded once to the nearest float (ties to even), as int / int is in CPython.
fn big_to_f64(a: &[u64], exp: i32) -> f64 {
    let n = big_bits(a);
    if n == 0 {
        return 0.0;
    }
    let shift = n.saturating_sub(53);
    let mut top: u64 = 0;
    for i in (shift..n).rev() {
        top = (top << 1) | u64::from(big_bit(a, i));
    }
    if shift > 0 && big_bit(a, shift - 1) {
        let sticky = (0..shift - 1).any(|i| big_bit(a, i));
        if sticky || top & 1 == 1 {
            top += 1;
        }
    }
    let e = exp + shift as i32;
    // an exact power of two (the result stays in the normal range: a fraction of 360 degrees)
    top as f64 * f64::from_bits(((1023 + e) as u64) << 52)
}

/// A float as (negative, mantissa, exponent): x = +-m * 2**e.
fn parts(x: f64) -> (bool, u64, i32) {
    let bits = x.to_bits();
    let neg = bits >> 63 == 1;
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    if exp == 0 {
        (neg, frac, -1074)
    } else {
        (neg, frac | (1u64 << 52), exp - 1075)
    }
}

/// float(frac(revolutions x (y + 1955880000) x 2.3148148148148147e-10) x 360), in exact arithmetic.
fn apsis_turn(revolutions: u64, y: f64) -> Result<f64> {
    if revolutions == 0 {
        return Ok(0.0);
    }
    if !y.is_finite() {
        return Err(Error::Value("cannot convert a non-finite float to a fraction".into()));
    }
    const SINCE_CREATION: u64 = 1_955_880_000;
    let (neg, my, ey) = parts(y);
    let (_, mc, ec) = parts(2.3148148148148147e-10);
    let e0 = if my == 0 { 0 } else { ey.min(0) };
    if -e0 > 4096 || ey > 4096 {
        return Err(Error::NotPorted("an apsis of a moment this far from the epoch"));
    }
    // y + 1955880000 over the common denominator 2**-e0
    let k = big_shl(&[SINCE_CREATION], (-e0) as u32);
    let yy = big_shl(&[my], (ey - e0) as u32);
    let sum = if neg {
        if big_cmp(&yy, &k) == std::cmp::Ordering::Greater {
            // y below -1955880000: never a moment of this calendar
            return Err(Error::NotPorted("an apsis before creation"));
        }
        big_add(&k, &yy, true)
    } else {
        big_add(&k, &yy, false)
    };
    let a = big_mul(&big_mul(&sum, &[mc]), &[revolutions]);
    let exp = e0 + ec;
    if exp >= 0 {
        return Ok(0.0); // a whole number of turns
    }
    let s = (-exp) as u32;
    let frac = big_mul(&big_low(&a, s), &[360]);
    Ok(big_to_f64(&frac, exp))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discs_at_their_mean_motion() {
        // SS 4.1-3: the Moon's 480 yojanas are 32' across, the Sun's 6500 on the Moon's orbit 32' 24.8" (Burgess's
        // note); SS 7.13: Mars 2', Venus 4'
        let mean = |b: usize| REVOLUTIONS[b] * 360.0 / 1577917828.0;
        assert!((semi_diameter(2, mean(2)) * 60.0 - 16.0).abs() < 1e-12);
        assert!((semi_diameter(1, mean(1)) * 120.0 - (32.0 + 24.8 / 60.0)).abs() < 1e-3);
        assert!((semi_diameter(2, mean(2) * 1.1) * 60.0 - 17.6).abs() < 1e-12);
        assert_eq!((semi_diameter(3, 0.5) * 60.0, semi_diameter(6, -0.5) * 60.0), (1.0, 2.0));
    }

    #[test]
    fn exact_apsis_as_python_fractions() {
        // python3 -c "from fractions import Fraction as F; import math
        // for r, y in ...: a = F(r) * ((F(y) + 1955880000) * F(2.3148148148148147e-10)); print(repr(float((a - math.trunc(a)) * 360)))"
        let cases = [(488203000, 5120.123456789, 314.96932795830134), (387, 5120.123456789, 77.29512398147885), (204, -12.5, 129.95978749999864),
                     (488203000, 0.0, 89.99999672831032), (488203000, 1e-30, 89.99999672831032), (535, 14123.876543210987, 80.27968949588124)];
        for (r, y, want) in cases {
            assert_eq!(apsis_turn(r, y).unwrap(), want, "{r} {y}");
        }
    }
}
