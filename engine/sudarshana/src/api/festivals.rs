//! Festivals and observances of a Gregorian year at a place, per regional calendar (server/festivals.py,
//! data/festivals.json): GET /api/festivals/calendars, POST /api/festivals.
//!
//! Lunar festivals take the tithi that covers a part of the day (Dharmasindhu's kalas: sunrise, Arunodaya, Purvahna,
//! Madhyahna, Aparahna, Pradosha, Nishitha, moonrise); solar ones the Sun's sign by the region's rule for the day a solar
//! month begins, and the Moon's nakshatra. Ekadasis follow the Smarta rule (the tithi at sunrise) or the Vaishnava one
//! (at Arunodaya), with the parana after Hari Vasara. Also the Pitru Paksha shraddhas, the Sankrantis and the eclipses
//! seen from the place.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{json, Map, Value};
use swisseph as swe;

use super::{body, ctx, found, Request};
use crate::ephemeris::{calc, next_eclipse, sunrise_sunset, Birth, Config};
use crate::error::{Error, Result};
use crate::panchanga::{NAKSHATRA_NAMES, TITHI_NAMES};
use crate::py;
use crate::pydt::DateTime;
use crate::search::{self as S, Lon};

const MIN: f64 = 1.0 / 1440.0;
/// 4 ghatis before sunrise
const ARUNODAYA: f64 = 96.0 * MIN;
const GHATI: f64 = 24.0 * MIN;
const INSTANTS: [&str; 3] = ["sunrise", "arunodaya", "moonrise"];
const US_PER_DAY: i128 = 86_400_000_000;
const LUNAR_MONTHS: [&str; 12] = ["Chaitra", "Vaishakha", "Jyeshtha", "Ashadha", "Shravana", "Bhadrapada", "Ashwina", "Kartika", "Margashirsha",
                                  "Pausha", "Magha", "Phalguna"];
const RASI_NAMES_SA: [&str; 12] = ["Mesha", "Vrishabha", "Mithuna", "Karka", "Simha", "Kanya", "Tula", "Vrischika", "Dhanus", "Makara", "Kumbha",
                                   "Meena"];
/// date.weekday()'s names
const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const GROUPS: [&str; 7] = ["Festivals", "Ekadasi", "Jayanti", "Pitru Paksha", "Vratas", "Sankranti", "Grahana"];

fn kala_name(k: &str) -> &'static str {
    match k {
        "sunrise" => "Sunrise",
        "arunodaya" | "dawn" => "Arunodaya",
        "moonrise" => "Moonrise",
        "purvahna" => "Purvahna",
        "madhyahna" => "Madhyahna",
        "aparahna" => "Aparahna",
        "pradosha" => "Pradosha",
        _ => "Nishitha",
    }
}

fn kala_text(k: &str) -> Result<&'static str> {
    Ok(match k {
        "sunrise" => "at sunrise",
        "arunodaya" => "at Arunodaya, 96 minutes (4 ghatis) before sunrise",
        "moonrise" => "at moonrise",
        "dawn" => "in Arunodaya, the 96 minutes before sunrise",
        "purvahna" => "in Purvahna, the first half of the day",
        "madhyahna" => "at Madhyahna, the middle fifth of the day",
        "aparahna" => "in Aparahna, the fourth fifth of the day",
        "pradosha" => "at Pradosha, the first fifth of the night",
        "nishitha" => "at Nishitha, the middle (8th of 15) muhurta of the night",
        _ => return Err(key_error(k)),
    })
}

fn prefer_text(p: &str) -> Result<&'static str> {
    Ok(match p {
        "first" => "; on two days, the first",
        "second" => "; on two days, the second",
        "more" => "; on two days, the one it covers longer",
        _ => return Err(key_error(p)),
    })
}

fn sankranti_text(rule: &str) -> Result<&'static str> {
    Ok(match rule {
        "sunrise" => "on the day (sunrise to sunrise) of the Sun's entry",
        "sunset" => "on the day of the Sun's entry if it is before sunset, else the next day",
        "aparahna" => "on the day of the Sun's entry if it is in the first three fifths of the daytime, else the next day",
        "midnight" => "the day after the Sun's entry, or two days after if it falls past midnight",
        _ => return Err(key_error(rule)),
    })
}

fn offset_text(off: i64) -> &'static str {
    match off {
        -1 => "The day before: ",
        1 => "The day after: ",
        2 => "Two days after: ",
        _ => "",
    }
}

/// The Ekadasi rule: (kala, prefer, fallback).
fn ekadasi(rule: &str) -> Result<(&'static str, &'static str, &'static str)> {
    match rule {
        "smarta" => Ok(("sunrise", "first", "before")),
        "vaishnava" => Ok(("arunodaya", "second", "after")),
        _ => Err(key_error(rule)),
    }
}

fn ekadasi_text(rule: &str) -> Result<&'static str> {
    Ok(match rule {
        "smarta" => "Smarta rule: the Ekadasi at sunrise; when it holds two sunrises, the first",
        "vaishnava" => "Vaishnava rule: the Ekadasi at Arunodaya, 96 minutes before sunrise, so a Dashami touching Arunodaya moves the fast to the \
                        next day; when it holds two Arunodayas, the second",
        _ => return Err(key_error(rule)),
    })
}

fn ekadasi_note(rule: &str) -> Result<&'static str> {
    Ok(match rule {
        "smarta" => "Ekadasi is the 11th tithi of a paksha: the stretch while the Moon moves from 120 to 132 degrees ahead of the Sun (300 to 312 in \
                     Krishna paksha). A tithi keeps its own clock, about 19 to 26 hours, so it starts and ends at any hour and is the same moment \
                     everywhere; only the day it is kept depends on the place's sunrise. The tithi in force at sunrise names the whole day, so the fast \
                     is kept on the day whose sunrise falls in the Ekadasi. A long one that holds two sunrises is kept on the first; a short one that \
                     begins after one sunrise and ends before the next (a kshaya tithi) is kept on the day it begins. The fast is broken (parana) the \
                     next morning in the Dwadashi, once Hari Vasara, its first quarter, is over.",
        "vaishnava" => "Ekadasi is the 11th tithi of a paksha: the stretch while the Moon moves from 120 to 132 degrees ahead of the Sun (300 to 312 in \
                        Krishna paksha). A tithi keeps its own clock, about 19 to 26 hours, so it starts and ends at any hour. Vaishnavas keep only a pure \
                        Ekadasi: Dashami must be over by Arunodaya, the dawn 96 minutes (4 ghatis) before sunrise. If Dashami still runs at Arunodaya \
                        the Ekadasi is touched (viddha) and the fast moves to the next day; one that holds two Arunodayas is kept on the second. The \
                        fast is broken (parana) the next morning in the Dwadashi, once Hari Vasara, its first quarter, is over.",
        _ => return Err(key_error(rule)),
    })
}

const PITRU: [&str; 16] = ["Purnima Shraddha", "Pratipada Shraddha", "Dwitiya Shraddha", "Tritiya Shraddha", "Chaturthi Shraddha", "Panchami Shraddha",
                           "Shashthi Shraddha", "Saptami Shraddha", "Ashtami Shraddha", "Navami Shraddha", "Dashami Shraddha", "Ekadashi Shraddha",
                           "Dwadashi Shraddha", "Trayodashi Shraddha", "Chaturdashi Shraddha", "Mahalaya Amavasya"];

fn key_error(k: &str) -> Error {
    Error::Internal(format!("KeyError: {}", py::repr_str(k)))
}

fn index_error() -> Error {
    Error::Internal("IndexError: list index out of range".into())
}

/// data/festivals.json, read once a process as the Python's lru_cache does.
fn data() -> Result<&'static Value> {
    static D: OnceLock<Value> = OnceLock::new();
    if let Some(d) = D.get() {
        return Ok(d);
    }
    let path = std::path::Path::new(&crate::paths::get().data).join("festivals.json");
    let text = std::fs::read_to_string(&path).map_err(|e| Error::Unavailable(format!("{}: {e}", path.display())))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| Error::Internal(format!("festivals.json: {e}")))?;
    Ok(D.get_or_init(|| v))
}

fn calendars_of() -> Result<Vec<Value>> {
    Ok(data()?["calendars"].as_array().cloned().unwrap_or_default())
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// rule.get(k, default) for a string.
fn get_str<'a>(v: &'a Value, k: &str, default: &'a str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or(default)
}

/// A truth test of cal.get(k).
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(x)) => !x.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// 0..29 as a tithi's name with its paksha (Purnima and Amavasya need none).
fn tithi_text(k: i64) -> String {
    let name = TITHI_NAMES[k.rem_euclid(30) as usize];
    if k == 14 || k == 29 {
        name.to_string()
    } else {
        format!("{} {name}", if k < 15 { "Shukla" } else { "Krishna" })
    }
}

/// The moment in [lo, hi] where f turns true (f(lo) false, f(hi) true).
fn bisect(f: &dyn Fn(f64) -> Result<bool>, mut lo: f64, mut hi: f64) -> Result<f64> {
    for _ in 0..36 {
        let mid = (lo + hi) / 2.0;
        if f(mid)? {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok(hi)
}

fn iso(jd: f64, tz: f64) -> String {
    let (mut y, mut m, mut d, h) = crate::ephemeris::jd_to_calendar(jd + tz / 24.0, true);
    let mut sec = (h * 3600.0).round_ties_even() as i64;
    if sec >= 86400 {
        sec -= 86400;
        (y, m, d, _) = crate::ephemeris::jd_to_calendar(jd + tz / 24.0 + 1.0, true);
    }
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", sec / 3600, sec % 3600 / 60, sec % 60)
}

fn date_iso(d: &DateTime) -> String {
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
}

/// date.weekday(): Monday 0.
fn weekday(d: &DateTime) -> i64 {
    (d.toordinal() + 6).rem_euclid(7)
}

/// A lunation: its new moons, the Amanta month (0 = Chaitra) and whether it is Adhika.
type Lunation = (f64, f64, i64, bool);

/// The year (with margins either side) at one place: sunrises, new moons, tithis, sankrantis and nakshatras.
struct Sky<'a> {
    place: &'a Birth,
    cfg: &'a Config,
    year: i64,
    dates: Vec<DateTime>,
    rise: Vec<f64>,
    set: Vec<f64>,
    moonrises: RefCell<HashMap<usize, Option<f64>>>,
    tithis: RefCell<HashMap<(u64, i64), (f64, f64)>>,
    lunations: Vec<Lunation>,
    sankrantis: Vec<(i64, f64)>,
    naks: Vec<(i64, f64, f64)>,
    starts: RefCell<HashMap<String, Vec<(i64, i64)>>>,
}

/// The Moon less the Sun, tropical (it needs no ayanamsa): two direct calls of the chosen ephemeris.
fn elong(cfg: &Config, t: f64) -> Result<f64> {
    let mut s = swe::lock();
    let m = calc(&mut s, cfg, t, swe::MOON, swe::ephe_flag(t), None)?[0];
    let su = calc(&mut s, cfg, t, swe::SUN, swe::ephe_flag(t), None)?[0];
    Ok(py::rem(m - su, 360.0))
}

impl<'a> Sky<'a> {
    fn new(place: &'a Birth, cfg: &'a Config, year: i64) -> Result<Sky<'a>> {
        let sun: Lon = S::body_longitude(1, cfg, None)?;
        let moon: Lon = S::body_longitude(2, cfg, None)?;
        let first = DateTime::date(year - 1, 11, 1)?;
        let last = DateTime::date(year + 1, 3, 1)?;
        let n = (last.toordinal() - first.toordinal()).max(0);
        let dates: Vec<DateTime> = (0..n).map(|i| first.plus(US_PER_DAY * i128::from(i))).collect::<Result<_>>()?;
        let (mut rise, mut set) = (Vec::with_capacity(dates.len()), Vec::with_capacity(dates.len()));
        for d in &dates {
            let b = Birth { year: d.year as i32, month: d.month as i32, day: d.day as i32, ..place.clone() };
            let r = sunrise_sunset(&mut swe::lock(), &b, cfg)?;
            rise.push(r.sunrise_jd);
            set.push(r.sunset_jd);
        }
        let r0 = *rise.first().ok_or_else(index_error)?;
        let r_last = *rise.last().ok_or_else(index_error)?;
        // new moons, then the lunations between them: Amanta month by the Sun's sign at the two ends, Adhika with no Sankranti
        let (mut t, mut prev, mut nms) = (r0, elong(cfg, r0)?, Vec::new());
        while t < r_last {
            let cur = elong(cfg, t + 1.0)?;
            if prev > 300.0 && cur < 60.0 {
                nms.push(bisect(&|x| Ok(elong(cfg, x)? < 180.0), t, t + 1.0)?);
            }
            t += 1.0;
            prev = cur;
        }
        let sign = |x: f64| -> Result<i64> { Ok((py::floordiv(sun.at(x)?, 30.0) as i64).rem_euclid(12)) };
        let mut lunations = Vec::new();
        for w in nms.windows(2) {
            let (a, b) = (w[0], w[1]);
            let sa = sign(a)?;
            lunations.push((a, b, (sa + 1).rem_euclid(12), sa == sign(b)?));
        }
        // the Sun's entries into the signs
        let mut sankrantis = Vec::new();
        let (mut t, mut s0) = (r0, sign(r0)?);
        while t < r_last {
            let s2 = sign(t + 1.0)?;
            if s2 != s0 {
                sankrantis.push((s2, bisect(&|x| Ok(sign(x)? == s2), t, t + 1.0)?));
            }
            t += 1.0;
            s0 = s2;
        }
        // the Moon's nakshatras as (index, start, end)
        let nak = |x: f64| -> Result<i64> { Ok((py::floordiv(moon.at(x)?, 360.0 / 27.0) as i64).rem_euclid(27)) };
        let (mut t, mut k, mut since, mut naks) = (r0, nak(r0)?, None::<f64>, Vec::new());
        while t < r_last {
            let k2 = nak(t + 0.25)?;
            if k2 != k {
                let edge = bisect(&|x| Ok(nak(x)? == k2), t, t + 0.25)?;
                if let Some(s) = since {
                    naks.push((k, s, edge));
                }
                since = Some(edge);
            }
            t += 0.25;
            k = k2;
        }
        Ok(Sky { place, cfg, year, dates, rise, set, moonrises: RefCell::new(HashMap::new()), tithis: RefCell::new(HashMap::new()), lunations,
                 sankrantis, naks, starts: RefCell::new(HashMap::new()) })
    }

    fn rise_at(&self, i: i64) -> Result<f64> {
        usize::try_from(i).ok().and_then(|i| self.rise.get(i)).copied().ok_or_else(index_error)
    }

    /// A date by index, a negative one from the end as Python's list does.
    fn date(&self, i: i64) -> Result<&DateTime> {
        let n = self.dates.len() as i64;
        let j = if i < 0 { i + n } else { i };
        usize::try_from(j).ok().and_then(|j| self.dates.get(j)).ok_or_else(index_error)
    }

    /// The index of the day (sunrise to sunrise) holding `jd`.
    fn day_of(&self, jd: f64) -> i64 {
        (self.rise.partition_point(|&r| r <= jd) as i64 - 1).max(0)
    }

    /// The first moonrise after midday of day `i`.
    fn moonrise(&self, i: i64) -> Result<Option<f64>> {
        let iu = usize::try_from(i).map_err(|_| index_error())?;
        if let Some(m) = self.moonrises.borrow().get(&iu) {
            return Ok(*m);
        }
        let (r, st) = (self.rise_at(i)?, *self.set.get(iu).ok_or_else(index_error)?);
        let p = self.place;
        let (ret, tret) = swe::lock().rise_trans((r + st) / 2.0, swe::MOON, None, swe::CALC_RISE, [p.longitude_east, p.latitude, p.altitude_m],
                                                 p.pressure_hpa, p.temperature_c, swe::ephe_flag(r))?;
        let m = if ret == 0 { Some(tret[0]) } else { None };
        self.moonrises.borrow_mut().insert(iu, m);
        Ok(m)
    }

    /// The (from, to) of part `k` of day `i`; an instant has from == to (a moonrise may be none).
    fn kala(&self, i: i64, k: &str) -> Result<(Option<f64>, Option<f64>)> {
        let (r, r2) = (self.rise_at(i)?, self.rise_at(i + 1)?);
        let st = self.set[i as usize];
        let (d, n) = (st - r, r2 - st);
        let both = |a: f64, b: f64| (Some(a), Some(b));
        Ok(match k {
            "moonrise" => {
                let m = self.moonrise(i)?;
                (m, m)
            }
            "sunrise" => both(r, r),
            "arunodaya" => both(r - ARUNODAYA, r - ARUNODAYA),
            "dawn" => both(r - ARUNODAYA, r),
            "purvahna" => both(r, r + d / 2.0),
            "madhyahna" => both(r + 0.4 * d, r + 0.6 * d),
            "aparahna" => both(r + 0.6 * d, r + 0.8 * d),
            "pradosha" => both(st, st + n / 5.0),
            "nishitha" => both(st + 7.0 * n / 15.0, st + 8.0 * n / 15.0),
            _ => return Err(key_error(k)),
        })
    }

    /// The day on which a span (a tithi or nakshatra) covers `kala`. On two days: `prefer`; a cover of under a ghati
    /// yields to a longer one. On neither: the day it begins in, or with `after` the next day whose kala follows its start.
    fn pick(&self, ts: f64, te: f64, kala: &str, prefer: &str, fallback: &str) -> Result<i64> {
        let n = self.rise.len() as i64;
        let (lo, hi) = ((self.day_of(ts) - 1).max(0), (self.day_of(te) + 1).min(n - 2));
        let instant = INSTANTS.contains(&kala);
        let mut cands: Vec<(f64, i64)> = Vec::new();
        for i in lo..=hi {
            let (a, b) = self.kala(i, kala)?;
            let Some(a) = a else { continue };
            let b = b.unwrap_or(a);
            let cover = if instant {
                if ts <= a && a < te { 1.0 } else { 0.0 }
            } else {
                (if te < b { te } else { b }) - (if ts > a { ts } else { a })
            };
            if cover > 0.0 {
                cands.push((cover, i));
            }
        }
        if cands.len() > 1 && !instant && cands.iter().any(|c| c.0 >= GHATI) {
            cands.retain(|c| c.0 >= GHATI);
        }
        if cands.is_empty() {
            if fallback == "after" {
                // none (no moonrise for days near the poles): the day it begins in
                for i in lo..(hi + 2).min(n - 1) {
                    if self.kala(i, kala)?.0.unwrap_or(0.0) > ts {
                        return Ok(i);
                    }
                }
            }
            return Ok(self.day_of(ts));
        }
        Ok(match prefer {
            "first" => cands[0].1,
            "second" => cands[cands.len() - 1].1,
            _ => {
                // the longest cover; of equal ones the earlier day
                let mut best = cands[0];
                for &c in &cands[1..] {
                    if c.0 > best.0 || (c.0 == best.0 && c.1 < best.1) {
                        best = c;
                    }
                }
                best.1
            }
        })
    }

    /// (start, end) of tithi `k` (0..29) in a lunation.
    fn tithi(&self, lun: &Lunation, k: i64) -> Result<(f64, f64)> {
        let (a, b) = (lun.0, lun.1);
        if let Some(t) = self.tithis.borrow().get(&(a.to_bits(), k)) {
            return Ok(*t);
        }
        let f = |g: f64| bisect(&|x| Ok(elong(self.cfg, x)? >= g), a, b);
        let t = (if k == 0 { a } else { f(12.0 * k as f64)? }, if k == 29 { b } else { f(12.0 * (k + 1) as f64)? });
        self.tithis.borrow_mut().insert((a.to_bits(), k), t);
        Ok(t)
    }

    /// [(sign, first day)] of the solar months by a region's rule.
    fn month_starts(&self, rule: &str) -> Result<Vec<(i64, i64)>> {
        if let Some(v) = self.starts.borrow().get(rule) {
            return Ok(v.clone());
        }
        let mut out = Vec::new();
        for &(sign, t) in &self.sankrantis {
            let mut i = self.day_of(t);
            let (r, st, r2) = (self.rise_at(i)?, self.set[i as usize], self.rise_at(i + 1)?);
            match rule {
                "sunrise" => {}
                "sunset" => i += i64::from(t >= st),
                "aparahna" => i += i64::from(t >= r + 0.6 * (st - r)),
                _ => i += if t < (st + r2) / 2.0 { 1 } else { 2 }, // midnight: the middle of the night
            }
            out.push((sign, i));
        }
        self.starts.borrow_mut().insert(rule.to_string(), out.clone());
        Ok(out)
    }

    /// (sign, first day) of the solar month day `i` is in.
    fn solar(&self, rule: &str, i: i64) -> Result<Option<(i64, i64)>> {
        let starts = self.month_starts(rule)?;
        let j = starts.partition_point(|&(_, d)| d <= i) as i64 - 1;
        Ok(if j >= 0 { Some(starts[j as usize]) } else { None })
    }

    /// The month of day `i` (at its sunrise) as `cal` names it: Purnimanta, Amanta or the Sun's sign.
    fn masa(&self, i: i64, cal: &Value) -> Result<Map<String, Value>> {
        let mut out = Map::new();
        if s(cal, "months") == "solar" {
            let (sign, _) = self.solar(s(cal, "sankranti"), i)?.ok_or_else(|| Error::Internal("TypeError: no solar month".into()))?;
            out.insert("masa".into(), json!(RASI_NAMES_SA[sign as usize]));
            return Ok(out);
        }
        let r = self.rise_at(i)?;
        let lun = self.lunations.iter().find(|l| l.0 <= r && r < l.1).ok_or_else(|| Error::Internal("StopIteration".into()))?;
        let k = py::floordiv(elong(self.cfg, r)?, 12.0) as i64;
        out.insert("masa".into(), json!(month_name(cal, lun.2, k)));
        if lun.3 {
            out.insert("adhika".into(), json!(true));
        }
        Ok(out)
    }

    fn iso(&self, jd: f64) -> String {
        iso(jd, self.place.tz_east_hours)
    }
}

fn sign_index(name: &str) -> Result<i64> {
    RASI_NAMES_SA.iter().position(|x| *x == name).map(|i| i as i64).ok_or_else(|| Error::Internal(format!("ValueError: {} is not in list", py::repr_str(name))))
}

fn solar_name(cal: &Value, sign: i64) -> String {
    if truthy(cal.get("solar_names")) {
        format!("{} ({})", cal["solar_names"][sign as usize].as_str().unwrap_or(""), RASI_NAMES_SA[sign as usize])
    } else {
        format!("the solar month {}", RASI_NAMES_SA[sign as usize])
    }
}

/// Amanta month `m` as the calendar names it for tithi `k`: Purnimanta moves the dark half to the next month.
fn month_name(cal: &Value, m: i64, k: i64) -> &'static str {
    if s(cal, "months") == "purnimanta" && k >= 15 {
        LUNAR_MONTHS[(m + 1).rem_euclid(12) as usize]
    } else {
        LUNAR_MONTHS[m.rem_euclid(12) as usize]
    }
}

fn lower_first(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// A rule's tithis (1..30): one or a list.
fn tithis_of(rule: &Value) -> Vec<i64> {
    match &rule["tithi"] {
        Value::Array(a) => a.iter().filter_map(Value::as_i64).collect(),
        v => v.as_i64().into_iter().collect(),
    }
}

/// The rule in words, with the calendar's month names.
fn criteria(rule: &Value, cal: &Value) -> Result<String> {
    if let Some(inner) = rule.get("before") {
        let inner = criteria(inner, cal)?;
        return Ok(format!("The {} before {}", s(rule, "weekday"), lower_first(&inner)));
    }
    let kala = get_str(rule, "kala", "sunrise");
    let pre = offset_text(rule.get("offset").and_then(Value::as_i64).unwrap_or(0));
    let text = if let Some(sk) = rule.get("sankranti") {
        let sign = sign_index(sk.as_str().unwrap_or(""))?;
        let mut text = format!("The Sun enters {}, {}", RASI_NAMES_SA[sign as usize], sankranti_text(get_str(rule, "by", s(cal, "sankranti")))?);
        if truthy(cal.get("solar_names")) {
            text = format!("{} 1: {}", cal["solar_names"][sign as usize].as_str().unwrap_or(""), lower_first(&text));
        }
        text
    } else if let Some(day) = rule.get("day") {
        format!("Day {} of {}", day.as_i64().unwrap_or(0), solar_name(cal, sign_index(s(rule, "sun"))?))
    } else if let Some(nak) = rule.get("nak") {
        format!("{} nakshatra {} in {}; if it comes twice, the second", nak.as_str().unwrap_or(""), kala_text(kala)?, solar_name(cal, sign_index(s(rule, "sun"))?))
    } else {
        let ks = tithis_of(rule);
        let names = ks.iter().map(|k| tithi_text(k - 1)).collect::<Vec<_>>().join(" and ");
        let how = if kala == "ekadasi" {
            format!(". {}", ekadasi_text(s(cal, "ekadasi"))?)
        } else {
            format!(", {}{}", kala_text(kala)?, prefer_text(get_str(rule, "prefer", "more"))?)
        };
        if let Some(month) = rule.get("month") {
            let m = LUNAR_MONTHS.iter().position(|x| Some(*x) == month.as_str()).ok_or_else(|| Error::Internal("ValueError: not a month".into()))?;
            format!("{} {names}{how}", month_name(cal, m as i64, ks.first().copied().ok_or_else(index_error)? - 1))
        } else if rule.get("sun").is_some() {
            format!("{names} in {}{how}", solar_name(cal, sign_index(s(rule, "sun"))?))
        } else {
            format!("{names} of every month{how}")
        }
    };
    Ok(if pre.is_empty() { text } else { format!("{pre}{}", lower_first(&text)) })
}

/// One date of an observance: its day, what decided it (span) and when (at), and anything more (the parana).
#[derive(Clone)]
struct Row {
    i: i64,
    span: Option<(String, f64, f64)>,
    at: Option<(String, f64, f64)>,
    extra: Option<(String, Value)>,
}

/// [(day, span, at)] for one rule in one calendar.
fn days_of(sky: &Sky, rule: &Value, cal: &Value) -> Result<Vec<Row>> {
    let off = rule.get("offset").and_then(Value::as_i64).unwrap_or(0);
    let shift = |rows: Vec<Row>| -> Vec<Row> { rows.into_iter().map(|r| Row { i: r.i + off, ..r }).collect() };
    if let Some(before) = rule.get("before") {
        let wd = WEEKDAYS.iter().position(|w| *w == s(rule, "weekday")).ok_or_else(|| Error::Internal("ValueError: not a weekday".into()))? as i64;
        let mut out = Vec::new();
        for r in days_of(sky, before, cal)? {
            let back = (weekday(sky.date(r.i)?) - wd).rem_euclid(7);
            out.push(Row { i: r.i - if back == 0 { 7 } else { back }, span: r.span, at: None, extra: None });
        }
        return Ok(out);
    }
    if let Some(sk) = rule.get("sankranti") {
        let sign = sign_index(sk.as_str().unwrap_or(""))?;
        let starts = sky.month_starts(get_str(rule, "by", s(cal, "sankranti")))?;
        let rows = starts.iter().zip(&sky.sankrantis).filter(|((sg, _), _)| *sg == sign)
            .map(|(&(sg, i), &(_, t))| Row { i, span: None, at: Some((format!("Sun enters {}", RASI_NAMES_SA[sg as usize]), t, t)), extra: None }).collect();
        return Ok(shift(rows));
    }
    if let Some(day) = rule.get("day") {
        let sign = sign_index(s(rule, "sun"))?;
        let day = day.as_i64().unwrap_or(0);
        let rows = sky.month_starts(s(cal, "sankranti"))?.into_iter().filter(|&(sg, _)| sg == sign)
            .map(|(_, i)| Row { i: i + day - 1, span: None, at: None, extra: None }).collect();
        return Ok(shift(rows));
    }
    let (mut kala, mut prefer, mut fallback) = (get_str(rule, "kala", "sunrise"), get_str(rule, "prefer", "more"), get_str(rule, "fallback", "before"));
    if kala == "ekadasi" {
        (kala, prefer, fallback) = ekadasi(s(cal, "ekadasi"))?;
    }
    let at = |i: i64| -> Result<Option<(String, f64, f64)>> {
        let (a, b) = sky.kala(i, kala)?;
        Ok(a.map(|a| (kala_name(kala).to_string(), a, b.unwrap_or(a))))
    };
    if let Some(nak) = rule.get("nak") {
        let name = nak.as_str().unwrap_or("");
        let n = NAKSHATRA_NAMES.iter().position(|x| *x == name).ok_or_else(|| Error::Internal("ValueError: not a nakshatra".into()))? as i64;
        let sign = sign_index(s(rule, "sun"))?;
        // a second occurrence in the month replaces the first (a dict keyed by the month's first day)
        let mut best: Vec<(i64, Row)> = Vec::new();
        for &(k, a, b) in &sky.naks {
            if k == n {
                let i = sky.pick(a, b, kala, "first", "before")?;
                if let Some((sg, start)) = sky.solar(s(cal, "sankranti"), i)? {
                    if sg == sign {
                        let row = Row { i, span: Some((name.to_string(), a, b)), at: at(i)?, extra: None };
                        match best.iter_mut().find(|x| x.0 == start) {
                            Some(x) => x.1 = row,
                            None => best.push((start, row)),
                        }
                    }
                }
            }
        }
        return Ok(shift(best.into_iter().map(|x| x.1).collect()));
    }
    let mut out = Vec::new();
    let mut seen: Vec<i64> = Vec::new();
    let month = rule.get("month").map(|m| m.as_str().unwrap_or(""));
    for lun in &sky.lunations {
        if let Some(m) = month {
            if lun.3 || LUNAR_MONTHS[lun.2 as usize] != m {
                continue;
            }
        }
        for k in tithis_of(rule) {
            let (ts, te) = sky.tithi(lun, k - 1)?;
            let mut i = sky.pick(ts, te, kala, prefer, fallback)?;
            if let Some(n) = rule.get("udaya_ghatis") {
                // Dharmasindhu: a tithi that outlasts a sunrise by n ghatis is kept that day
                let n = n.as_f64().unwrap_or(0.0);
                for j in [i + 1, i] {
                    let r = sky.rise_at(j)?;
                    if ts <= r && r <= te - n * GHATI {
                        i = j;
                        break;
                    }
                }
            }
            if let Some(sun) = rule.get("sun") {
                let sign = sign_index(sun.as_str().unwrap_or(""))?;
                match sky.solar(s(cal, "sankranti"), i)? {
                    Some((sg, start)) if sg == sign && !seen.contains(&start) => seen.push(start),
                    Some((sg, _)) if sg != sign => continue,
                    Some(_) => continue,
                    None => continue,
                }
            }
            let extra = if rule.get("kala").and_then(Value::as_str) == Some("ekadasi") { Some(("parana".to_string(), parana(sky, lun, k - 1, i)?)) } else { None };
            out.push(Row { i, span: Some((tithi_text(k - 1), ts, te)), at: at(i)?, extra });
        }
    }
    Ok(shift(out))
}

/// The time to break an Ekadasi fast kept on day `i`: the next morning after Hari Vasara (the first quarter of the
/// Dwadashi), within the Dwadashi and the first fifth of the day; failing that after Madhyahna (the Python's shortcut:
/// Drikpanchang's finer cases are not modelled).
fn parana(sky: &Sky, lun: &Lunation, k: i64, i: i64) -> Result<Value> {
    let p = i + 1;
    let (r, st) = (sky.rise_at(p)?, sky.set[p as usize]);
    let (ds, de) = sky.tithi(lun, k + 1)?;
    let quarter = ds + (de - ds) / 4.0;
    let mut a = if de > r { if quarter > r { quarter } else { r } } else { r };
    let pratah = r + (st - r) / 5.0;
    let b;
    if a < pratah {
        b = if de > a { if pratah < de { pratah } else { de } } else { pratah };
    } else {
        let madhya = r + 0.6 * (st - r);
        a = if madhya > a { madhya } else { a };
        b = if de > a { if st < de { st } else { de } } else { st };
    }
    Ok(json!({"from": sky.iso(a), "to": sky.iso(b), "hari_vasara_end": sky.iso(quarter)}))
}

fn entry(sky: &Sky, r: &Row) -> Result<Map<String, Value>> {
    let mut out = Map::new();
    out.insert("date".into(), json!(date_iso(sky.date(r.i)?)));
    if let Some((k, v)) = &r.extra {
        out.insert(k.clone(), v.clone());
    }
    if let Some((label, a, b)) = &r.span {
        out.insert("span".into(), json!({"label": label, "from": sky.iso(*a), "to": sky.iso(*b)}));
    }
    if let Some((label, a, b)) = &r.at {
        out.insert("at".into(), json!({"label": label, "from": sky.iso(*a), "to": sky.iso(*b)}));
    }
    Ok(out)
}

fn item(id: String, key: String, name: String, group: &str, criteria: String, note: Value, dates: Vec<Map<String, Value>>) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("id".into(), json!(id));
    m.insert("key".into(), json!(key));
    m.insert("name".into(), json!(name));
    m.insert("group".into(), json!(group));
    m.insert("criteria".into(), json!(criteria));
    m.insert("note".into(), note);
    m.insert("dates".into(), Value::Array(dates.into_iter().map(Value::Object).collect()));
    m
}

/// Every observance of `cal` in the year: [{id, key, name, group, criteria, note, dates}].
fn calendar(sky: &Sky, cal: &Value) -> Result<Vec<Map<String, Value>>> {
    let d = data()?;
    let cid = s(cal, "id");
    let festivals: Vec<&Value> = d["festivals"].as_array().into_iter().flatten()
        .filter(|f| f["in"].as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(cid)))).collect();
    let mut items: Vec<Map<String, Value>> = Vec::new();
    for f in &festivals {
        let name = f.get("names").and_then(|n| n.get(cid)).cloned().unwrap_or_else(|| f["name"].clone());
        let mut dates = Vec::new();
        for r in days_of(sky, &f["rule"], cal)? {
            dates.push(entry(sky, &r)?);
        }
        let mut m = Map::new();
        m.insert("id".into(), f["id"].clone());
        m.insert("key".into(), f.get("key").cloned().unwrap_or_else(|| f["id"].clone()));
        m.insert("name".into(), name);
        m.insert("group".into(), f["group"].clone());
        m.insert("criteria".into(), json!(criteria(&f["rule"], cal)?));
        m.insert("note".into(), f.get("note").cloned().unwrap_or(Value::Null));
        m.insert("dates".into(), Value::Array(dates.into_iter().map(Value::Object).collect()));
        items.push(m);
    }
    // a Sankranti that a festival already stands for is not listed again
    let mut taken: Vec<String> = Vec::new();
    for (f, x) in festivals.iter().zip(&items) {
        let rule = &f["rule"];
        if rule.get("sankranti").is_some() && !truthy(rule.get("offset")) {
            for e in x["dates"].as_array().into_iter().flatten() {
                taken.push(s(e, "date").to_string());
            }
        }
    }
    // the Ekadasis, by name; an Adhika month's are Padmini and Parama
    let ek = s(cal, "ekadasi");
    let (kala, prefer, fallback) = ekadasi(ek)?;
    let mut eka: Vec<Map<String, Value>> = Vec::new();
    for lun in &sky.lunations {
        for (p, k) in [(0usize, 10i64), (1, 25)] {
            let names = &d["ekadasi_names"][if lun.3 { "adhika" } else { LUNAR_MONTHS[lun.2 as usize] }];
            let name = format!("{} Ekadasi", names[p].as_str().unwrap_or(""));
            let (ts, te) = sky.tithi(lun, k)?;
            let i = sky.pick(ts, te, kala, prefer, fallback)?;
            let month = if lun.3 { format!("Adhika {}", LUNAR_MONTHS[lun.2 as usize]) } else { month_name(cal, lun.2, k).to_string() };
            let (a, b) = sky.kala(i, kala)?;
            let at = a.map(|a| (kala_name(kala).to_string(), a, b.unwrap_or(a)));
            let row = Row { i, span: Some((tithi_text(k), ts, te)), at, extra: Some(("parana".into(), parana(sky, lun, k, i)?)) };
            let e = entry(sky, &row)?;
            match eka.iter_mut().find(|x| x["name"].as_str() == Some(name.as_str())) {
                Some(x) => x["dates"].as_array_mut().expect("dates").push(Value::Object(e)),
                None => {
                    let id = format!("ekadasi-{}", name.split_whitespace().next().unwrap_or("").to_lowercase());
                    eka.push(item(id.clone(), id, name.clone(), "Ekadasi", format!("{month} {}. {}", tithi_text(k), ekadasi_text(ek)?),
                                  json!(ekadasi_note(ek)?), vec![e]));
                }
            }
        }
    }
    items.extend(eka);
    // Pitru Paksha: the shraddha of each tithi in the Aparahna, Bhadrapada Purnima to the Amavasya (Amanta)
    for lun in &sky.lunations {
        if LUNAR_MONTHS[lun.2 as usize] == "Bhadrapada" && !lun.3 {
            for (n, k) in (14..30).enumerate() {
                let (ts, te) = sky.tithi(lun, k)?;
                let i = sky.pick(ts, te, "aparahna", "more", "before")?;
                let (a, b) = sky.kala(i, "aparahna")?;
                let row = Row { i, span: Some((tithi_text(k), ts, te)), at: a.map(|a| ("Aparahna".to_string(), a, b.unwrap_or(a))), extra: None };
                let name = if k == 29 && cid == "north" { "Sarva Pitru Amavasya" } else { PITRU[n] };
                let note = if k < 29 { "Shraddha for those who passed away on this tithi." } else { "Shraddha for all ancestors, and for those whose tithi is not known." };
                items.push(item(format!("pitru-{n}"), format!("pitru-{n}"), name.into(), "Pitru Paksha",
                                format!("{} {}, {}", month_name(cal, lun.2, k), tithi_text(k), kala_text("aparahna")?), json!(note), vec![entry(sky, &row)?]));
            }
        }
    }
    // the Sankrantis
    let sk = s(cal, "sankranti");
    for (&(sign, i), &(_, t)) in sky.month_starts(sk)?.iter().zip(&sky.sankrantis) {
        if taken.contains(&date_iso(sky.date(i)?)) {
            continue;
        }
        let name = if truthy(cal.get("solar_names")) {
            format!("{} begins", cal["solar_names"][sign as usize].as_str().unwrap_or(""))
        } else {
            format!("{} Sankranti", RASI_NAMES_SA[sign as usize])
        };
        let row = Row { i, span: None, at: Some((format!("Sun enters {}", RASI_NAMES_SA[sign as usize]), t, t)), extra: None };
        items.push(item(format!("sankranti-{sign}"), format!("sankranti-{sign}"), name, "Sankranti",
                        format!("The Sun enters {}, {}", RASI_NAMES_SA[sign as usize], sankranti_text(sk)?), Value::Null, vec![entry(sky, &row)?]));
    }
    items.extend(eclipses(sky)?);
    // merge rows of one id (a festival or Sankranti twice in the margins), keep the year's dates, drop the empty
    let year = sky.year.to_string();
    let mut merged: Vec<Map<String, Value>> = Vec::new();
    for x in items {
        let id = x["id"].clone();
        let keep: Vec<Value> = x["dates"].as_array().into_iter().flatten().filter(|e| s(e, "date").starts_with(&year)).cloned().collect();
        match merged.iter_mut().find(|m| m["id"] == id) {
            Some(m) => m["dates"].as_array_mut().expect("dates").extend(keep),
            None => {
                let mut m = x.clone();
                m.insert("dates".into(), Value::Array(keep));
                merged.push(m);
            }
        }
    }
    let mut out: Vec<Map<String, Value>> = merged.into_iter().filter(|x| x["dates"].as_array().is_some_and(|a| !a.is_empty())).collect();
    for x in out.iter_mut() {
        let dates = x["dates"].as_array_mut().expect("dates");
        dates.sort_by(|a, b| s(a, "date").cmp(s(b, "date")));
        for e in dates.iter_mut() {
            let day = s(e, "date").to_string();
            let i = sky.dates.iter().position(|d| date_iso(d) == day).ok_or_else(|| key_error(&day))? as i64;
            let m = sky.masa(i, cal)?;
            if let Value::Object(o) = e {
                for (k, v) in m {
                    o.insert(k, v);
                }
            }
        }
    }
    let group_of = |x: &Map<String, Value>| GROUPS.iter().position(|g| Some(*g) == x["group"].as_str()).unwrap_or(GROUPS.len());
    let first = |x: &Map<String, Value>| s(&x["dates"][0], "date").to_string();
    out.sort_by(|a, b| group_of(a).cmp(&group_of(b)).then_with(|| first(a).cmp(&first(b))));
    Ok(out)
}

/// The solar and lunar eclipses of the year seen from the place.
fn eclipses(sky: &Sky) -> Result<Vec<Map<String, Value>>> {
    let mut out = Vec::new();
    let last = *sky.rise.get(sky.rise.len().wrapping_sub(2)).ok_or_else(index_error)?;
    for kind in ["solar", "lunar"] {
        let mut t = sky.rise[0];
        loop {
            // no eclipse found: the list simply has none
            let Ok(e) = next_eclipse(t, kind, Some(sky.place), false, sky.cfg) else { break };
            if e.max_jd > last {
                break;
            }
            let day = sky.iso(e.max_jd)[..10].to_string();
            let i = sky.dates.iter().position(|d| date_iso(d) == day).ok_or_else(|| Error::Value(format!("{day} is not in list")))? as i64;
            let mut name = format!("{} {kind} eclipse", e.kind_of);
            name = name[..1].to_uppercase() + &name[1..];
            let row = Row { i, span: None, at: Some(("Eclipse".into(), e.begin_jd, e.end_jd)), extra: None };
            let id = format!("eclipse-{kind}-{day}");
            out.push(item(id.clone(), id, format!("{name} ({} Grahana)", if kind == "solar" { "Surya" } else { "Chandra" }), "Grahana",
                          format!("The {kind} eclipse seen from this place, from first contact to last."),
                          json!(format!("The Sutak (vedha) begins {} before the eclipse.", if kind == "solar" { "12 hours" } else { "9 hours" })),
                          vec![entry(sky, &row)?]));
            t = e.max_jd + 20.0;
        }
    }
    Ok(out)
}

/// Every calendar's observances of the Gregorian year at the place, and each day's tithi at sunrise and month as each
/// calendar names it (festivals.year; the Python's shortcut: the place's zone is held for the year).
fn year_of(place: &Birth, cfg: &Config, year: i64) -> Result<(Vec<(String, Vec<Map<String, Value>>)>, Vec<(String, Map<String, Value>)>)> {
    let sky = Sky::new(place, cfg, year)?;
    let year_days: Vec<i64> = sky.dates.iter().enumerate().filter(|(_, d)| d.year == year).map(|(i, _)| i as i64).collect();
    let mut tithis = Vec::with_capacity(year_days.len());
    for &i in &year_days {
        tithis.push(tithi_text(py::floordiv(elong(cfg, sky.rise_at(i)?)?, 12.0) as i64));
    }
    let cals = calendars_of()?;
    let mut items = Vec::new();
    for c in &cals {
        items.push((s(c, "id").to_string(), calendar(&sky, c)?));
    }
    let mut days = Vec::new();
    for c in &cals {
        let mut m = Map::new();
        for (n, &i) in year_days.iter().enumerate() {
            let mut d = Map::new();
            d.insert("tithi".into(), json!(tithis[n]));
            d.extend(sky.masa(i, c)?);
            m.insert(date_iso(&sky.dates[i as usize]), Value::Object(d));
        }
        days.push((s(c, "id").to_string(), m));
    }
    Ok((items, days))
}

/// festivals.view: one calendar's items, each with the same festival's dates in the other calendars.
fn view(items: &[(String, Vec<Map<String, Value>>)], cid: &str) -> Result<Vec<Value>> {
    let cals = calendars_of()?;
    let name_of = |c: &str| cals.iter().find(|x| s(x, "id") == c).map(|x| x["name"].clone()).unwrap_or(Value::Null);
    let mut out = Vec::new();
    for (c, list) in items {
        if c != cid {
            continue;
        }
        for x in list {
            let mut elsewhere = Vec::new();
            for (c2, list2) in items {
                for y in list2 {
                    if y["key"] == x["key"] && c2 != cid {
                        let dates: Vec<Value> = y["dates"].as_array().into_iter().flatten().map(|d| d["date"].clone()).collect();
                        elsewhere.push(json!({"calendar": name_of(c2), "name": y["name"], "dates": dates}));
                    }
                }
            }
            let mut m = x.clone();
            m.insert("elsewhere".into(), Value::Array(elsewhere));
            out.push(Value::Object(m));
        }
    }
    Ok(out)
}

/// GET /api/festivals/calendars
pub fn calendars(_req: &Request) -> Result<Value> {
    Ok(Value::Array(calendars_of()?.iter().map(|c| {
        let mut m = Map::new();
        for k in ["id", "name", "places", "about", "months"] {
            m.insert(k.into(), c.get(k).cloned().ok_or_else(|| key_error(k))?);
        }
        Ok(Value::Object(m))
    }).collect::<Result<_>>()?))
}

/// POST /api/festivals (FestivalsReq: a chart, whose year and place are used, and a calendar).
pub fn festivals(req: &Request) -> Result<Value> {
    let b = body(req)?;
    if b.get("name").is_some_and(|n| !n.is_string()) {
        return Err(Error::Invalid("name: a string".into()));
    }
    let cal = match b.get("calendar") {
        None => "north".to_string(),
        Some(v) => v.as_str().ok_or_else(|| Error::Invalid("calendar: a string".into()))?.to_string(),
    };
    // the year's chart: 1 January at noon, at the birth's place (service.festivals)
    let mut birth = b.get("birth").cloned().ok_or_else(|| Error::Invalid("birth: required".into()))?;
    crate::birth::parse(&birth)?;
    if let Value::Object(o) = &mut birth {
        o.insert("month".into(), json!(1));
        o.insert("day".into(), json!(1));
        o.insert("hour_local".into(), json!(12.0));
    }
    if !calendars_of()?.iter().any(|c| s(c, "id") == cal) {
        return Err(Error::Http(422, format!("No such calendar: {cal}")));
    }
    let c = super::found(ctx::raw(&birth, b.get("settings")))?;
    let year = i64::from(c.birth.year);
    // the year at a place, kept for the next calendar asked of it (service._festivals' lru_cache of 16)
    type Year = (Vec<(String, Vec<Map<String, Value>>)>, Vec<(String, Map<String, Value>)>);
    static KEPT: OnceLock<Mutex<Vec<(String, Arc<Year>)>>> = OnceLock::new();
    let kept = KEPT.get_or_init(|| Mutex::new(Vec::new()));
    let key = json!([birth, b.get("settings")]).to_string();
    let hit = {
        let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
        k.iter().position(|(x, _)| *x == key).map(|i| {
            let e = k.remove(i);
            let y = e.1.clone();
            k.push(e);
            y
        })
    };
    let all = match hit {
        Some(y) => y,
        None => {
            let y = Arc::new(found(year_of(&c.birth, &c.cfg, year))?);
            let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
            k.push((key, y.clone()));
            if k.len() > 16 {
                k.remove(0);
            }
            y
        }
    };
    let day_map = all.1.iter().find(|(id, _)| *id == cal).map(|x| x.1.clone()).ok_or_else(|| key_error(&cal))?;
    Ok(json!({"year": year, "calendar": cal, "items": view(&all.0, &cal)?, "days": day_map}))
}
