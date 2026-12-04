//! POST /api/finance/events: the Finance tab's astrology overlays (server/finance.py `events`, `blocks_events`,
//! `events_from_blocks`; server/service.py `finance_events`): sign entries, conjunctions and oppositions (the outer
//! planets' too), retrogression and combustion as periods, the chosen tithis' ends, and the eclipses. They are found a
//! 60-day block at a time and each block is kept (the same keys, the same 4,096 blocks as the Python keeps), so a pan or
//! a zoom finds only the blocks it hasn't seen, the missing ones side by side in one search; a period found in two
//! searches is taken once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{json, Map, Value};

use super::{body, ctx, found, Request};
use crate::coerce;
use crate::ephemeris::{julian_day_ut, next_eclipse, Birth, Config};
use crate::error::{Error, Result};
use crate::natal::is_combust;
use crate::panchanga::TITHI_NAMES;
use crate::py;
use crate::search::{self as S, Mode, Sky};

const PLANETS: [&str; 9] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
const SIGNS: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
const SIGN_NAMES: [&str; 12] = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius",
                                "Pisces"];
/// the grahas that go retrograde (the nodes' wobble is no retrogression), and those shown combust, as on the Timeline tab
const RETRO_BODIES: [&str; 8] = ["Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune", "Pluto"];
/// is_combust's numbering, from 1
const POINTS: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
const COMBUST_BODIES: [&str; 5] = ["Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
const OUTER: [&str; 3] = ["Uranus", "Neptune", "Pluto"];
const MINUTE: f64 = 1.0 / 1440.0;
/// days a period going at the window's edge is followed out to find its real start or end
const REACH: f64 = 400.0;
const KINDS: [&str; 7] = ["ingress", "conjunction", "opposition", "station", "eclipse", "combustion", "phase"];
const BLOCK_MS: i64 = 60 * 86_400_000;
/// conjunctions and oppositions are one search, one group
const GROUPS: [&[&str]; 6] = [&["ingress"], &["conjunction", "opposition"], &["station"], &["combustion"], &["phase"], &["eclipse"]];

/// Unix ms from JD UT, to the second (a moment in a day's last half second is the next day's).
fn ms(jd: f64) -> i64 {
    ((jd - 2440587.5) * 86400.0).round_ties_even() as i64 * 1000
}

/// The zone's clock time of a moment, to the second.
fn iso(jd: f64, tz_east: f64) -> String {
    let secs = (ms(jd) as f64 / 1000.0 + tz_east * 3600.0).round_ties_even() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = crate::time::civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// A JD UT of unix ms (a block's edge: whole seconds), as datetime.fromtimestamp and julian_day_ut give it.
fn jd_of_ms(t: i64) -> f64 {
    let secs = t.div_euclid(1000);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = crate::time::civil_from_days(days);
    let (h, mi, s) = (rem / 3600, rem % 3600 / 60, rem % 60);
    julian_day_ut(y, m, d, h as f64 + mi as f64 / 60.0 + s as f64 / 3600.0, true)
}

fn place(lon: f64) -> [(&'static str, Value); 2] {
    [("sign", json!(SIGNS[(py::floordiv(lon, 30.0) as i64).rem_euclid(12) as usize])), ("deg", json!(py::rem(lon, 30.0)))]
}

fn event(pairs: Vec<(&str, Value)>) -> Map<String, Value> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn ingress(birth: &Birth, body: &str, j: f64, to: i64) -> Map<String, Value> {
    let sign = SIGNS[to.rem_euclid(12) as usize];
    event(vec![("kind", json!("ingress")), ("jd", json!(j)), ("t", json!(ms(j))), ("iso", json!(iso(j, birth.tz_east_hours))), ("bodies", json!([body])),
               ("sign", json!(sign)), ("label", json!(format!("Entry into {sign}"))),
               ("detail", json!(format!("{body} enters {}", SIGN_NAMES[to.rem_euclid(12) as usize])))])
}

/// A body's longitude as planet_positions(jd, cfg, include_outer=True) gives it, without a place (Uranus .. Pluto),
/// and without the ayanamsa's rate (only the speeds need it).
fn outer_lon(name: &'static str, cfg: &Config, jd: f64) -> Result<f64> {
    S::longitude_func(name, cfg, None)?.at(jd)
}

/// Every sign entry of the grahas but the Moon, forward and retrograde, then of Uranus, Neptune and Pluto.
fn ingresses(birth: &Birth, cfg: &Config, jd0: f64, jd1: f64) -> Result<Vec<Map<String, Value>>> {
    let mut out = Vec::new();
    for (i, p) in PLANETS.iter().enumerate() {
        if *p == "Moon" {
            continue;
        }
        let lon = S::body_longitude(i + 1, cfg, Some(birth))?;
        for (j, to) in S::part_entries(&mut |t: f64| lon.at(t), jd0, jd1, 30.0, S::search_step(i + 1, None, false, false), Some(S::max_speed(p)))? {
            out.push(ingress(birth, p, j, to));
        }
    }
    for name in OUTER {
        for (j, to) in S::part_entries(&mut |t: f64| outer_lon(name, cfg, t), jd0, jd1, 30.0, 10.0, Some(S::max_speed(name)))? {
            out.push(ingress(birth, name, j, to));
        }
    }
    Ok(out)
}

/// Exact conjunctions and oppositions between the nine (skip Rahu-Ketu and the pairs that can't get far enough apart),
/// then of Uranus, Neptune and Pluto with Sun .. Saturn.
fn aspects(birth: &Birth, cfg: &Config, jd0: f64, jd1: f64) -> Result<Vec<Map<String, Value>>> {
    let skip = [(1, 4), (1, 6), (4, 6), (8, 9)];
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
    let tz = birth.tz_east_hours;
    let mut out = Vec::new();
    let row = |kind: &str, j: f64, bodies: [&str; 2], lon: f64, label: &str, detail: String| {
        let mut e = event(vec![("kind", json!(kind)), ("jd", json!(j)), ("t", json!(ms(j))), ("iso", json!(iso(j, tz))), ("bodies", json!(bodies))]);
        e.extend(place(lon).map(|(k, v)| (k.to_string(), v)));
        e.insert("label".into(), json!(label));
        e.insert("detail".into(), json!(detail));
        e
    };
    for a in 1..10 {
        let lon_a = S::body_longitude(a, cfg, Some(birth))?;
        for b in a + 1..10 {
            if (a, b) == (8, 9) {
                continue;
            }
            let (pa, pb) = (PLANETS[a - 1], PLANETS[b - 1]);
            for j in hits(a, b, 0.0)? {
                out.push(row("conjunction", j, [pa, pb], lon_a.at(j)?, "Conjunction", format!("{pa} conjunct {pb}")));
            }
            if !skip.contains(&(a, b)) {
                for j in hits(a, b, 180.0)? {
                    out.push(row("opposition", j, [pa, pb], lon_a.at(j)?, "Opposition", format!("{pa} opposite {pb}")));
                }
            }
        }
    }
    for name in OUTER {
        for (b, other) in PLANETS[..7].iter().enumerate().map(|(i, p)| (i + 1, *p)) {
            let fb = S::body_longitude(b, cfg, Some(birth))?;
            // the Moon laps an outer planet in ~27 days, Mercury loops back over one in weeks: time_search's steps
            let step = if b == 2 { 3.0 } else { 10.0 };
            for (target, kind, word) in [(0.0, "conjunction", "conjunct"), (180.0, "opposition", "opposite")] {
                let mut j = jd0;
                loop {
                    let mut f = |t: f64| -> Result<f64> { Ok(py::rem(outer_lon(name, cfg, t)? - fb.at(t)? - target, 360.0)) };
                    j = S::crossing(&mut f, j, step, S::SECOND, Some(jd1), Some(S::max_speed(name) + S::max_speed(other)))?;
                    if j > jd1 {
                        break;
                    }
                    let label = if kind == "conjunction" { "Conjunction" } else { "Opposition" };
                    out.push(row(kind, j, [name, other], outer_lon(name, cfg, j)?, label, format!("{name} {word} {other}")));
                }
            }
        }
    }
    Ok(out)
}

/// The runs [start, end] (JD UT) where `state` holds over [jd0, jd1]: sampled every `step` days, each change cut to the
/// minute. A run going at either end is followed outward to its real start or end; None past REACH days.
fn runs(state: &dyn Fn(f64) -> Result<bool>, jd0: f64, jd1: f64, step: f64) -> Result<Vec<(Option<f64>, Option<f64>)>> {
    let edge = |mut lo: f64, mut hi: f64| -> Result<f64> {
        let s0 = state(lo)?;
        while hi - lo > MINUTE / 2.0 {
            let m = lo + (hi - lo) * 0.5;
            if state(m)? == s0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        Ok(hi)
    };
    let outward = |mut j: f64, d: f64| -> Result<Option<f64>> {
        for _ in 0..(REACH / d.abs()) as i64 {
            if !state(j + d)? {
                let (a, b) = if j + d < j { (j + d, j) } else { (j, j + d) };
                return Ok(Some(edge(a, b)?));
            }
            j += d;
        }
        Ok(None)
    };
    let n = (((jd1 - jd0) / step).ceil() as i64).max(1);
    let xs: Vec<f64> = (0..=n).map(|i| jd0 + (jd1 - jd0) * i as f64 / n as f64).collect();
    let mut inside = state(xs[0])?;
    let mut start = if inside { outward(xs[0], -step)? } else { None };
    let mut out = Vec::new();
    for w in xs.windows(2) {
        let (a, b) = (w[0], w[1]);
        let now = state(b)?;
        if now != inside {
            let t = edge(a, b)?;
            if now {
                start = Some(t);
            } else {
                out.push((start, Some(t)));
            }
            inside = now;
        }
    }
    if inside {
        out.push((start, outward(xs[xs.len() - 1], step)?));
    }
    Ok(out)
}

/// Retrogression and combustion as periods, each with its real start and end (`open_start` / `open_end` when beyond
/// REACH days). Combustion follows the combustion setting, as everywhere else in the app.
fn periods(birth: &Birth, cfg: &Config, jd0: f64, jd1: f64, want: &[&str], classical: bool) -> Result<Vec<Map<String, Value>>> {
    let sky = Sky::new(cfg, Some(birth));
    let combust = |j: f64, b: &str| -> Result<bool> {
        let mut lons = vec![0.0];
        let mut retro = vec![false];
        for x in POINTS {
            let p = sky.place(j, x)?;
            lons.push(p.lon);
            retro.push(p.speed < 0.0);
        }
        Ok(is_combust(POINTS.iter().position(|x| *x == b).expect("a point") + 1, &lons, &retro, true, classical))
    };
    let tz = birth.tz_east_hours;
    let row = |kind: &str, b: &'static str, s: Option<f64>, e: Option<f64>, label: &str, detail: String| -> Result<Map<String, Value>> {
        let sign = |j: Option<f64>| -> Result<Value> {
            Ok(match j {
                None => Value::Null,
                Some(j) => json!(SIGNS[(py::floordiv(sky.place(j, b)?.lon, 30.0) as i64).rem_euclid(12) as usize]),
            })
        };
        let (sign_from, sign_to) = (sign(s)?, sign(e)?);
        let bodies = if kind == "station" { json!([b]) } else { json!([b, "Sun"]) };
        // a start or end beyond REACH: the window's end, flagged open
        Ok(event(vec![("kind", json!(kind)), ("jd", json!(s.unwrap_or(jd0))), ("t", json!(ms(s.unwrap_or(jd0)))), ("t_end", json!(ms(e.unwrap_or(jd1)))),
                      ("open_start", json!(s.is_none())), ("open_end", json!(e.is_none())), ("iso", s.map_or(Value::Null, |x| json!(iso(x, tz)))),
                      ("iso_end", e.map_or(Value::Null, |x| json!(iso(x, tz)))), ("bodies", bodies), ("sign", sign_from), ("sign_to", sign_to),
                      ("label", json!(label)), ("detail", json!(detail)), ("retrograde", json!(kind == "station"))]))
    };
    let mut out = Vec::new();
    if want.contains(&"station") {
        for b in RETRO_BODIES {
            for (s, e) in runs(&|j| Ok(sky.place(j, b)?.speed < 0.0), jd0, jd1, 1.0)? {
                out.push(row("station", b, s, e, "Retrograde", format!("{b} retrograde"))?);
            }
        }
    }
    if want.contains(&"combustion") {
        for b in COMBUST_BODIES {
            for (s, e) in runs(&|j| combust(j, b), jd0, jd1, 1.0)? {
                out.push(row("combustion", b, s, e, "Combust", format!("{b} combust"))?);
            }
        }
    }
    Ok(out)
}

/// Tithi n (1 .. 30) by name: Purnima and Amavasya alone, the rest with their paksha.
fn tithi_name(n: i64) -> String {
    let name = TITHI_NAMES[(n - 1).rem_euclid(30) as usize];
    if n == 15 || n == 30 {
        name.to_string()
    } else {
        format!("{} {name}", if n < 15 { "Shukla" } else { "Krishna" })
    }
}

/// The chosen tithis, each at the moment it ends (Purnima's end is the exact Full Moon, Amavasya's the exact New Moon);
/// the first is marked above the candle, the second below.
fn phases(birth: &Birth, cfg: &Config, jd0: f64, jd1: f64, tithis: &[i64]) -> Result<Vec<Map<String, Value>>> {
    let tz = birth.tz_east_hours;
    let mut out = Vec::new();
    for (place, &n) in ["above", "below"].iter().zip(tithis) {
        let name = tithi_name(n);
        let phase = match n {
            15 => " (Full Moon)",
            30 => " (New Moon)",
            _ => "",
        };
        let mut j = jd0;
        loop {
            j = S::longitude_event(j, 2, py::rem(n as f64 * 12.0, 360.0), Some(1), Mode::Diff, false, cfg, Some(birth), Some(jd1))?;
            if j > jd1 {
                break;
            }
            let s = S::longitude_event(j, 2, (n - 1) as f64 * 12.0, Some(1), Mode::Diff, true, cfg, Some(birth), None)?;
            out.push(event(vec![("kind", json!("phase")), ("jd", json!(j)), ("t", json!(ms(j))), ("iso", json!(iso(j, tz))), ("t_start", json!(ms(s))),
                                ("iso_start", json!(iso(s, tz))), ("bodies", json!(["Moon"])), ("sign", Value::Null), ("tithi", json!(n)),
                                ("place", json!(place)), ("label", json!(format!("{name}{phase}"))), ("detail", json!(format!("{name} ends{phase}")))]));
        }
    }
    Ok(out)
}

/// finance._eclipses: every solar, then every lunar eclipse whose greatest moment is in [jd0, jd1], the sign by the
/// default configuration's longitudes (as the Python's next_eclipse takes none).
fn eclipses(birth: &Birth, jd0: f64, jd1: f64) -> Vec<Map<String, Value>> {
    let mut out = Vec::new();
    let cfg = Config::default();
    for kind in ["solar", "lunar"] {
        let mut j = jd0;
        for _ in 0..40 {
            let Ok(e) = next_eclipse(j, kind, None, false, &cfg) else { break };
            let jmax = e.max_jd;
            if jmax > jd1 {
                break;
            }
            if jmax >= jd0 {
                let s = (py::floordiv(if kind == "solar" { e.sun_lon } else { e.moon_lon }, 30.0) as i64).rem_euclid(12) as usize;
                let cap = |w: &str| w[..1].to_uppercase() + &w[1..];
                out.push(event(vec![("kind", json!("eclipse")), ("jd", json!(jmax)), ("t", json!(ms(jmax))), ("iso", json!(iso(jmax, birth.tz_east_hours))),
                                    ("bodies", if kind == "solar" { json!(["Sun", "Moon"]) } else { json!(["Moon"]) }), ("sign", json!(SIGNS[s])),
                                    ("label", json!(format!("{} eclipse", cap(kind)))),
                                    ("detail", json!(format!("{} {kind} eclipse in {}", cap(e.kind_of), SIGN_NAMES[s]))), ("eclipse", json!(kind)),
                                    ("type", json!(e.kind_of))]));
            }
            j = jmax + 1.0 / 24.0;
        }
    }
    out
}

/// finance._events: the events of `kinds` in [start_ms, end_ms], by time.
fn events(birth: &Birth, cfg: &Config, start_ms: i64, end_ms: i64, want: &[&str], tithis: &[i64], classical: bool) -> Result<Vec<Map<String, Value>>> {
    let (jd0, jd1) = (jd_of_ms(start_ms), jd_of_ms(end_ms));
    let mut out = Vec::new();
    if want.contains(&"ingress") {
        out.extend(ingresses(birth, cfg, jd0, jd1)?);
    }
    if want.contains(&"conjunction") || want.contains(&"opposition") {
        out.extend(aspects(birth, cfg, jd0, jd1)?.into_iter().filter(|e| want.contains(&e["kind"].as_str().unwrap_or(""))));
    }
    if want.contains(&"station") || want.contains(&"combustion") {
        out.extend(periods(birth, cfg, jd0, jd1, want, classical)?);
    }
    if want.contains(&"phase") {
        out.extend(phases(birth, cfg, jd0, jd1, tithis)?);
    }
    if want.contains(&"eclipse") {
        out.extend(eclipses(birth, jd0, jd1));
    }
    out.sort_by(|a, b| a["jd"].as_f64().unwrap_or(0.0).total_cmp(&b["jd"].as_f64().unwrap_or(0.0)));
    Ok(out)
}

fn check_span(start_ms: i64, end_ms: i64) -> Result<()> {
    if end_ms <= start_ms {
        return Err(Error::Value("end must be after start".into()));
    }
    // ~3 years max: the event search is O(planets x crossings)
    if (end_ms - start_ms) as f64 > 3.0 * 365.25 * 86_400_000.0 {
        return Err(Error::Value("Overlay span is capped at 3 years.".into()));
    }
    Ok(())
}

type Rows = Arc<Vec<Map<String, Value>>>;

/// Blocks `first` .. `last` of one group, found in one search and split: each moment in the block it falls in, each
/// period in every block it covers.
#[allow(clippy::too_many_arguments)]
fn blocks_events(birth: &Birth, cfg: &Config, first: i64, last: i64, group: &[&str], tithis: &[i64], classical: bool) -> Result<Vec<(i64, Rows)>> {
    let (a, z) = (first * BLOCK_MS, (last + 1) * BLOCK_MS);
    let mut out: Vec<Vec<Map<String, Value>>> = vec![Vec::new(); (last - first + 1) as usize];
    for e in events(birth, cfg, a, z, group, tithis, classical)? {
        let t = e["t"].as_i64().unwrap_or(0);
        if let Some(t_end) = e.get("t_end").and_then(Value::as_i64) {
            for b in first.max(t.div_euclid(BLOCK_MS))..=last.min(t_end.div_euclid(BLOCK_MS)) {
                out[(b - first) as usize].push(e.clone());
            }
        } else if a <= t && t < z {
            out[(t.div_euclid(BLOCK_MS) - first) as usize].push(e);
        }
    }
    Ok(out.into_iter().enumerate().map(|(i, rows)| (first + i as i64, Arc::new(rows))).collect())
}

/// The kept blocks: (chart, settings, group, tithis, block) -> its rows, the least recently used dropped past 4,096.
struct Kept {
    tick: u64,
    rows: HashMap<String, (u64, Rows)>,
}

fn kept() -> &'static Mutex<Kept> {
    static K: OnceLock<Mutex<Kept>> = OnceLock::new();
    K.get_or_init(|| Mutex::new(Kept { tick: 0, rows: HashMap::new() }))
}

/// service.finance_events' fetch: a group's rows of blocks first .. last, kept ones taken, the missing ones found side by
/// side in one search (a run of neighbours each).
fn fetch(key: &str, c: &ctx::Ctx, group: &[&str], first: i64, last: i64, tithis: &[i64]) -> Result<Vec<Map<String, Value>>> {
    let k = |b: i64| format!("{key}|{}|{:?}|{b}", group.join(","), tithis);
    let mut have: HashMap<i64, Rows> = HashMap::new();
    {
        let mut kp = kept().lock().unwrap_or_else(|e| e.into_inner());
        for b in first..=last {
            kp.tick += 1;
            let tick = kp.tick;
            if let Some(entry) = kp.rows.get_mut(&k(b)) {
                entry.0 = tick;
                have.insert(b, entry.1.clone());
            }
        }
    }
    let missing: Vec<i64> = (first..=last).filter(|b| !have.contains_key(b)).collect();
    if !missing.is_empty() {
        let mut runs: Vec<Vec<i64>> = vec![vec![missing[0]]];
        for &b in &missing[1..] {
            if b == *runs.last().and_then(|r| r.last()).expect("a run") + 1 {
                runs.last_mut().expect("a run").push(b);
            } else {
                runs.push(vec![b]);
            }
        }
        for run in runs {
            let found = blocks_events(&c.birth, &c.cfg, run[0], run[run.len() - 1], group, tithis, c.s.bool("combustion_classical"))?;
            let mut kp = kept().lock().unwrap_or_else(|e| e.into_inner());
            for (b, rows) in found {
                kp.tick += 1;
                let tick = kp.tick;
                kp.rows.insert(k(b), (tick, rows.clone()));
                have.insert(b, rows);
            }
            while kp.rows.len() > 4096 {
                let oldest = kp.rows.iter().min_by_key(|(_, v)| v.0).map(|(k, _)| k.clone()).expect("a block");
                kp.rows.remove(&oldest);
            }
        }
    }
    Ok((first..=last).flat_map(|b| have[&b].iter().cloned().collect::<Vec<_>>()).collect())
}

/// POST /api/finance/events (FinanceEventsReq: a chart, a span in unix ms, the kinds wanted, the two tithis marked).
pub fn finance_events(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let ms_field = |k: &str| b.get(k).and_then(|v| match v {
        Value::Number(n) if n.is_i64() => n.as_i64(),
        v => coerce::int(v),
    }).ok_or_else(|| Error::Invalid(format!("{k}: a whole number")));
    let (start_ms, end_ms) = (ms_field("start_ms")?, ms_field("end_ms")?);
    let kinds: Vec<String> = match b.get("kinds") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.iter().map(|x| x.as_str().filter(|k| KINDS.contains(k)).map(str::to_string)).collect::<Option<_>>()
            .ok_or_else(|| Error::Invalid("kinds: the event kinds".into()))?,
        Some(_) => return Err(Error::Invalid("kinds: a list".into())),
    };
    let tithis: Vec<i64> = match b.get("tithis") {
        None => vec![15, 30],
        Some(Value::Array(a)) if a.len() == 2 => a.iter().map(|x| coerce::int(x).filter(|n| (1..=30).contains(n))).collect::<Option<_>>()
            .ok_or_else(|| Error::Invalid("tithis: two of 1 to 30".into()))?,
        Some(_) => return Err(Error::Invalid("tithis: two of 1 to 30".into())),
    };
    if b.get("name").is_some_and(|n| !n.is_string()) {
        return Err(Error::Invalid("name: a string".into()));
    }
    let bi = crate::birth::parse(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?)?;
    let settings = crate::settings::Settings::from_request(b.get("settings"))?;
    found((|| {
        check_span(start_ms, end_ms)?;
        let want: Vec<&str> = if kinds.is_empty() { KINDS.to_vec() } else { kinds.iter().map(String::as_str).collect() };
        let key = format!("{}|{}|{}", crate::birth::to_json(&bi.birth), bi.adjust, settings.canonical());
        let c = ctx::from_body(&b)?;
        let mut out: Vec<Map<String, Value>> = Vec::new();
        for group in GROUPS {
            if !group.iter().any(|g| want.contains(g)) {
                continue;
            }
            let tk: &[i64] = if group == ["phase"] { &tithis } else { &[] };
            let mut ps: Vec<Map<String, Value>> = Vec::new();
            for e in fetch(&key, &c, group, start_ms.div_euclid(BLOCK_MS), end_ms.div_euclid(BLOCK_MS), tk)? {
                if !want.contains(&e["kind"].as_str().unwrap_or("")) {
                    continue;
                }
                let t = e["t"].as_i64().unwrap_or(0);
                match e.get("t_end").and_then(Value::as_i64) {
                    None => {
                        if start_ms <= t && t <= end_ms {
                            out.push(e);
                        }
                    }
                    Some(t_end) => {
                        if t <= end_ms && t_end >= start_ms {
                            ps.push(e);
                        }
                    }
                }
            }
            let bodies = |e: &Map<String, Value>| -> Vec<String> { e["bodies"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect() };
            ps.sort_by(|x, y| {
                x["kind"].as_str().cmp(&y["kind"].as_str()).then_with(|| bodies(x).cmp(&bodies(y))).then_with(|| x["t"].as_i64().cmp(&y["t"].as_i64()))
            });
            // a graha's periods of a kind never overlap: two that do are one
            let mut keep: Vec<Map<String, Value>> = Vec::new();
            for e in ps {
                if let Some(had) = keep.last_mut() {
                    if had["kind"] == e["kind"] && had["bodies"] == e["bodies"] && e["t"].as_i64() <= had["t_end"].as_i64() {
                        if e["t_end"].as_i64() > had["t_end"].as_i64() {
                            for k in ["t_end", "iso_end", "open_end", "sign_to"] {
                                had.insert(k.into(), e[k].clone());
                            }
                        }
                        continue;
                    }
                }
                keep.push(e);
            }
            for mut e in keep {
                // an open end stops at the span's edge, as a search over the span alone has it
                if e["open_start"].as_bool() == Some(true) && e["t"].as_i64().unwrap_or(0) < start_ms {
                    e.insert("t".into(), json!(start_ms));
                }
                if e["open_end"].as_bool() == Some(true) && e["t_end"].as_i64().unwrap_or(0) > end_ms {
                    e.insert("t_end".into(), json!(end_ms));
                }
                out.push(e);
            }
        }
        out.sort_by_key(|e| e["t"].as_i64().unwrap_or(0));
        Ok(Value::Array(out.into_iter().map(Value::Object).collect()))
    })())
}
