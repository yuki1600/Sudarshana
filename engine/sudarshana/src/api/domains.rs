//! Starlight's Transits by domain of life (server/transits.py `domain_rows`, `flags`, `domains`, `domain_timeline`,
//! `domain_ahead`; server/lore.py `transit_info`): POST /api/transit/domains (the domain buttons), /api/transit/domain (a
//! domain's table: each graha's house from the natal varga lagna and Moon, its lordships, contacts and stay, the
//! classical result from the natal Moon and what the books say) and /api/transit/ahead (what the next years bring).
//! Each varga is read for its key houses (from the natal varga lagna) and karakas.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANET_ABBR};
use super::{body, Request};
use crate::coerce;
use crate::error::{Error, Result};
use crate::houses::{house_of, Span};
use crate::py;
use crate::search::{self as S, Lon};
use crate::settings::Settings;
use crate::vargas::{self as V, VargaOptions};

const ORDINAL: [&str; 12] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];
const SIGN_TEXT: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
const NAK: f64 = 360.0 / 27.0;
const MINUTE: f64 = 1.0 / 1440.0;
const DUSTHANA: [i64; 3] = [6, 8, 12];
const GOOD_HOUSES: [i64; 5] = [1, 4, 5, 9, 10];
const GOOD_PLACES: [i64; 6] = [1, 4, 5, 7, 9, 10];
const BENEFICS: [usize; 4] = [2, 4, 5, 6];
const UPACHAYA: [i64; 4] = [3, 6, 10, 11];
const CONTACT_ORB: f64 = 3.0;
/// days between samples, by graha
const STEP: [f64; 10] = [0.0, 0.25, 0.02, 0.5, 0.25, 1.0, 0.25, 1.0, 2.0, 2.0];
const AHEAD_YEARS: [i64; 4] = [1, 2, 5, 10];
/// events per graha: the fast ones fill it in months, the slow ones reach years
const AHEAD_CAP: usize = 24;
/// not the Moon: a sign every 2 1/4 days is the day-by-day calendar's
const AHEAD_GRAHAS: [usize; 8] = [1, 3, 4, 5, 6, 7, 8, 9];
/// about the fastest each graha moves, degrees a day (the true Rahu 0.259)
const SPEED: [f64; 10] = [0.0, 1.02, 15.4, 0.8, 2.2, 0.25, 1.26, 0.13, 0.26, 0.26];
/// Su, Me, Ve meet every natal graha within a year: only their contacts tied to the domain are listed
const FAST: [usize; 3] = [1, 4, 6];
const HOUSE_SYSTEM_NAMES: [&str; 11] = ["Each rasi is a bhava", "Equal bhavas (cusp at the lagna's degree)", "Equal bhavas from the middle of the lagna's pada",
                                        "Sripati (Porphyry)", "Placidus", "Koch", "Regiomontanus", "Campanus", "Axial rotation", "Polich/Page", "Alcabitus"];

/// Good houses (> 0) from the Moon, planets 1 Sun .. 9 Ketu (PD 26.2-8), and their vedha houses (transit.rs).
const GOCHARA_GOOD: [[i64; 12]; 10] = [
    [0; 12],
    [0, 0, 1, 0, 0, 1, 0, -1, 0, 1, 1, -1], [1, 0, 1, 0, 0, 1, 1, -1, 0, 1, 1, -1], [0, 0, 1, 0, 0, 1, 0, -1, 0, 0, 1, -1],
    [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 1, -1], [0, 1, 0, 0, 1, 0, 1, -1, 1, 0, 1, -1], [1, 1, 1, 1, 1, -1, 0, 1, 1, 0, 1, 1],
    [-1, -1, 1, -1, 0, 1, 0, -1, 0, 0, 1, -1], [0, 0, 1, 0, 0, 1, 0, -1, 0, 0, 1, -1], [0, 0, 1, 0, 0, 1, 0, -1, 0, 0, 1, -1],
];
const GOCHARA_VEDHA: [[i64; 12]; 10] = [
    [0; 12],
    [0, 0, 9, 0, 0, 12, 0, 0, 0, 4, 5, 0], [5, 0, 9, 0, 0, 12, 2, 0, 0, 4, 8, 0], [0, 0, 12, 0, 0, 9, 0, 0, 0, 0, 5, 0],
    [0, 5, 0, 3, 0, 9, 0, 1, 0, 7, 12, 0], [0, 12, 0, 0, 4, 0, 3, 0, 10, 0, 8, 0], [8, 7, 1, 10, 9, 0, 0, 5, 11, 0, 6, 3],
    [0, 0, 12, 0, 0, 9, 0, 0, 0, 0, 5, 0], [0, 0, 543973748, 0, 0, 1668179314, 0, 0, 0, 0, 2716453, 0],
    [0, 0, 1869881441, 0, 0, 1702240370, 0, 0, 0, 0, 26984, 0],
];

fn gochara_vedha(signs: &[i64], planet: usize, house: usize) -> bool {
    if GOCHARA_GOOD[planet][house] <= 0 {
        return false;
    }
    let sign = (signs[planet] + GOCHARA_VEDHA[planet][house] - house as i64 + 143).rem_euclid(12);
    let n = (1..10).filter(|&p| signs[p] == sign).count();
    if n == 1 && ((planet == 1 && signs[7] == sign) || (planet == 7 && signs[1] == sign) || (planet == 2 && signs[4] == sign)) {
        return false;
    }
    n > 0 && !(n == 1 && planet == 4 && signs[2] == sign)
}

/// (name, key houses, karakas) of each domain, by its varga, in the order of the buttons.
const DOMAINS: [(i64, &str, &[i64], &[usize]); 23] = [
    (1, "Self", &[1], &[]), (2, "Wealth", &[2, 11], &[5]), (3, "Siblings", &[3], &[3]), (4, "Home & property", &[4], &[3, 2]),
    (5, "Fame & authority", &[1, 5, 9], &[1, 5]), (6, "Health & disease", &[1, 6], &[7, 3]), (7, "Children", &[5], &[5]),
    (8, "Sudden events", &[1, 8], &[7]), (9, "Spouse & dharma", &[7, 9], &[6, 5]), (10, "Career", &[10], &[1, 7, 4]), (11, "Gains", &[11], &[5]),
    (12, "Parents", &[4, 9], &[1, 2]), (16, "Vehicles & comforts", &[4], &[6]), (20, "Spiritual life", &[5, 9, 12], &[5, 9]),
    (24, "Learning", &[4, 5], &[4, 5]), (27, "Strength & stamina", &[1], &[3]), (30, "Misfortunes", &[6, 8, 12], &[7]), (40, "Mother's line", &[4], &[2]),
    (45, "Father's line & character", &[9], &[1]), (60, "Past karma", &[1], &[]), (81, "Hidden destiny", &[1, 9], &[5]),
    (108, "Life's fruit", &[1, 9, 12], &[5]), (144, "Inherited karma", &[4, 9], &[1, 2]),
];

fn meaning(d: i64) -> &'static str {
    match d {
        1 => "Body, health, temperament and the course of life as a whole.",
        2 => "Money earned and kept, family resources, what sustains you.",
        3 => "Brothers and sisters, courage, initiative and your own efforts.",
        4 => "Home, land and property, and settled happiness.",
        7 => "Children and grandchildren, and what you bring into being.",
        9 => "Marriage and the partner, dharma, and the inner strength of every graha.",
        10 => "Work, status, achievement and public standing.",
        12 => "Father and mother, ancestry and what you inherit.",
        16 => "Vehicles, comforts and luxuries, and the ease they bring.",
        20 => "Worship, spiritual practice and devotion.",
        24 => "Education, knowledge and learning.",
        27 => "Physical and inner strength, stamina, and where you are weak.",
        30 => "Misfortune, illness, enemies and hidden troubles.",
        40 => "The mother's line: the blessings and troubles that come through it.",
        45 => "The father's line, character and conduct.",
        5 => "Fame, power and authority, and the merit that earns them.",
        6 => "Illness and recovery, enemies, debts and daily struggle.",
        8 => "Longevity, sudden events, accidents and the unexpected.",
        11 => "What comes to you: gains, rewards and the fruit of effort.",
        60 => "Past karma: the whole of life at its finest grain.",
        81 => "The navamsa's navamsa: the subtle pattern of fortune behind the D9.",
        108 => "Past merit ripening: life's final fruit and release.",
        _ => "The D12's finest grain: what is inherited through father and mother.",
    }
}

fn domain(d: i64) -> Result<(&'static str, &'static [i64], &'static [usize])> {
    DOMAINS.iter().find(|x| x.0 == d).map(|x| (x.1, x.2, x.3)).ok_or_else(|| Error::Invalid("division: a domain".into()))
}

fn ab(p: usize) -> &'static str {
    PLANET_ABBR[p - 1]
}

/// A sign's lords, as everywhere in the app: its natural lord, and Rahu for Aquarius, Ketu for Scorpio.
fn owners(sign: i64) -> Vec<usize> {
    (1..10).filter(|&p| crate::strength::owns_sign(p, sign.rem_euclid(12))).collect()
}

/// A graha in a key house: benefics help, and malefics too in an upachaya.
fn in_key(p: usize, h: i64) -> &'static str {
    if BENEFICS.contains(&p) || UPACHAYA.contains(&h) { "good" } else { "bad" }
}

fn nature(p: usize) -> &'static str {
    if BENEFICS.contains(&p) { "good" } else { "bad" }
}

/// A set of tones (good, bad, mixed).
#[derive(Default, Clone, Copy)]
struct Tones {
    good: bool,
    bad: bool,
    mixed: bool,
}

impl Tones {
    fn add(&mut self, t: &str) {
        match t {
            "good" => self.good = true,
            "bad" => self.bad = true,
            _ => self.mixed = true,
        }
    }

    /// transits._tone
    fn tone(&self) -> Value {
        if self.mixed || (self.good && self.bad) {
            json!("mixed")
        } else if self.good {
            json!("good")
        } else if self.bad {
            json!("bad")
        } else {
            Value::Null
        }
    }
}

/// transits._Houses: D-d's houses from the natal chart, each function on a D-1 longitude. In D-1 the natal bhavas from the
/// lagna (the Bhava system set) and from the Moon (the system for a graha); in a varga its signs, from the varga lagna and
/// the varga Moon. `sign(k)`: the sign on house k's cusp, whose lords are the house's.
struct Houses {
    opt: VargaOptions,
    d: i64,
    lag: i64,
    moon_sign: i64,
    bl: Option<Vec<Span>>,
    bm: Option<Vec<Span>>,
    cusps: Vec<i64>,
    systems: [String; 2],
}

impl Houses {
    fn new(natal: &Ctx, s: &Settings, d: i64) -> Result<Houses> {
        let opt = super::ctx::varga_options(s);
        let vl = |lon: f64| V::varga_longitude(lon, d, &opt);
        let lag = py::floordiv(vl(natal.ch.lagna_lon)?, 30.0) as i64;
        let moon_sign = py::floordiv(vl(natal.lon("Moon"))?, 30.0) as i64;
        let mut h = Houses { opt: opt.clone(), d, lag, moon_sign, bl: None, bm: None, cusps: Vec::new(),
                             systems: [HOUSE_SYSTEM_NAMES[0].to_string(), HOUSE_SYSTEM_NAMES[0].to_string()] };
        if d == 1 {
            let bl = super::panel::bhavas(natal, 0)?;
            let bm = super::panel::bhavas(natal, 2)?;
            let middle = s.bool("house_cusp_in_middle");
            h.cusps = bl.iter().map(|b| py::floordiv(py::rem(if middle { b.1 } else { b.0 }, 360.0), 30.0) as i64).collect();
            let tg = s.int("house_type_graha");
            h.systems = [HOUSE_SYSTEM_NAMES[s.int("house_type") as usize].to_string(),
                         if tg == 1 { "Equal bhavas".to_string() } else { HOUSE_SYSTEM_NAMES[tg as usize].to_string() }];
            h.bl = Some(bl);
            h.bm = Some(bm);
        }
        Ok(h)
    }

    fn vl(&self, lon: f64) -> Result<f64> {
        V::varga_longitude(lon, self.d, &self.opt)
    }

    fn asc(&self, lon: f64) -> Result<i64> {
        Ok(match &self.bl {
            Some(bl) => house_of(lon, bl) as i64 + 1,
            None => (py::floordiv(self.vl(lon)?, 30.0) as i64 - self.lag).rem_euclid(12) + 1,
        })
    }

    fn moon(&self, lon: f64) -> Result<i64> {
        Ok(match &self.bm {
            Some(bm) => house_of(lon, bm) as i64 + 1,
            None => (py::floordiv(self.vl(lon)?, 30.0) as i64 - self.moon_sign).rem_euclid(12) + 1,
        })
    }

    fn sign(&self, k: i64) -> i64 {
        if self.bl.is_some() { self.cusps[(k - 1) as usize] } else { (self.lag + k - 1).rem_euclid(12) }
    }
}

const SADE_SATI: [(i64, &str); 5] = [(12, "Sade Sati begins"), (1, "Sade Sati, its peak"), (2, "Sade Sati ends"), (8, "Ashtama Shani"), (4, "Kantaka Shani")];

fn sade_sati(h: i64) -> Option<&'static str> {
    SADE_SATI.iter().find(|x| x.0 == h).map(|x| x.1)
}

/// One flag: its tone, graha, role and where.
struct Flag {
    tone: &'static str,
    graha: usize,
    role: String,
    at: String,
}

/// transits.flags: D-1's red flags and supports against the natal chart, one line per graha and place.
fn flags(natal: &Ctx, t: &Ctx, hs: &Houses) -> Result<Vec<(String, String, String, String)>> {
    let (nl, tl) = (natal.nine(), t.nine());
    let (lag, moon) = (py::floordiv(nl[0], 30.0) as i64, py::floordiv(nl[2], 30.0) as i64);
    let sign = |p: usize| py::floordiv(tl[p], 30.0) as i64;
    let house = |p: usize| hs.asc(tl[p]);
    let from_moon = |p: usize| hs.moon(tl[p]);
    let opt = t.varga_options();
    let place = |h: i64| ORDINAL[(h - 1) as usize].to_string();
    let mut out: Vec<Flag> = Vec::new();
    let mut add = |tone: &'static str, p: usize, role: &str, at: String| out.push(Flag { tone, graha: p, role: role.to_string(), at });
    // (graha, house it transits): the natal houses it rules and each one's tone, so a graha ruling two is one line
    let mut lords: Vec<((usize, i64), Vec<(String, &'static str)>)> = Vec::new();
    for h in 1..13 {
        for p in owners(hs.sign(h)) {
            let at = house(p)?;
            let tone = if (DUSTHANA.contains(&h) && at == 1) || (h == 1 && DUSTHANA.contains(&at)) {
                Some("bad")
            } else if GOOD_HOUSES.contains(&h) && GOOD_PLACES.contains(&at) {
                Some("good")
            } else {
                None
            };
            if let Some(tone) = tone {
                match lords.iter_mut().find(|(k, _)| *k == (p, at)) {
                    Some(e) => e.1.push((place(h), tone)),
                    None => lords.push(((p, at), vec![(place(h), tone)])),
                }
            }
        }
    }
    for ((p, at), ruled) in &lords {
        let tone = if ruled.iter().all(|r| r.1 == ruled[0].1) { ruled[0].1 } else { "mixed" };
        let role = format!("{} lord", ruled.iter().map(|r| r.0.as_str()).collect::<Vec<_>>().join(" & "));
        add(tone, *p, &role, place(*at));
    }
    // 22nd drekkana from the lagna and 64th navamsa from the Moon: both 210 deg on
    for (d, rf, what) in [(3, nl[0], "22nd drekkana lord"), (9, nl[2], "64th navamsa lord")] {
        for p in owners(py::floordiv(V::varga_longitude(py::rem(rf + 210.0, 360.0), d, &opt)?, 30.0) as i64) {
            for (wh, r) in [("1st", lag), ("Mo's sign", moon)] {
                if sign(p) == r {
                    add("bad", p, what, wh.to_string());
                }
            }
        }
    }
    let first = owners(hs.sign(1));
    for &p in &first {
        if super::timeline::in_gandanta(tl[p]) {
            add("bad", p, "1st lord", "Gandanta".into());
        }
    }
    if !first.contains(&2) && super::timeline::in_gandanta(tl[2]) {
        add("bad", 2, "", "Gandanta".into());
    }
    let hsa = from_moon(7)?;
    if let Some(note) = sade_sati(hsa) {
        add("bad", 7, note, format!("{} from Mo", ORDINAL[(hsa - 1) as usize]));
    }
    let hj = from_moon(5)?;
    if [2, 5, 7, 9, 11].contains(&hj) {
        add("good", 5, "", format!("{} from Mo", ORDINAL[(hj - 1) as usize]));
    }
    // the Python asks whether ("good", 5, house) is a key of `lords`, whose keys are pairs: never
    if [1, 5, 9].contains(&house(5)?) {
        let h5 = house(5)?;
        add("good", 5, "", place(h5));
    }
    for p in [8, 9] {
        for (wh, r) in [("1st", lag), ("Mo's sign", moon)] {
            if sign(p) == r {
                add("bad", p, "", wh.to_string());
            }
        }
    }
    // a slow graha within a few degrees of the natal lagna or Moon
    for p in [3, 5, 7, 8, 9] {
        let hp = place(house(p)?);
        for (what, x, at) in [("Lagna", nl[0], hp.clone()), ("Mo", nl[2], if sign(p) == moon { "Mo's sign".to_string() } else { hp.clone() })] {
            let gap = (py::rem(tl[p] - x + 180.0, 360.0) - 180.0).abs();
            if gap <= CONTACT_ORB {
                let deg = (gap.round_ties_even() as i64).max(1);
                add(if p == 5 { "good" } else { "bad" }, p, &format!("{deg}° from {what}"), at);
            }
        }
    }
    // one line per graha and place it transits: its roles joined, and a good part beside a bad one makes it mixed
    let mut merged: Vec<(usize, String, &'static str, Vec<String>)> = Vec::new();
    for f in out {
        match merged.iter_mut().find(|m| m.0 == f.graha && m.1 == f.at) {
            Some(m) => {
                if m.2 != f.tone {
                    m.2 = "mixed";
                }
                if !f.role.is_empty() {
                    m.3.push(f.role);
                }
            }
            None => merged.push((f.graha, f.at, f.tone, if f.role.is_empty() { Vec::new() } else { vec![f.role] })),
        }
    }
    let rank = |t: &str| ["bad", "mixed", "good"].iter().position(|x| *x == t).unwrap_or(3);
    merged.sort_by_key(|m| rank(m.2));
    Ok(merged.into_iter().map(|m| (m.2.to_string(), ab(m.0).to_string(), m.3.join(", "), m.1)).collect())
}

/// A contact of a transit graha: its kind, what, whether natal and tied to the domain, its target degree and tone.
#[derive(Clone)]
struct Contact {
    kind: &'static str,
    what: String,
    natal: bool,
    domain: bool,
    target: f64,
    tone: &'static str,
}

/// One graha's row of domain_rows.
struct Row {
    p: usize,
    house: i64,
    key: bool,
    role: Vec<String>,
    rules: Vec<i64>,
    karaka: bool,
    flags: Vec<String>,
    moon_house: i64,
    tones: Tones,
    contacts: Vec<Contact>,
}

impl Row {
    /// The row as the answer gives it (without `p` and the contacts, which each view adds its own way).
    fn json(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("graha".into(), json!(ab(self.p)));
        m.insert("house".into(), json!(ORDINAL[(self.house - 1) as usize]));
        m.insert("key".into(), json!(self.key));
        m.insert("role".into(), json!(self.role.join(", ")));
        m.insert("rules".into(), json!(self.rules));
        m.insert("karaka".into(), json!(self.karaka));
        m.insert("flags".into(), json!(self.flags));
        m.insert("moon_house".into(), json!(self.moon_house));
        m.insert("tone".into(), self.tones.tone());
        m
    }
}

fn is_house_lords(part: &str) -> bool {
    // ^\d+(st|nd|rd|th)( & \d+(st|nd|rd|th))* lord$
    let Some(body) = part.strip_suffix(" lord") else { return false };
    body.split(" & ").all(|o| {
        let digits = o.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let suffix = &o[digits.len()..];
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) && ["st", "nd", "rd", "th"].contains(&suffix)
    })
}

/// transits.domain_rows: every graha, Sun to Ketu, read for D-d's domain now.
fn domain_rows(natal: &Ctx, t: &Ctx, d: i64, hs: &Houses) -> Result<Vec<Row>> {
    let (_, keys, karakas) = domain(d)?;
    let tl = t.nine();
    let nv: Vec<f64> = natal.nine().iter().map(|&x| hs.vl(x)).collect::<Result<_>>()?;
    let cusp = py::rem(nv[0], 30.0);
    let mut tied: Vec<usize> = karakas.to_vec();
    for &k in keys {
        tied.extend(owners(hs.sign(k)));
    }
    if d == 1 {
        tied.push(2);
    }
    let rules = |p: usize| -> Vec<i64> { (1..13).filter(|&k| owners(hs.sign(k)).contains(&p)).collect() };
    let mut rows = Vec::new();
    for p in 1..10 {
        let h = hs.asc(tl[p])?;
        let ts = py::floordiv(hs.vl(tl[p])?, 30.0) as i64; // its sign: aspects and contacts are by sign, the houses by bhava
        let rp = rules(p);
        let ruled = rp.iter().any(|&k| k == 1 || keys.contains(&k));
        let mut role: Vec<String> = Vec::new();
        if !rp.is_empty() {
            role.push(format!("{} lord", rp.iter().map(|&k| ORDINAL[(k - 1) as usize]).collect::<Vec<_>>().join(" & ")));
        }
        let karaka = karakas.contains(&p);
        if karaka {
            role.push("karaka".into());
        }
        let mut tones = Tones::default();
        if keys.contains(&h) {
            tones.add(in_key(p, h));
        }
        if ruled || karaka {
            // only its ties to this domain colour the row; its other lordships are just named
            if DUSTHANA.contains(&h) {
                tones.add("bad");
            } else if GOOD_PLACES.contains(&h) {
                tones.add("good");
            }
        }
        let mut contacts: Vec<Contact> = keys.iter().filter(|&&k| k != h && crate::yoga::graha_drishti(p, ts, hs.sign(k)))
            .map(|&k| Contact { kind: "aspect", what: ORDINAL[(k - 1) as usize].to_string(), natal: false, domain: true, target: cusp, tone: nature(p) })
            .collect();
        for q in 1..10 {
            let ns = py::floordiv(nv[q], 30.0) as i64;
            let kind = if ts == ns {
                Some("on")
            } else if (ts - ns).rem_euclid(12) == 6 {
                Some("opposite")
            } else if crate::yoga::graha_drishti(p, ts, ns) {
                Some("aspect")
            } else {
                None
            };
            if let Some(kind) = kind {
                // Ra is always opposite Ke
                if !(q == p && kind != "on") && !((p == 8 && q == 9 || p == 9 && q == 8) && kind == "opposite") {
                    contacts.push(Contact { kind, what: format!("natal {}{}", ab(q), if q == p { " (return)" } else { "" }), natal: true,
                                            domain: tied.contains(&q), target: py::rem(nv[q], 30.0), tone: nature(p) });
                }
            }
        }
        let order = |c: &Contact| (c.natal, ["on", "opposite", "aspect"].iter().position(|k| *k == c.kind).unwrap_or(3));
        contacts.sort_by_key(order);
        for c in contacts.iter().filter(|c| c.domain) {
            tones.add(c.tone);
        }
        rows.push(Row { p, house: h, key: keys.contains(&h), role, rules: rp, karaka, flags: Vec::new(), moon_house: hs.moon(tl[p])?, tones, contacts });
    }
    if d == 1 {
        for (tone, graha, role, at) in flags(natal, t, hs)? {
            let p = PLANET_ABBR.iter().position(|a| *a == graha).expect("a graha") + 1;
            let r = &mut rows[p - 1];
            let mut parts: Vec<String> = if role.is_empty() { Vec::new() } else { role.split(", ").map(str::to_string).collect() };
            if at != ORDINAL[(r.house - 1) as usize] {
                parts.push(at);
            }
            for part in parts {
                // the row already names every house it rules
                if !r.role.contains(&part) && !is_house_lords(&part) {
                    r.role.push(part.clone());
                    r.flags.push(part);
                }
            }
            r.tones.add(&tone);
        }
    }
    Ok(rows)
}

/// Both charts of a domain request: the transit moment (`birth`) and the natal chart (`natal`).
fn charts(b: &Value) -> Result<(Ctx, Ctx)> {
    let natal_v = b.get("natal").ok_or_else(|| Error::Invalid("natal: required".into()))?;
    crate::birth::parse(natal_v)?;
    if let Some(r) = b.get("reference") {
        coerce::int(r).filter(|r| (0..=2).contains(r)).ok_or_else(|| Error::Invalid("reference: 0 to 2".into()))?;
    }
    for k in ["natal_varga", "transit_varga"] {
        if let Some(v) = b.get(k) {
            coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid(format!("{k}: one of the divisions")))?;
        }
    }
    let t = ctx::from_body(b)?;
    let n = ctx::raw(natal_v, b.get("settings"))?;
    ctx::apply_process_wide(&t.s);
    Ok((t, n))
}

/// POST /api/transit/domains: each domain, what it covers and is read from, and the grahas in its key houses and
/// aspecting them (the Python's shortcut: the Moon shows on D-1 only).
pub fn domains(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let (t, n) = charts(&b)?;
    let mut out = Vec::new();
    for (d, name, keys, karakas) in DOMAINS {
        let hs = Houses::new(&n, &t.s, d)?;
        let rows: Vec<Row> = domain_rows(&n, &t, d, &hs)?.into_iter().filter(|r| r.p != 2 || d == 1).collect();
        let occupants: Vec<Value> = rows.iter().filter(|r| r.key).map(|r| json!({"graha": ab(r.p), "tone": in_key(r.p, r.house)})).collect();
        let aspecting: Vec<Value> = rows.iter().filter(|r| !r.key && r.contacts.iter().any(|c| c.kind == "aspect" && !c.natal))
            .map(|r| json!({"graha": ab(r.p), "tone": nature(r.p)})).collect();
        out.push(json!({"d": d, "name": name, "meaning": meaning(d), "houses": keys.iter().map(|&k| ORDINAL[(k - 1) as usize]).collect::<Vec<_>>(),
                        "karakas": karakas.iter().map(|&p| ab(p)).collect::<Vec<_>>(), "occupants": occupants, "aspecting": aspecting}));
    }
    Ok(Value::Array(out))
}

fn tl_iso(jd: f64, tz: f64) -> String {
    super::timeline::iso(jd, tz)
}

/// The last moment from a (where `same`) towards b (where not), to a minute.
fn bisect(mut a: f64, mut b: f64, same: &dyn Fn(f64) -> Result<bool>) -> Result<f64> {
    while (b - a).abs() > MINUTE {
        let m = 0.5 * (a + b);
        if same(m)? {
            a = m;
        } else {
            b = m;
        }
    }
    Ok(a)
}

/// Graha p's stay at jd where it is (`where`: jd -> its D-n sign or its bhava): entry, exit, and for each target the
/// moments `pos` (a degree growing through the stay) crosses it. Sampled, so unequal parts and bhavas come out right.
fn stay(jd: f64, p: usize, place: &dyn Fn(f64) -> Result<i64>, pos: &dyn Fn(f64) -> Result<f64>, targets: &[f64])
        -> Result<(f64, f64, Vec<(f64, Vec<f64>)>)> {
    let step = STEP[p];
    let here = place(jd)?;
    let inside = |t: f64| -> Result<bool> { Ok(place(t)? == here) };
    let edge = |k: f64| -> Result<f64> {
        let mut t = jd;
        while inside(t + k * step)? {
            t += k * step;
        }
        bisect(t, t + k * step, &inside)
    };
    let (entry, exit) = (edge(-1.0)?, edge(1.0)?);
    let n = (((exit - entry) / step) as i64).max(2);
    let ts: Vec<f64> = (0..=n).map(|i| entry + (exit - entry) * i as f64 / n as f64).collect();
    let xs: Vec<f64> = ts.iter().map(|&t| pos(t)).collect::<Result<_>>()?;
    let mut out: Vec<(f64, Vec<f64>)> = Vec::new();
    for &x in targets {
        if out.iter().any(|(y, _)| *y == x) {
            continue;
        }
        let mut hits = Vec::new();
        for i in 0..n as usize {
            if (xs[i] < x) != (xs[i + 1] < x) {
                let below = xs[i] < x;
                hits.push(bisect(ts[i], ts[i + 1], &|t| Ok((pos(t)? < x) == below))?);
            }
        }
        out.push((x, hits));
    }
    Ok((entry, exit, out))
}

fn hits_of(hits: &[(f64, Vec<f64>)], x: f64) -> &[f64] {
    hits.iter().find(|(y, _)| *y == x).map_or(&[], |(_, v)| v.as_slice())
}

/// data/lore's JSON files, read once a process as lore._load does.
pub(super) fn lore(name: &str) -> Result<&'static Value> {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<String, &'static Value>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(name) {
        return Ok(v);
    }
    let path = std::path::Path::new(&crate::paths::get().data).join("lore").join(name);
    let text = std::fs::read_to_string(&path).map_err(|e| Error::Unavailable(format!("{}: {e}", path.display())))?;
    let v: &'static Value = Box::leak(Box::new(serde_json::from_str(&text).map_err(|e| Error::Internal(format!("{name}: {e}")))?));
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(name.to_string(), v);
    Ok(v)
}

fn graha_name(a: &str) -> &'static str {
    match a {
        "Su" => "Sun",
        "Mo" => "Moon",
        "Ma" => "Mars",
        "Me" => "Mercury",
        "Ju" => "Jupiter",
        "Ve" => "Venus",
        "Sa" => "Saturn",
        "Ra" => "Rahu",
        _ => "Ketu",
    }
}

/// "Laghu and Kshipra (The Light and Swift)" -> "Laghu and Kshipra".
fn short(v: &str) -> String {
    v.split(" (").next().unwrap_or("").trim().to_string()
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
        None => String::new(),
    }
}

/// lore.transit_info: the Domain table's info pop-up for one graha: what its transit through the house means, the
/// classical result from the natal Moon (Phaladeepika ch. 26), each lordship it carries there (BPHS 24), the karaka role,
/// and the nakshatra it is in.
#[allow(clippy::too_many_arguments)]
fn transit_info(a: &str, d: i64, domain: &str, house: i64, moon_house: i64, rules: &[i64], karaka: bool, lon: f64, moon_good: i64, vedha_by: &[String])
                -> Result<Value> {
    let g = lore("gochara.json")?;
    let (gr, hs) = (&g["grahas"][a], &g["houses"]);
    let name = graha_name(a);
    let chart = if d == 1 { "Lagna".to_string() } else { format!("the D{d} lagna") };
    let ord = |h: i64| ORDINAL[(h - 1) as usize];
    let hh = &hs[(house - 1) as usize];
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut out = Vec::new();
    let mut text = format!("{name} {} the {} house ({}): {}.", s(&gr["nature"]), ord(house), s(&hh["name"]), s(&hh["themes"]));
    if d != 1 {
        text += &format!(" In the D{d} these are read for {}.", domain.to_lowercase());
    }
    out.push(json!({"kind": "house", "head": format!("Through the {} from {chart}", ord(house)), "text": text,
                    "notes": [format!("{name} signifies {}.", s(&gr["signifies"]))], "source": ""}));
    let verdict = if moon_good > 0 { "Favourable" } else if moon_good < 0 { "Unfavourable" } else { "Neither good nor bad" };
    let notes: Vec<String> = if vedha_by.is_empty() {
        Vec::new()
    } else {
        vec![format!("Obstructed (vedha) by {}: its good results are held back while that lasts.", vedha_by.join(", "))]
    };
    let mut said = s(&gr["from_moon"][(moon_house - 1) as usize]);
    if d != 1 && a == "Sa" && said.contains(": ") {
        // sade sati, kantaka and ashtama Shani are the rasi's: a varga keeps only the result
        said = capitalize(said.split_once(": ").map_or("", |x| x.1));
    }
    let tone = if moon_good > 0 && vedha_by.is_empty() { json!("good") } else if moon_good < 0 { json!("bad") } else { Value::Null };
    out.push(json!({"kind": "moon", "head": format!("{} from the natal Moon{}", ord(moon_house), if d == 1 { String::new() } else { format!(" in D{d}") }),
                    "tone": tone, "verdict": format!("{verdict}{}", if vedha_by.is_empty() { "" } else { ", under vedha" }), "text": said, "notes": notes,
                    "source": g["source"]}));
    let slokas = lore("bhava_lords.json")?["slokas"].as_array().cloned().unwrap_or_default();
    for &k in rules {
        let sl = slokas.iter().rev().find(|x| x["lord"].as_i64() == Some(k) && x["house"].as_i64() == Some(house))
            .ok_or_else(|| Error::Internal(format!("KeyError: ({k}, {house})")))?;
        out.push(json!({"kind": "lord", "head": format!("{} lord in the {}", ord(k), ord(house)), "text": sl["text"],
                        "notes": [format!("The classic gives this for a birth chart. While the {} lord transits the {}, the {} house's matters ({}) are carried into the {}'s.",
                                          ord(k), ord(house), ord(k), s(&hs[(k - 1) as usize]["themes"]), ord(house))],
                        "source": format!("BPHS 24.{}", sl["sloka"])}));
    }
    if karaka {
        out.push(json!({"kind": "karaka", "head": format!("Karaka of {}", domain.to_lowercase()),
                        "text": format!("{name} is a natural significator of {}: its transit speaks for the domain as a whole, whatever house it is in.", domain.to_lowercase()),
                        "notes": [], "source": ""}));
    }
    let n = py::floordiv(lon, NAK) as i64 + 1;
    let pada = py::floordiv(py::rem(lon, NAK), NAK / 4.0) as i64 + 1;
    let rec = &lore("nakshatras.json")?["nakshatras"][(n - 1) as usize];
    let truthy = |v: &Value| v.as_str().is_some_and(|x| !x.is_empty());
    let facts = [format!("ruled by {}", short(&s(&rec["ruler"]))),
                 if truthy(&rec["deity"]["name"]) { format!("deity {}", s(&rec["deity"]["name"])) } else { String::new() },
                 if truthy(&rec["quality"]) { format!("{} (quality)", short(&s(&rec["quality"]))) } else { String::new() },
                 if truthy(&rec["shakti"]) { short(&s(&rec["shakti"])) } else { String::new() }];
    let mut notes: Vec<Value> = rec["grahas"].get(a).and_then(Value::as_array).cloned().unwrap_or_default();
    if a == "Mo" {
        let items = |k: &str| rec[k]["items"].as_array().cloned().unwrap_or_default();
        let list = |v: Vec<Value>| v.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join(", ");
        if !items("moon_good").is_empty() {
            notes.push(json!(format!("Good for: {}.", list(items("moon_good")))));
        }
        if !items("moon_bad").is_empty() {
            notes.push(json!(format!("Avoid: {}.", list(items("moon_bad")))));
        }
    }
    out.push(json!({"kind": "nakshatra", "head": format!("In {}, pada {pada}", s(&rec["name"])), "n": n,
                    "text": format!("{}: {}.", s(&rec["name"]), facts.iter().filter(|f| !f.is_empty()).cloned().collect::<Vec<_>>().join("; ")),
                    "notes": notes, "source": ""}));
    Ok(Value::Array(out))
}

fn division_of(b: &Value) -> Result<i64> {
    match b.get("division") {
        None => Ok(1),
        Some(v) => coerce::int(v).filter(|d| DOMAINS.iter().any(|x| x.0 == *d)).ok_or_else(|| Error::Invalid("division: a domain".into())),
    }
}

/// POST /api/transit/domain (DomainReq): the bottom table: each graha's row with its stay in its house (entry, exit, the
/// house it moves to, when it is on its house's cusp), each contact's exact moments in its stay in its sign, whether it
/// is retrograde now, its nakshatra and pada, the classical verdict from the natal Moon and the info pop-up's texts.
pub fn domain_table(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let d = division_of(&b)?;
    let (t, n) = charts(&b)?;
    let (name, keys, _) = domain(d)?;
    let hs = Houses::new(&n, &t.s, d)?;
    let cusp = py::rem(hs.vl(n.ch.lagna_lon)?, 30.0); // a varga's bhava madhya: the varga lagna's degree in every house
    let (jd, tz) = (t.birth.jd_ut(), t.birth.tz_east_hours);
    let tl = t.nine();
    let mut mpos = vec![0i64];
    for &x in &tl[1..] {
        mpos.push(hs.moon(x)? - 1); // the transit grahas' houses from the natal Moon, for vedha (by house, as by sign)
    }
    let moments = |ts: &[f64]| -> Vec<Value> { ts.iter().map(|&x| json!({"when": tl_iso(x, tz), "past": x < jd})).collect() };
    let mut rows = Vec::new();
    for r in domain_rows(&n, &t, d, &hs)? {
        let p = r.p;
        let f: Lon = S::body_longitude(p, &t.cfg, None)?;
        let vl = |x: f64| -> Result<f64> { hs.vl(f.at(x)?) };
        let mut targets = vec![cusp];
        targets.extend(r.contacts.iter().map(|c| c.target));
        let (mut entry, mut exit, hits) = stay(jd, p, &|x| Ok(py::floordiv(vl(x)?, 30.0) as i64), &|x| Ok(py::rem(vl(x)?, 30.0)), &targets)?;
        let hn = r.house;
        let mut cusps = hits_of(&hits, cusp).to_vec();
        if let Some(bl) = &hs.bl {
            // D-1: the stay in its bhava, and when it is on the bhava's middle
            let (start, mid, _) = bl[(hn - 1) as usize];
            let target = py::rem(mid - start, 360.0);
            let (e2, x2, at) = stay(jd, p, &|x| hs.asc(f.at(x)?), &|x| Ok(py::rem(f.at(x)? - start, 360.0)), &[target])?;
            (entry, exit) = (e2, x2);
            cusps = hits_of(&at, target).to_vec();
        }
        let mh = r.moon_house;
        let good = GOCHARA_GOOD[p][(mh - 1) as usize];
        let mut vedha_by: Vec<String> = Vec::new();
        if gochara_vedha(&mpos, p, (mh - 1) as usize) {
            let at_h = (mpos[p] + GOCHARA_VEDHA[p][(mh - 1) as usize] - (mh - 1) + 143).rem_euclid(12);
            vedha_by = (1..10).filter(|&q| mpos[q] == at_h).map(|q| ab(q).to_string()).collect();
        }
        let mut row = r.json();
        row.insert("entry".into(), json!(tl_iso(entry, tz)));
        row.insert("exit".into(), json!(tl_iso(exit, tz)));
        row.insert("next".into(), json!(ORDINAL[(hs.asc(f.at(exit + 2.0 * MINUTE)?)? - 1) as usize]));
        // the nodes too, by their motion (the true ones go forward at times)
        row.insert("retro".into(), json!(py::rem(f.at(jd + 0.01)? - f.at(jd)? + 180.0, 360.0) - 180.0 < 0.0));
        row.insert("nakshatra".into(), json!({"n": py::floordiv(tl[p], NAK) as i64 + 1, "pada": py::floordiv(py::rem(tl[p], NAK), NAK / 4.0) as i64 + 1}));
        row.insert("moon".into(), json!({"house": ORDINAL[(mh - 1) as usize], "good": good, "vedha": vedha_by}));
        row.insert("info".into(), transit_info(ab(p), d, name, hn, mh, &r.rules, r.karaka, tl[p], good, &vedha_by)?);
        row.insert("cusps".into(), json!(moments(&cusps)));
        let contacts: Vec<Value> = r.contacts.iter().map(|c| json!({"kind": c.kind, "what": c.what, "natal": c.natal, "domain": c.domain, "tone": c.tone,
                                                                    "exact": moments(hits_of(&hits, c.target))})).collect();
        row.insert("contacts".into(), json!(contacts));
        rows.push(Value::Object(row));
    }
    Ok(json!({"d": d, "name": name, "houses": keys.iter().map(|&k| ORDINAL[(k - 1) as usize]).collect::<Vec<_>>(), "lagna": SIGN_TEXT[hs.lag.rem_euclid(12) as usize],
              "systems": hs.systems, "now": tl_iso(jd, tz), "rows": rows}))
}

/// One event of the Coming up list, with its moment for the sort.
struct Ev {
    at: f64,
    v: Map<String, Value>,
}

/// transits._ahead: graha p's coming events from jd to end, in time order, at most AHEAD_CAP; and the moment the list
/// reaches. Its stays after the present one in a house from the natal lagna and from the Moon, each retrograde spell, and
/// each moment it is exact on or opposite a natal graha, or aspecting one tied to the domain, by sign, in the signs after
/// the present one (the Python's shortcut: a stay's aspects on the key houses are from its sign as it begins).
#[allow(clippy::too_many_arguments)]
fn ahead(p: usize, f: &Lon, hs: &Houses, jd: f64, end: f64, d: i64, nv: &[f64], keys: &[i64], tied: &[usize], tz: f64) -> Result<(Vec<Value>, String)> {
    let sp = 30.0 / d as f64 / SPEED[p] / 3.0;
    let step = if sp < STEP[p] { sp } else { STEP[p] }; // three samples at least in the shortest stay
    let iso = |x: f64| tl_iso(x, tz);
    let back_at = |x: f64| -> Result<bool> { Ok(py::rem(f.at(x + 0.001)? - f.at(x)? + 180.0, 360.0) - 180.0 < 0.0) };
    let sign_of = |x: f64| -> Result<i64> { Ok(py::floordiv(hs.vl(f.at(x)?)?, 30.0) as i64) };
    let house_at = |lon: f64| -> Result<(i64, i64)> { Ok((hs.asc(lon)?, hs.moon(lon)?)) };
    let mut events: Vec<Ev> = Vec::new();
    let mut stay_: Option<(Map<String, Value>, bool, f64)> = None; // the open stay, whether shown, its start
    let mut spell: Option<(Value, f64)> = None; // the open retrograde spell: its start's text and moment
    let mut contacts: Vec<Contact> = Vec::new();
    let (mut t, mut lon) = (jd, f.at(jd)?);
    let mut x = hs.vl(lon)?;
    let mut sign = py::floordiv(x, 30.0) as i64;
    let mut back = p < 8 && back_at(jd)?;
    let mut place = house_at(lon)?;
    if back {
        spell = Some((Value::Null, jd));
    }
    let contacts_in = |ts: i64| -> Vec<Contact> {
        let mut out = Vec::new();
        for q in 1..10 {
            let ns = py::floordiv(nv[q], 30.0) as i64;
            let kind = if ts == ns {
                "on"
            } else if (ts - ns).rem_euclid(12) == 6 {
                "opposite"
            } else if crate::yoga::graha_drishti(p, ts, ns) {
                "aspect"
            } else {
                continue;
            };
            if (q == p && kind != "on") || ((p == 8 && q == 9 || p == 9 && q == 8) && kind == "opposite") {
                continue;
            }
            if (kind == "aspect" || d != 1 || FAST.contains(&p)) && !tied.contains(&q) {
                continue;
            }
            out.push(Contact { kind, what: format!("natal {}{}", ab(q), if q == p { " (return)" } else { "" }), natal: true, domain: tied.contains(&q),
                               target: py::rem(nv[q], 30.0), tone: nature(p) });
        }
        out
    };
    let open_stay = |t0: f64, h: i64, mh: i64, ts: i64| -> (Map<String, Value>, bool) {
        let aspects: Vec<&str> = keys.iter().filter(|&&k| k != h && crate::yoga::graha_drishti(p, ts, hs.sign(k))).map(|&k| ORDINAL[(k - 1) as usize]).collect();
        let good = GOCHARA_GOOD[p][(mh - 1) as usize];
        let note = if d == 1 && p == 7 { sade_sati(mh).unwrap_or("") } else { "" };
        let mut tones = Tones::default();
        if keys.contains(&h) {
            tones.add(in_key(p, h));
        }
        if !aspects.is_empty() {
            tones.add(nature(p));
        }
        if good > 0 {
            tones.add("good");
        } else if good < 0 {
            tones.add("bad");
        }
        if !note.is_empty() {
            tones.add("bad");
        }
        let shown = d == 1 || keys.contains(&h) || h == 1 || !aspects.is_empty();
        let mut m = Map::new();
        m.insert("kind".into(), json!("stay"));
        m.insert("from".into(), json!(iso(t0)));
        m.insert("house".into(), json!(ORDINAL[(h - 1) as usize]));
        m.insert("key".into(), json!(keys.contains(&h)));
        m.insert("moon".into(), json!(ORDINAL[(mh - 1) as usize]));
        m.insert("good".into(), json!(good));
        m.insert("aspects".into(), json!(aspects));
        m.insert("note".into(), json!(note));
        m.insert("tone".into(), tones.tone());
        (m, shown)
    };
    let full = |events: &Vec<Ev>| events.len() >= AHEAD_CAP;
    // past the end (or the cap), only what is open is followed to its close: the last stay and spell keep their real end
    while t < end + 1100.0 && !((t >= end || full(&events)) && stay_.is_none() && spell.is_none()) {
        let t1 = t + step;
        let lon1 = f.at(t1)?;
        let x1 = hs.vl(lon1)?;
        let s1 = py::floordiv(x1, 30.0) as i64;
        if p < 8 {
            let b1 = py::rem(lon1 - lon + 180.0, 360.0) - 180.0 < 0.0;
            if b1 != back {
                // the samples' motion turned: the station lies within a step either side of t
                let was = back;
                let lo = if t - step > jd { t - step } else { jd };
                let when = bisect(lo, t1, &|u| Ok(back_at(u)? == was))?;
                if b1 && when < end && !full(&events) {
                    spell = Some((json!(iso(when)), when));
                } else if !b1 {
                    if let Some((from, at)) = spell.take() {
                        events.push(Ev { at, v: [("kind".to_string(), json!("retro")), ("from".to_string(), from), ("to".to_string(), json!(iso(when)))]
                                                .into_iter().collect() });
                    }
                }
                back = b1;
            }
        }
        // the present sign's contacts exact between two moments in it
        let cross = |events: &mut Vec<Ev>, contacts: &[Contact], ta: f64, xa: f64, tb: f64, xb: f64| -> Result<()> {
            let (a, b) = (py::rem(xa, 30.0), py::rem(xb, 30.0));
            for c in contacts {
                if (a < c.target) != (b < c.target) {
                    let below = a < c.target;
                    let when = bisect(ta, tb, &|u| Ok((py::rem(hs.vl(f.at(u)?)?, 30.0) < c.target) == below))?;
                    if when < end && !full(events) {
                        let mut m = Map::new();
                        m.insert("kind".into(), json!(c.kind));
                        m.insert("what".into(), json!(c.what));
                        m.insert("domain".into(), json!(c.domain));
                        m.insert("tone".into(), json!(c.tone));
                        m.insert("when".into(), json!(iso(when)));
                        events.push(Ev { at: when, v: m });
                    }
                }
            }
            Ok(())
        };
        if s1 != sign {
            let was = sign;
            let when = bisect(t, t1, &|u| Ok(sign_of(u)? == was))? + MINUTE;
            sign = sign_of(when)?;
            contacts = if when < end { contacts_in(sign) } else { Vec::new() };
            cross(&mut events, &contacts, when, hs.vl(f.at(when)?)?, t1, x1)?;
        } else {
            cross(&mut events, &contacts, t, x, t1, x1)?;
        }
        let w1 = house_at(lon1)?;
        if w1 != place {
            let was = place;
            let when = bisect(t, t1, &|u| Ok(house_at(f.at(u)?)? == was))? + MINUTE;
            if let Some((m, shown, at)) = stay_.take() {
                if shown {
                    let mut m = m;
                    m.insert("to".into(), json!(iso(when)));
                    events.push(Ev { at, v: m });
                }
            }
            place = house_at(f.at(when)?)?;
            if when < end && !full(&events) {
                let (m, shown) = open_stay(when, place.0, place.1, sign_of(when)?);
                stay_ = Some((m, shown, when));
            }
        }
        (t, lon, x) = (t1, lon1, x1);
    }
    if let Some((mut m, shown, at)) = stay_ {
        // still in it at the search's reach
        if shown {
            m.insert("to".into(), Value::Null);
            events.push(Ev { at, v: m });
        }
    }
    if let Some((from, at)) = spell {
        events.push(Ev { at, v: [("kind".to_string(), json!("retro")), ("from".to_string(), from), ("to".to_string(), Value::Null)].into_iter().collect() });
    }
    events.sort_by(|a, b| a.at.total_cmp(&b.at));
    let reach = if events.len() >= AHEAD_CAP { events[AHEAD_CAP - 1].at } else { end };
    Ok((events.into_iter().take(AHEAD_CAP).map(|e| Value::Object(e.v)).collect(), tl_iso(reach, tz)))
}

/// POST /api/transit/ahead (AheadReq): the Transit Calendar's "Coming up": graha by graha, Sun to Ketu without the Moon,
/// what the next `years` bring in D-d's domain; `reach`: how far each graha's list gets.
pub fn domain_ahead(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let d = division_of(&b)?;
    let years = match b.get("years") {
        None => 2,
        Some(v) => coerce::int(v).filter(|y| AHEAD_YEARS.contains(y)).ok_or_else(|| Error::Invalid("years: 1, 2, 5 or 10".into()))?,
    };
    let (t, n) = charts(&b)?;
    let (name, keys, karakas) = domain(d)?;
    let hs = Houses::new(&n, &t.s, d)?;
    let nv: Vec<f64> = n.nine().iter().map(|&x| hs.vl(x)).collect::<Result<_>>()?;
    let mut tied: Vec<usize> = karakas.to_vec();
    for &k in keys {
        tied.extend(owners(hs.sign(k)));
    }
    if d == 1 {
        tied.push(2);
    }
    let (jd, tz) = (t.birth.jd_ut(), t.birth.tz_east_hours);
    let end = jd + 365.25 * years as f64;
    let mut out = Vec::new();
    for p in AHEAD_GRAHAS {
        let f = S::body_longitude(p, &t.cfg, None)?;
        let (events, reach) = ahead(p, &f, &hs, jd, end, d, &nv, keys, &tied, tz)?;
        out.push(json!({"graha": ab(p), "events": events, "reach": reach}));
    }
    Ok(json!({"d": d, "name": name, "years": years, "now": tl_iso(jd, tz), "grahas": out}))
}
