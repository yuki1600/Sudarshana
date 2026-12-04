//! The dasas (core_logic/dasa_systems; the sources of each: docs/SOURCES.md section 9, BPHS 46 for most): a builder
//! fills the lords, their years and a balance; [`periods`] dates them through a year clock ([`Clock`]); the levels below
//! the antardasas come from [`sub_periods`]. The 49 dasas of the Dasas screen and their options: [`catalogue`].

pub mod catalogue;
pub mod conditional;
mod graha;
pub mod kalachakra;
mod nakshatra;
mod rasi;
pub mod events;
pub mod transit;

use serde_json::Value;

use crate::ephemeris::{jd_to_calendar, Birth, Config};
use crate::error::Result;
use crate::jchart::JChart;
use crate::pydt::{self, DateTime};

pub use kalachakra::{kalachakra_pada, kalachakra_rule};
pub use rasi::brahma_planet;

pub const NAK: f64 = 360.0 / 27.0;
pub const PLANET_ABBR: [&str; 10] = ["Lag", "Sun", "Moon", "Mars", "Merc", "Jup", "Ven", "Sat", "Rah", "Ket"];
pub const SIGN_ABBR: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];

/// A period: its lord (a point, a sign, a nakshatra or a Kalachakra table entry, as the dasa's kind says), its dates,
/// its years and its start in dasa years from birth (what the lower levels are dated from), and the fields some dasas
/// add to label it.
#[derive(Debug, Clone, PartialEq)]
pub struct Period {
    pub lord: i64,
    pub start: DateTime,
    pub end: DateTime,
    pub years: f64,
    pub t: f64,
    pub antardasas: Option<Vec<Period>>,
    /// Tribhagi Vimsottari: the mahadasa's nakshatra
    pub nak: Option<i64>,
    /// Kalachakra: the entry's sign
    pub sign: Option<i64>,
    /// Sudarsana Chakra: the Moon's and the Sun's columns
    pub moon: Option<i64>,
    pub sun: Option<i64>,
    /// Karaka dasa: the karaka (0 AK .. 7 DK)
    pub karaka: Option<i64>,
}

impl Period {
    fn new(lord: i64, start: DateTime, end: DateTime, years: f64, t: f64) -> Period {
        Period { lord, start, end, years, t, antardasas: None, nak: None, sign: None, moon: None, sun: None, karaka: None }
    }

    /// dict(p, start=.., end=.., years=.., t=..): its own fields kept, its dates and span replaced (no antardasas: a
    /// sub-period made from a table entry has none of its own).
    fn moved(&self, start: DateTime, end: DateTime, years: f64, t: f64) -> Period {
        Period { start, end, years, t, antardasas: self.antardasas.clone(), ..self.clone() }
    }
}

/// Dasa years to dates (server/settings.py `year_mapper`; ephemeris.dasa_year_mapper's definitions): the Sun's or the
/// Moon - Sun angle's motion searched for, or fixed-length years counted from birth; fitted to an event's span.
#[derive(Debug, Clone)]
pub enum Clock {
    /// the Sun's longitude moves 360 degrees a year (sidereal, or tropical with a tropical cfg)
    Solar { birth: Birth, cfg: Config, jd0: f64, start: f64 },
    /// 360 tithis a year: the Moon - Sun angle moves 4320 degrees
    Tithi { birth: Birth, cfg: Config, jd0: f64, start: f64 },
    /// fixed-length years: birth + days x years
    Fixed { born: DateTime, days: f64 },
    /// fitted_to_span: every period scaled by k
    Scaled(Box<Clock>, f64),
}

/// The Sun's longitude as planet_positions gives it, without the ayanamsa's rate (only the speeds need it, and under a
/// star's ayanamsa it is two more of the star's positions): the year clock's searches read nothing else.
fn sun(cfg: &Config, jd: f64) -> Result<f64> {
    crate::search::longitude_func("Sun", cfg, None)?.at(jd)
}

fn elongation(cfg: &Config, jd: f64) -> Result<f64> {
    let (sun, moon) = crate::search::longitude_func("Sun", cfg, None)?.with(&crate::search::longitude_func("Moon", cfg, None)?, jd)?;
    Ok(crate::py::norm360(moon - sun))
}

impl Clock {
    /// year_mapper(birth, cfg, s): the user's year definition (Settings > Dasa years).
    pub fn of(birth: &Birth, cfg: &Config, definition: i64, year_length: f64) -> Result<Clock> {
        let jd0 = birth.jd_ut();
        Ok(match definition {
            3 => Clock::Solar { birth: birth.clone(), cfg: cfg.clone(), jd0, start: sun(cfg, jd0)? },
            4 => Clock::Tithi { birth: birth.clone(), cfg: cfg.clone(), jd0, start: elongation(cfg, jd0)? },
            7 => {
                let cfg = Config { ayanamsa: "TROPICAL".into(), ..cfg.clone() };
                Clock::Solar { birth: birth.clone(), jd0, start: sun(&cfg, jd0)?, cfg }
            }
            d => {
                let days = match d {
                    0 => 365.24219,
                    1 => 360.0,
                    2 => year_length,
                    6 => 365.256364,
                    _ => return Err(crate::Error::Internal(format!("KeyError: {d}"))),
                };
                Clock::Fixed { born: pydt::when(i64::from(birth.year), i64::from(birth.month), i64::from(birth.day), birth.hour_local)?, days }
            }
        })
    }

    /// The local date `years` dasa years after birth.
    pub fn date(&self, years: f64) -> Result<DateTime> {
        let (birth, cfg, jd0, start, per_year, speed, tithi) = match self {
            Clock::Fixed { born, days } => return born.plus(pydt::days(days * years)?),
            Clock::Scaled(inner, k) => return inner.date(years * k),
            Clock::Solar { birth, cfg, jd0, start } => (birth, cfg, *jd0, *start, 360.0, 360.0 / 365.256363, false),
            Clock::Tithi { birth, cfg, jd0, start } => (birth, cfg, *jd0, *start, 4320.0, 4320.0 / 354.367, true),
        };
        let f = |jd: f64| if tithi { elongation(cfg, jd) } else { sun(cfg, jd) };
        let target = start + years * per_year;
        let mut jd = jd0 + years * per_year / speed;
        for _ in 0..30 {
            let err = crate::py::rem(target - f(jd)? + 180.0, 360.0) - 180.0;
            jd += err / speed;
            if err.abs() < 1e-7 {
                break;
            }
        }
        let (y, m, d, h) = jd_to_calendar(jd + birth.tz_east_hours / 24.0, birth.gregorian);
        pydt::when(i64::from(y), i64::from(m), i64::from(d), h)
    }
}

/// A rule for the sub-periods of a period below the antardasas: (the sub-period's own fields, its fraction).
pub type Rule = Box<dyn Fn(&Period) -> Vec<(Period, f64)>>;
/// The antardasa lords of mahadasa i with lord `lord`.
pub type Sub<'a> = &'a dyn Fn(usize, i64) -> Vec<i64>;

/// Mahadasas from `start` (dasa years from birth) with their antardasas: `sub(i, lord)` lists the antardasa lords of
/// mahadasa i; they share it equally unless `by` (years by lord, and their total) is given, then in proportion.
pub fn periods(clock: &Clock, lords: &[i64], years: &[f64], start: f64, sub: Option<Sub>, by: Option<(&[f64], f64)>) -> Result<Vec<Period>> {
    let mut out = Vec::with_capacity(lords.len());
    let mut t = start;
    for (i, (&lord, &y)) in lords.iter().zip(years).enumerate() {
        let mut md = Period::new(lord, clock.date(t)?, clock.date(t + y)?, y, t);
        if let Some(sub) = sub {
            let subs = sub(i, lord);
            let mut a = t;
            let mut ads = Vec::with_capacity(subs.len());
            for &s in &subs {
                let ay = match by {
                    Some((table, total)) => y * table[s as usize] / total,
                    None => y / subs.len() as f64,
                };
                ads.push(Period::new(s, clock.date(a)?, clock.date(a + ay)?, ay, a));
                a += ay;
            }
            md.antardasas = Some(ads);
        }
        out.push(md);
        t += y;
    }
    Ok(out)
}

/// Python's index into a list: a negative index counts from the end; past either end is its IndexError.
pub fn py_index<T>(v: &[T], i: i64) -> Option<&T> {
    let k = if i < 0 { i + v.len() as i64 } else { i };
    if k < 0 {
        None
    } else {
        v.get(k as usize)
    }
}

/// The periods one level below `mds[path[0]].antardasas[path[1]]` .. Every period below the antardasas is divided by
/// its lord's table (BPHS 51.1-2): the antardasas of the (first non-empty) mahadasa of the same lord, in their
/// proportions; `rule(period)` gives (period fields, fraction) pairs instead (Kalachakra, Sudarsana Chakra).
/// `Err` is the text of Python's IndexError or KeyError (the route says "no such period: ..." with it).
pub fn sub_periods(mds: &[Period], clock: &Clock, path: &[i64], rule: Option<&Rule>) -> Result<std::result::Result<Vec<Period>, String>> {
    let table = |lord: i64| mds.iter().find(|md| md.years > 0.0 && md.lord == lord);
    let children = |p: &Period| -> Result<std::result::Result<Vec<Period>, String>> {
        if let Some(ads) = &p.antardasas {
            return Ok(Ok(ads.clone()));
        }
        let parts: Vec<(Period, f64)> = match rule {
            Some(r) => r(p),
            None => {
                let Some(src) = table(p.lord) else { return Ok(Err(p.lord.to_string())) };
                let Some(ads) = &src.antardasas else { return Ok(Err("'antardasas'".into())) };
                ads.iter().map(|ad| (ad.clone(), ad.years / src.years)).collect()
            }
        };
        let mut a = p.t;
        let mut out = Vec::with_capacity(parts.len());
        for (ad, w) in parts {
            let y = p.years * w;
            out.push(ad.moved(clock.date(a)?, clock.date(a + y)?, y, a));
            a += y;
        }
        Ok(Ok(out))
    };
    let mut level: Vec<Period> = mds.to_vec();
    for &i in path {
        let Some(p) = py_index(&level, i) else { return Ok(Err("list index out of range".into())) };
        match children(p)? {
            Ok(next) => level = next,
            Err(e) => return Ok(Err(e)),
        }
    }
    Ok(Ok(level))
}

/// What a dasa reads of the chart beyond JChart's signs: the day's lords (Kaala, Chakra), the special lagnas and
/// points (the seeds), the nakshatra correction of a tropical chart, the hora and varnada lagnas' signs.
#[derive(Debug, Clone)]
pub struct DasaChart {
    pub jc: JChart,
    /// janma_ghatis, day_ghatis, night_ghatis (ephemeris.day_lords)
    pub day: Value,
    pub special: Vec<(&'static str, f64)>,
    pub upagrahas: Vec<(&'static str, f64)>,
    pub sphutas: Vec<(&'static str, f64)>,
    pub correction: f64,
    pub hora_lagna_sign: Option<i64>,
    pub varnada_sign: Option<i64>,
}

impl DasaChart {
    pub fn new(jc: JChart, ch: &crate::ephemeris::Chart, day: Value, correction: f64) -> DasaChart {
        let sp = ch.special.as_ref();
        let special = sp.map(|s| s.special_lagnas.to_vec()).unwrap_or_default();
        let hl = special.iter().find(|x| x.0 == "Hora_Lagna").map(|x| x.1);
        DasaChart {
            jc,
            day,
            upagrahas: sp.map(|s| s.upagrahas.clone()).unwrap_or_default(),
            sphutas: sp.map(|s| s.sphutas.to_vec()).unwrap_or_default(),
            hora_lagna_sign: hl.map(|x| crate::py::floordiv(x, 30.0) as i64),
            varnada_sign: sp.map(|s| crate::py::floordiv(s.varnada_lagnas[0], 30.0) as i64),
            special,
            correction,
        }
    }

    pub fn special(&self, key: &str) -> f64 {
        self.special.iter().find(|x| x.0 == key).map_or(0.0, |x| x.1)
    }

    pub fn moon(&self) -> f64 {
        self.jc.lons[2]
    }

    /// The rasi longitude of point p: 0 .. 9, and the dasa seeds 17 Pranapada, 19 Indu Lagna, 20 Bhrigu Bindu, 31
    /// Maandi, 32 Gulika, 36 Sookshma TriSphuta; 103, 104 the user's special lagna and point (0 degrees: none is set
    /// for the dasas).
    pub fn point(&self, p: usize) -> f64 {
        let find = |v: &[(&'static str, f64)], k: &str| v.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
        match p {
            0..=9 => self.jc.lons[p],
            17 => self.special("Pranapada"),
            19 => self.special("Indu_Lagna"),
            20 => self.special("Bhrigu_Bindu"),
            31 => find(&self.upagrahas, "Mandi"),
            32 => find(&self.upagrahas, "Gulika"),
            36 => find(&self.sphutas, "sookshma_trisphuta"),
            _ => 0.0,
        }
    }

    pub fn day_f(&self, key: &str) -> f64 {
        self.day[key].as_f64().unwrap_or(0.0)
    }
}

/// _cycle: n lords and years from position k of the table, backwards when `reverse`.
fn cycle(lords: &[i64], years: &[f64], k: i64, n: usize, reverse: bool) -> (Vec<i64>, Vec<f64>) {
    let m = lords.len() as i64;
    let d = if reverse { -1 } else { 1 };
    let idx: Vec<usize> = (0..n as i64).map(|i| (k + d * i).rem_euclid(m) as usize).collect();
    (idx.iter().map(|&i| lords[i]).collect(), idx.iter().map(|&i| years[i]).collect())
}

/// _by_lord: the years by point, and their total.
fn by_lord(lords: &[i64], years: &[f64]) -> (Vec<f64>, f64) {
    let mut t = vec![0.0; 10];
    for (&p, &y) in lords.iter().zip(years) {
        t[p as usize] = y;
    }
    (t, crate::py::sum(years.iter().copied()))
}

/// "Nakshatra Dasa Progression" (dasa_systems.nakshatra_progression_arc): every body and lagna of the natal chart moves
/// by this arc. The longitude the running period stands for: from the start of the seed's nakshatra, each level's
/// period index in equal parts (a nakshatra for each mahadasa, a ninth of that for each antardasa ..), plus the elapsed
/// fraction of the deepest period; the arc is that less the seed's longitude. A moment outside the dasa (before its first
/// period or past its last: the Python's StopIteration, a 500) is the form's to correct; inside it, a moment a level's
/// periods miss by a rounding is the last period begun by then. A period with no length or no table is a 500.
pub fn nakshatra_progression_arc(mds: &[Period], clock: &Clock, when: DateTime, seed_lon: f64) -> Result<f64> {
    const LEVELS: usize = 6;
    let crash = |m: &str| crate::Error::Internal(m.to_string());
    let (mut lon, mut step) = (crate::py::floordiv(seed_lon, NAK) * NAK, NAK);
    let mut level: Vec<Period> = mds.to_vec();
    let mut path: Vec<i64> = Vec::new();
    for depth in 0..LEVELS {
        let i = match level.iter().position(|p| p.start <= when && when <= p.end) {
            Some(i) => i,
            None if depth == 0 => {
                let day = |d: &crate::pydt::DateTime| format!("{:04}-{:02}-{:02}", d.year, d.month, d.day);
                let (first, last) = (level.first(), level.last());
                return Err(crate::Error::Value(match (first, last) {
                    (Some(f), Some(l)) => format!("the progression's moment is outside the dasa, which runs from {} to {}", day(&f.start), day(&l.end)),
                    _ => "the dasa has no periods".into(),
                }));
            }
            None => level.iter().rposition(|p| p.start <= when).unwrap_or(0),
        };
        lon += i as f64 * step;
        path.push(i as i64);
        let p = level[i].clone();
        if depth == LEVELS - 1 {
            let whole = p.end.minus(&p.start) as f64 / 1e6;
            if whole == 0.0 {
                return Err(crash("ZeroDivisionError: float division by zero"));
            }
            lon += (when.minus(&p.start) as f64 / 1e6) / whole * step;
            break;
        }
        step /= if depth > 0 { level.len() as f64 } else { 9.0 };
        level = if depth == 0 {
            p.antardasas.clone().ok_or_else(|| crash("KeyError: 'antardasas'"))?
        } else {
            sub_periods(mds, clock, &path, None)?.map_err(|e| crash(&format!("KeyError: {e}")))?
        };
    }
    Ok(crate::py::rem(lon - seed_lon, 360.0))
}
