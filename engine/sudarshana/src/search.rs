//! Time searches (core_logic/time_search.py; astronomy, docs/SOURCES.md section 12): when a longitude, a difference, a
//! sum or a midpoint of two reaches a value, with the Python's steps and tolerances, so a moment is found to the same
//! bit:
//!
//! * [`longitude_event`]: steps of 1/12 day when the lagna is involved, 3 days for the Moon, 10 days otherwise (halved for
//!   midpoints; negative to search back) until the value wraps through the target, then refined (regula falsi) to
//!   1.157e-5 day (the lagna: 7.7e-7 day);
//! * [`part_entries`]: every move of a body into the next part of the zodiac (a sign, a nakshatra) or, retrograde, the
//!   one before;
//! * [`retrograde_station`] and the event spans that fit a derived chart's dasa ([`retrograde_period`],
//!   [`event_period`], [`half_cycle_period`]); [`varga_window`], [`sign_window`];
//! * [`ecliptic_rise_set`]: rising and setting by the ecliptic; [`cusps_by_reference`]; the user's [`special_lagna`]
//!   and [`special_point`];
//! * the Mundane tab's calendar charts (SS 14, the measures of time): [`solar_year`], [`solar_month`], [`lunar_year`],
//!   [`lunar_month`], [`lunar_day`] (SS 2.66), [`fortnight`].
//!
//! Bodies are point indices: 0 Lagna, 1 Sun .. 9 Ketu. Times are UT Julian days. Each moment takes the Swiss Ephemeris
//! for itself, as the Python's `planet_positions` does, so other requests go on between.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::ephemeris::{body_id, body_place, house_cusps, lagna_at, Birth, Config, Frame, Houses, Place};
use crate::error::{Error, Result};
use crate::py;

pub const NAMES: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
/// One second, in days.
pub const SECOND: f64 = 1.1574074074074073e-05;
pub const LAGNA_TOL: f64 = 7.716049382716049e-07;
pub const MINUTE: f64 = 1.0 / 1440.0;

/// The fastest each body moves, degrees a day, a little over the most found in 600 years (the true Rahu 0.259): a pair
/// can move apart or together at most the sum, which bounds what a step can hide ([`crossing`]).
pub fn max_speed(name: &str) -> f64 {
    match name {
        "Sun" => 1.05,
        "Moon" => 15.5,
        "Mars" => 0.82,
        "Mercury" => 2.25,
        "Jupiter" => 0.26,
        "Venus" => 1.3,
        "Saturn" => 0.14,
        "Rahu" | "Ketu" => 0.27,
        "Uranus" => 0.07,
        "Neptune" | "Pluto" => 0.045,
        _ => f64::NAN,
    }
}

/// A function of time searched through: jd -> a value in [0, 360).
pub type F<'a> = dyn FnMut(f64) -> Result<f64> + 'a;

/// One body's sidereal longitude as a function of time (time_search.body_longitude, ephemeris.longitude_func): the
/// lagna at the birth's place, or a body as `planet_positions(jd, cfg, birth)` gives it.
#[derive(Clone, Copy)]
pub struct Lon<'a> {
    name: &'static str,
    cfg: &'a Config,
    birth: Option<&'a Birth>,
}

impl Lon<'_> {
    pub fn at(&self, jd: f64) -> Result<f64> {
        let mut s = swisseph::lock();
        match (self.name, self.birth) {
            ("Lagna", Some(b)) => lagna_at(&mut s, jd, b, self.cfg),
            // the Surya Siddhanta model: planet_positions' own (no frame of Swiss Ephemeris rows)
            _ if self.cfg.siddhanta == 1 => Ok(body_place(&mut s, jd, self.cfg, self.birth, self.name)?.lon),
            _ => {
                let fr = Frame::new(&mut s, jd, self.cfg, self.birth, false)?;
                Ok(fr.lon(self.name, &fr.rows(&mut s, self.cfg, self.birth, &[body_id(self.name, self.cfg)])?[0]))
            }
        }
    }

    /// This body's and `other`'s longitudes at one moment: one frame for both when neither is the lagna.
    pub fn with(&self, other: &Lon, jd: f64) -> Result<(f64, f64)> {
        if self.name == "Lagna" || other.name == "Lagna" || self.cfg.siddhanta == 1 {
            return Ok((self.at(jd)?, other.at(jd)?));
        }
        let mut s = swisseph::lock();
        let fr = Frame::new(&mut s, jd, self.cfg, self.birth, false)?;
        let rows = fr.rows(&mut s, self.cfg, self.birth, &[body_id(self.name, self.cfg), body_id(other.name, self.cfg)])?;
        Ok((fr.lon(self.name, &rows[0]), fr.lon(other.name, &rows[1])))
    }
}

/// A search's positions over many moments (server/timeline.py's `at`): each moment's frame and each body computed once,
/// and only when asked for (the Python computes every body at every moment it is asked; each body is computed on its
/// own, so the numbers are the same).
pub struct Sky<'a> {
    cfg: &'a Config,
    birth: Option<&'a Birth>,
    moments: RefCell<HashMap<u64, (Frame, HashMap<i32, [f64; 6]>)>>,
}

impl<'a> Sky<'a> {
    pub fn new(cfg: &'a Config, birth: Option<&'a Birth>) -> Sky<'a> {
        Sky { cfg, birth, moments: RefCell::new(HashMap::new()) }
    }

    fn with<T>(&self, jd: f64, name: &'static str, rate: bool, f: impl FnOnce(&Frame, &[f64; 6]) -> T) -> Result<T> {
        let id = body_id(name, self.cfg);
        let key = jd.to_bits();
        let mut m = self.moments.borrow_mut();
        let ready = m.get(&key).is_some_and(|(fr, rows)| rows.contains_key(&id) && (!rate || fr.has_rate()));
        if !ready {
            let mut s = swisseph::lock();
            if !m.contains_key(&key) {
                m.insert(key, (Frame::new(&mut s, jd, self.cfg, self.birth, rate)?, HashMap::new()));
            }
            let (fr, rows) = m.get_mut(&key).expect("the moment");
            if rate {
                fr.rate(&mut s, self.cfg)?;
            }
            if !rows.contains_key(&id) {
                if id < 0 {
                    return Err(Error::Internal(format!("KeyError: {}", py::repr_str(name))));
                }
                let r = fr.rows(&mut s, self.cfg, self.birth, &[id])?[0];
                rows.insert(id, r);
            }
        }
        let (fr, rows) = &m[&key];
        Ok(f(fr, &rows[&id]))
    }

    /// A body's longitude at `jd`.
    pub fn lon(&self, jd: f64, name: &'static str) -> Result<f64> {
        if self.cfg.siddhanta == 1 {
            return Ok(self.place(jd, name)?.lon);
        }
        self.with(jd, name, false, |fr, r| fr.lon(name, r))
    }

    /// A body's place (its speed too) at `jd`.
    pub fn place(&self, jd: f64, name: &'static str) -> Result<Place> {
        if self.cfg.siddhanta == 1 {
            // the Surya Siddhanta model: planet_positions' own (no frame of Swiss Ephemeris rows)
            return body_place(&mut swisseph::lock(), jd, self.cfg, self.birth, name);
        }
        self.with(jd, name, true, |fr, r| fr.place(name, r))
    }
}

/// [`Lon`] of a body by name ("Lagna", a graha, an outer planet); the lagna needs the place.
pub fn longitude_func<'a>(name: &'static str, cfg: &'a Config, birth: Option<&'a Birth>) -> Result<Lon<'a>> {
    if name == "Lagna" && birth.is_none() {
        return Err(Error::Value("the lagna needs a place (birth)".into()));
    }
    Ok(Lon { name, cfg, birth })
}

/// [`Lon`] of a point index (0 Lagna, 1 Sun .. 9 Ketu).
pub fn body_longitude<'a>(p: usize, cfg: &'a Config, birth: Option<&'a Birth>) -> Result<Lon<'a>> {
    longitude_func(NAMES[p], cfg, birth)
}

fn step(a: usize, b: Option<usize>, mid: bool, backward: bool) -> f64 {
    let mut step = if a == 0 || b == Some(0) {
        1.0 / 12.0
    } else if a == 2 || b == Some(2) {
        3.0
    } else {
        10.0
    };
    if mid {
        step *= 0.5;
    }
    if backward {
        -step
    } else {
        step
    }
}

/// time_search._step: the search's step for a body or a pair.
pub fn search_step(a: usize, b: Option<usize>, mid: bool, backward: bool) -> f64 {
    step(a, b, mid, backward)
}

fn wrap(u: f64, v: f64) -> bool {
    (u > 240.0 && v < 120.0) || (u < 120.0 && v > 240.0)
}

fn near(u: f64) -> f64 {
    let v = 360.0 - u;
    if v < u {
        v
    } else {
        u
    }
}

type Bracket = (f64, f64, f64, f64);

/// The first bracket in [a, c] (in the search's direction) that wraps, or None.
fn hidden(f: &mut F, speed: Option<f64>, a: f64, fa: f64, c: f64, fc: f64) -> Result<Option<Bracket>> {
    let Some(sp) = speed else { return Ok(None) };
    if (c - a).abs() < MINUTE || near(fa) + near(fc) > sp * (c - a).abs() {
        return Ok(None);
    }
    let m = 0.5 * (a + c);
    let fm = f(m)?;
    if wrap(fa, fm) {
        return Ok(Some((a, fa, m, fm)));
    }
    if let Some(h) = hidden(f, speed, a, fa, m, fm)? {
        return Ok(Some(h));
    }
    if wrap(fm, fc) {
        Ok(Some((m, fm, c, fc)))
    } else {
        hidden(f, speed, m, fm, c, fc)
    }
}

/// time_search._crossing: step until f (in [0, 360)) wraps through 0 / 360 (below 120 <-> above 240), then narrow the
/// bracket as it repeats until it is under `tol`: the regula-falsi point x, a new bracket x + 1/1024 (then 1/16) of the
/// way to each end when the wrap lies between them, else halve; the later end. A forward search with `stop` gives up
/// past it and returns some moment later than `stop`.
/// `speed`: the most f moves in a day. A step whose ends do not wrap can still hold two crossings, out and back; unless
/// the ends are too far from the target for f to reach it and come back in the step, the step is halved, down to a
/// minute, to find them.
pub fn crossing(f: &mut F, jd: f64, step: f64, tol: f64, stop: Option<f64>, speed: Option<f64>) -> Result<f64> {
    let (mut a, mut fa) = (jd, f(jd)?);
    let (mut c, mut fc) = (a, fa);
    let mut found = false;
    for _ in 0..100000 {
        c = a + step;
        fc = f(a + step)?;
        if wrap(fa, fc) {
            found = true;
            break;
        }
        if let Some(h) = hidden(f, speed, a, fa, c, fc)? {
            (a, fa, c, fc) = h;
            found = true;
            break;
        }
        (a, fa) = (c, fc);
        if let Some(s) = stop {
            if a > s {
                return Ok(a);
            }
        }
    }
    if !found {
        // e.g. a sign the lagna never reaches near a pole: the routes answer 422
        return Err(Error::Value("no crossing found".into()));
    }
    while (a - c).abs() > tol && fa != fc {
        let (lo_x, hi_x, small, big) = if fa < fc { (a, c, fa, fc) } else { (c, a, fc, fa) };
        // from lo_x, and 360 - big first: (small + 360) - big lost small's digits (the Python's comment)
        let x = lo_x + (hi_x - lo_x) * small / (small + (360.0 - big));
        let mut narrowed = false;
        for k in [1024.0, 16.0] {
            let (p, q) = (x + (a - x) / k, x + (c - x) / k);
            let fp = f(p)?;
            if !wrap(fa, fp) {
                let fq = f(q)?;
                if wrap(fp, fq) {
                    (a, fa, c, fc) = (p, fp, q, fq);
                    narrowed = true;
                    break;
                }
            }
        }
        if !narrowed {
            let m = (a + c) * 0.5;
            let fm = f(m)?;
            if wrap(fm, fa) {
                (c, fc) = (m, fm);
            } else {
                (a, fa) = (m, fm);
            }
        }
    }
    Ok(if c > a { c } else { a })
}

/// How a pair's longitudes combine in [`longitude_event`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// lon(a) - lon(b)
    Diff,
    /// lon(a) + lon(b)
    Sum,
    /// the midpoint of a and b
    Mid,
}

impl Mode {
    pub fn parse(s: &str) -> Result<Mode> {
        match s {
            "diff" => Ok(Mode::Diff),
            "sum" => Ok(Mode::Sum),
            "mid" => Ok(Mode::Mid),
            _ => Err(Error::Value(s.to_string())),
        }
    }
}

/// The first moment after (before) `jd` when lon(a) - target (`b` None), lon(a) - lon(b) - target (Diff), lon(a) +
/// lon(b) - target (Sum) or the midpoint of a and b minus the target (Mid) passes through 0. `stop`: see [`crossing`].
#[allow(clippy::too_many_arguments)]
pub fn longitude_event(jd: f64, a: usize, target: f64, b: Option<usize>, mode: Mode, backward: bool, cfg: &Config,
                       birth: Option<&Birth>, stop: Option<f64>) -> Result<f64> {
    let fa = body_longitude(a, cfg, birth)?;
    let fb = match b {
        Some(b) => Some(body_longitude(b, cfg, birth)?),
        None => None,
    };
    // the pair at one moment (fb is 0 for a lone body, as the Python's lambda)
    let both = |t: f64| -> Result<(f64, f64)> {
        match fb {
            Some(l) => fa.with(&l, t),
            None => Ok((fa.at(t)?, 0.0)),
        }
    };
    let mut f = |t: f64| -> Result<f64> {
        let (x, y) = both(t)?;
        Ok(match mode {
            Mode::Diff => py::rem(x - y - target, 360.0),
            Mode::Sum => py::rem(x + y - target, 360.0),
            Mode::Mid => py::rem(py::rem(x - y, 360.0) * 0.5 + y - target, 360.0),
        })
    };
    let lagna = a == 0 || b == Some(0);
    let tol = if lagna { LAGNA_TOL } else { SECOND };
    // the lagna's speed has no useful bound, and the midpoint jumps 180 deg where a - b wraps: plain steps for those
    let speed = if lagna || mode == Mode::Mid { None } else { Some(max_speed(NAMES[a]) + b.map_or(0.0, |b| max_speed(NAMES[b]))) };
    crossing(&mut f, jd, step(a, b, mode == Mode::Mid, backward), tol, stop, speed)
}

/// A body's longitude reaching `target` (a lone body's [`longitude_event`]).
pub fn reaches(jd: f64, p: usize, target: f64, backward: bool, cfg: &Config, birth: Option<&Birth>) -> Result<f64> {
    longitude_event(jd, p, target, None, Mode::Diff, backward, cfg, birth, None)
}

/// Every move of a body (`lon`: jd -> longitude) from one `part`-degree part of the zodiac (a sign, a nakshatra) into
/// the next or, retrograde, the one before, in [jd0, jd1]: (moment, index of the part entered), by time. From each
/// moment the nearer edge, either way, of the part it is in. `speed`: the most the body moves in a day ([`crossing`]).
pub fn part_entries(lon: &mut F, jd0: f64, jd1: f64, part: f64, step: f64, speed: Option<f64>) -> Result<Vec<(f64, i64)>> {
    let n = (360.0 / part).round_ties_even() as i64;
    let mut out = Vec::new();
    let mut j = jd0;
    loop {
        let at = (py::floordiv(py::rem(lon(j)?, 360.0), part) as i64).rem_euclid(n);
        let up_at = ((at + 1).rem_euclid(n)) as f64 * part;
        let up = crossing(&mut |t: f64| Ok(py::rem(lon(t)? - up_at, 360.0)), j, step, SECOND, Some(jd1), speed)?;
        let down_at = at as f64 * part;
        let until = if jd1 < up { jd1 } else { up };
        let down = crossing(&mut |t: f64| Ok(py::rem(lon(t)? - down_at, 360.0)), j, step, SECOND, Some(until), speed)?;
        let to;
        (j, to) = if down < up { (down, (at - 1).rem_euclid(n)) } else { (up, (at + 1).rem_euclid(n)) };
        if j > jd1 {
            return Ok(out);
        }
        out.push((j, to));
    }
}

/// The moment lon(a) + lon(b) reaches `target` (yoga end times: Sun + Moon).
pub fn sum_event(jd: f64, a: usize, b: usize, target: f64, backward: bool, cfg: &Config, birth: Option<&Birth>) -> Result<f64> {
    longitude_event(jd, a, target, Some(b), Mode::Sum, backward, cfg, birth, None)
}

/// A body's speed sign at a moment, as `planet_positions(jd, cfg)` gives it (no place).
fn retrograde_at(p: usize, jd: f64, cfg: &Config) -> Result<bool> {
    if p == 0 {
        return Err(Error::Internal("KeyError: 'Lagna'".into()));
    }
    let mut s = swisseph::lock();
    Ok(body_place(&mut s, jd, cfg, None, NAMES[p])?.speed < 0.0)
}

/// The steps the Python takes before it would search for ever (the mean nodes never turn): a 500 here instead.
const STATION_STEPS: usize = 1_000_000;

/// The next (previous) change of retrograde state of body `p` after `jd`, and the state after it (before it, searching
/// back): steps under half the shortest run (Mercury's retrogressions are as short as 19.8 days; the true Rahu turns
/// every few days, runs as short as 0.2 day), then bisection to 1 s.
pub fn retrograde_station(jd: f64, p: usize, forward: bool, cfg: &Config) -> Result<(f64, bool)> {
    let step = if p == 8 || p == 9 { 0.05 } else { 10.0 };
    let step = if forward { step } else { -step };
    let (mut lo, s0) = (jd, retrograde_at(p, jd, cfg)?);
    let mut hi = lo + step;
    let mut n = 0;
    while retrograde_at(p, hi, cfg)? == s0 {
        (lo, hi) = (hi, hi + step);
        n += 1;
        if n > STATION_STEPS {
            return Err(Error::Internal("no station: the Python searches for ever".into()));
        }
    }
    while (hi - lo).abs() > SECOND {
        let m = 0.5 * (lo + hi);
        if retrograde_at(p, m, cfg)? == s0 {
            lo = m;
        } else {
            hi = m;
        }
    }
    Ok((hi, !s0))
}

/// The next (previous) station of `p` (Ketu as Rahu) and the station after it; the chart moves to the first, the dasa
/// spans the two.
pub fn retrograde_period(jd: f64, p: usize, forward: bool, cfg: &Config) -> Result<(f64, f64)> {
    let p = if p == 9 { 8 } else { p };
    let (t1, _) = retrograde_station(jd, p, forward, cfg)?;
    Ok((t1, retrograde_station(t1, p, true, cfg)?.0))
}

/// The event ([`longitude_event`]) before (after) `jd` and its next recurrence, searched from 0.0035 day after it.
#[allow(clippy::too_many_arguments)]
pub fn event_period(jd: f64, a: usize, target: f64, b: Option<usize>, mode: Mode, backward: bool, cfg: &Config,
                    birth: Option<&Birth>) -> Result<(f64, f64)> {
    let t1 = longitude_event(jd, a, target, b, mode, backward, cfg, birth, None)?;
    Ok((t1, longitude_event(t1 + 0.0035, a, target, b, mode, false, cfg, birth, None)?))
}

/// The nearer (in the search direction) of the events at `target` and `target` + 180, and the next event at the other
/// one (e.g. new moon to full moon).
#[allow(clippy::too_many_arguments)]
pub fn half_cycle_period(jd: f64, a: usize, target: f64, b: Option<usize>, mode: Mode, backward: bool, cfg: &Config,
                         birth: Option<&Birth>) -> Result<(f64, f64)> {
    let opp = py::rem(target + 180.0, 360.0);
    let ta = longitude_event(jd, a, target, b, mode, backward, cfg, birth, None)?;
    let tb = longitude_event(jd, a, opp, b, mode, backward, cfg, birth, None)?;
    let b_first = if backward { tb > ta } else { tb < ta };
    let (start, nxt) = if b_first { (tb, target) } else { (ta, opp) };
    Ok((start, longitude_event(start + 0.0035, a, nxt, b, mode, false, cfg, birth, None)?))
}

/// (days since `p` entered its 30 / `multiplier` degree part (a whole number of parts a sign, or 2.25 for the nakshatras), days until it leaves it): the later of the last moments
/// at either end of the part, the earlier of the next (so a retrograde body is followed); Ketu as Rahu.
pub fn varga_window(jd: f64, p: usize, multiplier: f64, cfg: &Config, birth: Option<&Birth>) -> Result<(f64, f64)> {
    let p = if p == 9 { 8 } else { p };
    let span = 30.0 / multiplier;
    let lo = (body_longitude(p, cfg, birth)?.at(jd)? * multiplier * 0.03333333333333333).trunc() * span;
    let ev = |lon: f64, back: bool| longitude_event(jd, p, py::rem(lon, 360.0), None, Mode::Diff, back, cfg, birth, None);
    let (e1, e2) = (ev(lo, true)?, ev(lo + span, true)?);
    let entry = if e2 > e1 { e2 } else { e1 };
    let (x1, x2) = (ev(lo + span, false)?, ev(lo, false)?);
    let exit = if x2 < x1 { x2 } else { x1 };
    Ok((jd - entry, exit - jd))
}

/// (entry, exit) of body `p` in `sign` (default: its sign at `jd`), stepping 1/12 day (lagna), 3 (Moon) or 10 days from
/// `jd` (back when `backward`) to reach the sign, then bisection to 1 s for both ends.
pub fn sign_window(jd: f64, p: usize, sign: Option<i64>, backward: bool, cfg: &Config, birth: Option<&Birth>) -> Result<(f64, f64)> {
    let f = body_longitude(p, cfg, birth)?;
    let sg = |t: f64| -> Result<i64> { Ok((py::floordiv(f.at(t)?, 30.0) as i64).rem_euclid(12)) };
    let sign = match sign {
        Some(s) => s,
        None => sg(jd)?,
    };
    let mut step = if p == 0 {
        1.0 / 12.0
    } else if p == 2 {
        3.0
    } else {
        10.0
    };
    if backward {
        step = -step;
    }
    let mut t = jd - SECOND;
    let mut n = 0;
    while sg(t)? != sign {
        t += step;
        n += 1;
        if n > STATION_STEPS {
            return Err(Error::Internal("the sign is never reached: the Python searches for ever".into()));
        }
    }
    let inside = t;
    let edge = |direction: f64| -> Result<f64> {
        let mut out = inside + direction;
        while sg(out)? == sign {
            out += direction;
        }
        let (mut lo, mut hi) = (inside, out);
        while (hi - lo).abs() > SECOND {
            let m = 0.5 * (lo + hi);
            if sg(m)? == sign {
                lo = m;
            } else {
                hi = m;
            }
        }
        Ok(lo)
    };
    Ok((edge(-step.abs())?, edge(step.abs())?))
}

/// Body `p` at `target` (mode 1), or the difference (sum, mode 2) of `p` and `relative_to` at it.
#[allow(clippy::too_many_arguments)]
pub fn reaches_longitude(jd: f64, p: usize, target: f64, backward: bool, relative_to: Option<usize>, sum_with: bool, cfg: &Config,
                         birth: Option<&Birth>) -> Result<f64> {
    match relative_to {
        None => longitude_event(jd, p, target, None, Mode::Diff, backward, cfg, birth, None),
        Some(r) => longitude_event(jd, p, target, Some(r), if sum_with { Mode::Sum } else { Mode::Diff }, backward, cfg, birth, None),
    }
}

/// Body radii, km (Sun .. Saturn).
const RADIUS_KM: [f64; 8] = [0.0, 695500.0, 1737.4, 3397.0, 2439.7, 71492.0, 6051.8, 60268.0];

/// Apparent semi-diameter (deg) of body `p` at `jd` (`place`, its position there): radius x 6.68e-9 AU/km / distance
/// x 57.3; 0 for SunriseDefinition 0 and 3, + 0.5667 deg of refraction for 2.
/// The Surya Siddhanta model gives no distance (the Python's ZeroDivisionError, until this engine's change): its own
/// discs by the true daily motion, or with `cfg.sss_discs` 1 the drik ephemeris' distance at the moment (Settings >
/// Discs in the Sri Surya Siddhanta model).
pub fn semi_diameter(p: usize, place: &Place, jd: f64, sunrise_definition: i64, cfg: &Config) -> Result<f64> {
    if sunrise_definition == 0 || sunrise_definition == 3 || p >= RADIUS_KM.len() {
        return Ok(0.0);
    }
    let sd = if cfg.siddhanta == 1 && cfg.sss_discs == 0 {
        crate::surya_siddhanta::semi_diameter(p, place.speed)
    } else {
        let dist_au = if cfg.siddhanta == 1 {
            let drik = Config { siddhanta: 0, topocentric: false, ..cfg.clone() };
            body_place(&mut swisseph::lock(), jd, &drik, None, NAMES[p])?.dist
        } else {
            place.dist
        };
        if dist_au == 0.0 {
            return Err(Error::Internal("ZeroDivisionError: float division by zero".into()));
        }
        RADIUS_KM[p] * 6.684578082767149e-09 / dist_au * 57.29577951308232
    };
    Ok(if sunrise_definition == 2 {
        sd + 0.5666666666666667
    } else {
        sd
    })
}

/// (rise, set) of body `p` by the ecliptic: the lagna at lon(p) - sd, then at lon(p) + 180 + sd; sd ([`semi_diameter`])
/// from the body at `jd`.
pub fn ecliptic_rise_set(jd: f64, p: usize, birth: &Birth, sunrise_definition: i64, backward: bool, cfg: &Config) -> Result<(f64, f64)> {
    if p == 0 {
        return Err(Error::Internal("KeyError: 'Lagna'".into()));
    }
    let place = body_place(&mut swisseph::lock(), jd, cfg, None, NAMES[p])?;
    let sd = semi_diameter(p, &place, jd, sunrise_definition, cfg)?;
    let rise = longitude_event(jd, 0, -sd, Some(p), Mode::Diff, backward, cfg, Some(birth), None)?;
    let set = longitude_event(jd, 0, sd + 180.0, Some(p), Mode::Diff, backward, cfg, Some(birth), None)?;
    Ok((rise, set))
}

/// The houses at the moment (back from birth + 0.0035 day) the lagna reaches `ref_lon`.
pub fn cusps_by_reference(birth: &Birth, ref_lon: f64, system: &str, cfg: &Config) -> Result<Houses> {
    let jd = longitude_event(birth.jd_ut() + 0.0035, 0, ref_lon, None, Mode::Diff, true, cfg, Some(birth), None)?;
    house_cusps(&mut swisseph::lock(), jd, birth.latitude, birth.longitude_east, system, cfg)
}

/// The user's special lagna (a convention, docs/SOURCES.md section 5; SpecialLagnaPlanet / SpeedFactor / NodesReverse):
/// `planet`'s longitude at its last rise by the ecliptic, moving `speed` circles a day since (backwards for Rahu / Ketu).
pub fn special_lagna(birth: &Birth, planet: usize, speed: f64, nodes_reverse: bool, sunrise_definition: i64, cfg: &Config) -> Result<f64> {
    let rise = ecliptic_rise_set(birth.jd_ut(), planet, birth, sunrise_definition, true, cfg)?.0;
    let arc = (birth.jd_ut() - rise) * speed * 360.0;
    let lon = body_longitude(planet, cfg, Some(birth))?.at(rise)?;
    Ok(py::rem(if nodes_reverse && (planet == 8 || planet == 9) { lon - arc } else { lon + arc }, 360.0))
}

/// What the user's special point is measured from (SpecialPointUsePlanet / UseSaham / UseRasi / UseMidPoint).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointFrom {
    Planet(usize),
    Saham(f64),
    Sign(i64),
    Midpoint(usize, usize),
    Nothing,
}

/// The user's special point: the offset (negated when behind) from the planet's longitude, a saham's, the start of a
/// sign, or the midpoint of two points (`points` by point index); with none of them, twice the offset. Not reduced mod 360.
pub fn special_point(points: &[f64], deg: f64, minutes: f64, seconds: f64, after: bool, from: PointFrom) -> f64 {
    let mut off = minutes * 0.016666666666666666 + seconds * 0.0002777777777777778 + deg;
    if !after {
        off = -off;
    }
    match from {
        PointFrom::Planet(p) => points[p] + off,
        PointFrom::Saham(s) => s + off,
        PointFrom::Sign(s) => s as f64 * 30.0 + off,
        PointFrom::Midpoint(m0, m1) => {
            let (a, b) = (points[m1], points[m0]);
            py::rem(py::rem(a - b, 360.0) * 0.5 + b, 360.0) + off
        }
        PointFrom::Nothing => off + off,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The Mundane tab's calendar charts (SS 14: the measures of time)
// ---------------------------------------------------------------------------------------------------------------------

fn tropical(cfg: &Config) -> Config {
    Config { ayanamsa: "TROPICAL".into(), ..cfg.clone() }
}

fn lon_now(name: &'static str, jd: f64, cfg: &Config) -> Result<f64> {
    longitude_func(name, cfg, None)?.at(jd) // without the ayanamsa's rate, which only the speeds need
}

/// Solar New Year: the Sun's entry into `sign` (SolarYrSign), in tropical signs with `tropical` (SolarYrTrop), before
/// (after) `jd`.
pub fn solar_year(jd: f64, backward: bool, sign: i64, tropical_signs: bool, cfg: &Config) -> Result<f64> {
    let c = if tropical_signs { tropical(cfg) } else { cfg.clone() };
    reaches(jd, 1, sign as f64 * 30.0, backward, &c, None)
}

/// Solar New Month (SS 14.3): the Sun's last (next) entry into a sign.
pub fn solar_month(jd: f64, backward: bool, tropical_signs: bool, cfg: &Config) -> Result<f64> {
    let c = if tropical_signs { tropical(cfg) } else { cfg.clone() };
    let sign = py::floordiv(lon_now("Sun", jd, &c)?, 30.0) as i64;
    reaches(jd, 1, py::rem((if backward { sign } else { sign + 1 }) as f64 * 30.0, 360.0), backward, &c, None)
}

/// Lunar New Year: `definition` LunarYrDef = 2 x month kind + tropical; kind 0 Suklanta, 1 Amanta, 2 Solar. The Sun's
/// entry into `sign` (LunarYrSign; before or after `jd`), and for the lunar kinds the first Full or New Moon after it.
pub fn lunar_year(jd: f64, backward: bool, definition: i64, sign: i64, cfg: &Config) -> Result<f64> {
    let kind = definition.div_euclid(2);
    let c = if definition & 1 != 0 { tropical(cfg) } else { cfg.clone() };
    let entry = reaches(jd, 1, sign as f64 * 30.0, backward, &c, None)?;
    if kind == 2 {
        return Ok(entry);
    }
    longitude_event(entry, 2, if kind == 0 { 180.0 } else { 0.0 }, Some(1), Mode::Diff, false, cfg, None, None)
}

/// Lunar New Month (SS 14.12-13): the last (next) Full Moon (Suklanta), New Moon (Amanta), or the Sun's entry into a
/// sign (Solar).
pub fn lunar_month(jd: f64, backward: bool, definition: i64, cfg: &Config) -> Result<f64> {
    let kind = definition.div_euclid(2);
    if kind == 2 {
        return solar_month(jd, backward, definition & 1 != 0, cfg);
    }
    longitude_event(jd, 2, if kind == 0 { 180.0 } else { 0.0 }, Some(1), Mode::Diff, backward, cfg, None, None)
}

/// New Lunar Day (SS 2.66): the start (next start) of a tithi, Moon - Sun at a multiple of 12 degrees.
pub fn lunar_day(jd: f64, backward: bool, cfg: &Config) -> Result<f64> {
    let (sun, moon) = {
        let mut s = swisseph::lock();
        let pos = crate::ephemeris::planet_positions_with(&mut s, jd, cfg, None, false)?;
        let lon = |n: &str| pos.iter().find(|(m, _)| *m == n).map_or(0.0, |(_, p)| p.lon);
        (lon("Sun"), lon("Moon"))
    };
    let i = py::floordiv(py::rem(moon - sun, 360.0), 12.0) as i64;
    let target = py::rem((if backward { i } else { i + 1 }) as f64 * 12.0, 360.0);
    longitude_event(jd, 2, target, Some(1), Mode::Diff, backward, cfg, None, None)
}

/// Fortnight Chart: the nearer New or Full Moon in the search direction.
pub fn fortnight(jd: f64, backward: bool, cfg: &Config) -> Result<f64> {
    Ok(half_cycle_period(jd, 2, 0.0, Some(1), Mode::Diff, backward, cfg, None)?.0)
}
