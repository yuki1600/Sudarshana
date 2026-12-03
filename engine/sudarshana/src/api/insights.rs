//! Graha insights (server/insights.py): POST /api/graha_insights, what Starlight's Planets tab shows when a graha's row is
//! opened. Each fact comes from the view that already lists it (Key Info, Strengths, Longevity); this gathers them per
//! graha. In D-`division` the facts read from signs are that varga's; those read from the longitude itself stay the rasi's.

use serde_json::{json, Value};

use super::aspect_table::{self, CLASS_NAMES};
use super::ctx::{self, Ctx, PLANETS};
use super::{body, longevity, panel, strengths, tables, Request};
use crate::ayurdaya::{self as A, Natal};
use crate::coerce;
use crate::error::{Error, Result};
use crate::houses::house_of;
use crate::natal as N;
use crate::py;
use crate::shadbala::{self as SB, compound_relationships};
use crate::strength as SS;
use crate::vargas as V;

const RASI_NAMES_EN: [&str; 12] = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius", "Pisces"];
/// natal_chart.MKS_HOUSES, and Ketu in the 4th (the usual reading; the table stops at Rahu)
const MKS: [i64; 9] = [12, 8, 7, 7, 3, 6, 1, 9, 4];
const BALAS: [&str; 8] = ["sthana", "kala", "dig", "cheshta", "naisargika", "drig", "ishta", "kashta"];
/// natal_chart.OWN_SIGNS of Sun .. Saturn
const OWN_SIGNS: [&[i64]; 7] = [&[4], &[3], &[0, 7], &[2, 5], &[8, 11], &[1, 6], &[9, 10]];

/// laghu_parasari.evaluate_functional_nature_for_lagna for one of Sun .. Saturn (`p` 1..7): its classification and why,
/// the house lists written as the insights print them ("9, 10", not a Python list).
pub fn functional_nature(lagna_sign: i64, p: usize) -> (&'static str, String) {
    let mut houses: Vec<i64> = OWN_SIGNS[p - 1].iter().map(|&s| (s - lagna_sign).rem_euclid(12) + 1).collect();
    houses.sort();
    let list = houses.iter().map(|h| h.to_string()).collect::<Vec<_>>().join(", ");
    // the classical yogakarakas, one planet owning a kendra and a trikona, by lagna
    let yk = match lagna_sign {
        1 | 6 => Some(7),
        3 | 4 => Some(3),
        9 | 10 => Some(6),
        _ => None,
    };
    if yk == Some(p) {
        return ("Yogakaraka", format!("Owns both a Kendra and a Trikona ({list}), making it a pure Raja Yoga producer."));
    }
    let any = |set: &[i64]| houses.iter().any(|h| set.contains(h));
    let (trikona, kendra, trishadaya) = (any(&[1, 5, 9]), any(&[1, 4, 7, 10]), any(&[3, 6, 11]));
    let natural_benefic = [2, 4, 5, 6].contains(&p);
    if houses.contains(&1) {
        ("Functional Benefic", "Lagna Lord is inherently auspicious and protects the chart.".into())
    } else if trikona && !trishadaya {
        ("Functional Benefic", format!("Lord of Trikona bhava(s) {list}; bestows grace and fortune."))
    } else if trishadaya && !trikona {
        ("Functional Malefic", format!("Lord of Trishadaya bhava(s) {list}; causes impediments and stress."))
    } else if kendra && natural_benefic && !trikona {
        ("Neutral (Kendradhipatya Dosha)", format!("Natural benefic owning Kendra bhava(s) {list}; loses beneficence."))
    } else if kendra && !natural_benefic && !trishadaya {
        ("Neutral", format!("Natural malefic owning Kendra bhava(s) {list}; loses malice."))
    } else if (houses.contains(&8) || houses.contains(&12)) && !trikona {
        ("Neutral / Dependent", format!("Lord of 8th/12th bhava(s) {list}; gives results according to associated grahas."))
    } else {
        ("Neutral", format!("Mixed ownership ({list}) balances beneficial and difficult influences."))
    }
}

/// insights._dignity: exalted, debilitated, moolatrikona or own (tables.sign_dignity); otherwise its relation to the sign's lord.
fn dignity(p: usize, lon: f64, sign: i64, rel: i64) -> String {
    let d = tables::sign_dignity(p, Some(lon), sign);
    if !d.is_empty() {
        return d.to_string();
    }
    let name = CLASS_NAMES[rel as usize];
    if name == "Neutral" { "Neutral sign".into() } else { format!("{name}'s sign") }
}

/// The rasi's Natal with the longitudes of D-`d` (dataclasses.replace: the signs and the Moon's paksha read again).
fn in_varga(rasi: &Natal, lons: [f64; 10]) -> Natal {
    let mut n = rasi.clone();
    n.lons = lons;
    n.s = lons.map(|x| py::floordiv(py::rem(x, 360.0), 30.0) as i64);
    n.waxing = py::rem(lons[2] - lons[1], 360.0) < 180.0;
    n
}

pub fn graha_insights_of(c: &Ctx, d: i64) -> Result<Vec<Value>> {
    let (rasi, sb) = longevity::natal_of(c)?;
    let opt = c.varga_options();
    let n = if d == 1 {
        rasi.clone()
    } else {
        let mut lons = [0.0; 10];
        for (i, x) in rasi.lons.iter().enumerate() {
            lons[i] = V::varga_longitude(*x, d, &opt)?;
        }
        in_varga(&rasi, lons)
    };
    let (lons, sg, l) = (n.lons, n.s, n.s[0]);
    let av = tables::avasthas_of(c, 1)?;
    let comp = compound_relationships(&sg[1..10]);
    let marakas = A::marakas(&n);
    let war = N::planetary_war(&rasi.lons);
    let vim = strengths::vimsopaka_of(c)?;
    // the 64th navamsa and the Parasara 22nd drekkana only, from the lagna and the Moon, as the Overview's lords box shows
    let malicious: Vec<(String, &str)> = longevity::malicious_divisions(rasi.lons[0], rasi.lons[2])?
        .into_iter()
        .filter(|(label, _)| ["The 64th navamsa", "The 22nd Pararsara drekkana", "The 22nd Parasara drekkana", "The 22nd Parsara drekkana", "The 22nd Parrsara drekkana"]
            .iter().any(|p| label.starts_with(p)))
        .map(|(label, lords)| (label.replace("Pararsara", "Parasara"), lords))
        .collect();
    let bh = panel::bhavas(c, 0)?; // the chosen house system's bhavas, from the lagna
    // the Aspects tab's virupas in this varga, houses from the lagna: row p's aspect on each graha and house
    let asp = aspect_table::table(c, d, 0)?["rows"].as_array().cloned().unwrap_or_default();
    let seven: Vec<&serde_json::Map<String, Value>> = PLANETS[..7].iter().map(|p| &sb.planets.iter().find(|(n, _)| n == p).expect("a graha's shadbala").1).collect();
    let f = |m: &serde_json::Map<String, Value>, k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let rank = |q: &serde_json::Map<String, Value>, k: &str| 1 + seven.iter().filter(|o| f(o, k) > f(q, k)).count();
    let mut out = Vec::new();
    for p in 1..10 {
        let (name, lon, sign) = (PLANETS[p - 1], lons[p], sg[p]);
        let (house, lord) = (n.house(p), SS::SIGN_LORDS[sign as usize]);
        // a varga has no bhava chart of its own: its house from its lagna
        let bhava = if d == 1 { house_of(lon, &bh) as i64 + 1 } else { house };
        let rel = comp[p - 1][lord - 1];
        let dig = dignity(p, lon, sign, rel);
        // Rahu and Ketu, always 7th from each other, don't count on each other
        let others: Vec<usize> = (1..10).filter(|&q| q != p && !(p.min(q) == 8 && p.max(q) == 9)).collect();
        let withs: Vec<&str> = others.iter().filter(|&&q| sg[q] == sign).map(|&q| PLANETS[q - 1]).collect();
        let aspects: Vec<&str> = others.iter().filter(|&&q| sg[q] != sign && n.aspects(q, sign)).map(|&q| PLANETS[q - 1]).collect();
        let func = if p <= 7 {
            let (label, why) = functional_nature(l, p);
            json!({"label": label, "why": why})
        } else {
            json!({"label": "Results of its dispositor",
                   "why": format!("A node owns no bhava of its own in Laghu Parasari: it gives the results of {}, its sign's lord, and of the grahas with it.",
                                  PLANETS[lord - 1])})
        };
        let a = &av.iter().find(|(n, _)| *n == name).expect("a graha's avasthas").1;
        let (primary, _, all) = crate::avasthas::lajjitadi(sign, house, &withs, &aspects, &dig);
        let (amsa, bhaga, _) = N::pushkara_position(rasi.lons[p], c.s.bool("pushkara_patel"));
        let (wins, loses) = war.iter().find(|(q, _)| *q == p).map_or((false, false), |x| x.1);
        let cell = |q: usize| asp[q - 1]["cells"][p - 1].as_i64();
        let mut on: Vec<Value> = others.iter().filter_map(|&q| cell(q).filter(|&v| v != 0).map(|v| (q, v)))
            .map(|(q, v)| json!({"from": PLANETS[q - 1], "value": v, "benefic": n.b7.contains(&q)})).collect();
        on.sort_by_key(|x| -x["value"].as_i64().unwrap_or(0)); // a stable sort, as sorted() is
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let mood = text(&a["parashara_mood_names"]);
        let mut x = json!({
            "name": name, "sign": RASI_NAMES_EN[sign as usize], "sign_no": sign, "house": house, "dignity": dig,
            "owns": (0..12).filter(|&s2| SS::owns_sign(p, s2)).map(|s2| (s2 - l).rem_euclid(12) + 1).collect::<Vec<_>>(),
            "with": withs, "aspected_by": aspects,
            "aspects_on": on, "aspects_houses": asp[p - 1]["houses"], "aspect_full": c.s.get("aspect_full"),
            "natural": if n.b7.contains(&p) { "Benefic" } else { "Malefic" },
            "functional": func,
            "vimsopaka": vim.iter().find(|r| r["name"] == name).map_or(Value::Null, |r| r["shodasa"].clone()),
            "avasthas": {"Baaladi (age)": a["age_name"], "Jaagradadi (alertness)": a["parashara_alertness_name"],
                         "Deeptaadi (mood)": if mood.is_empty() { "-".to_string() } else { mood }, "Sayanadi (activity)": a["activity_name"],
                         "Lajjitadi": if all.is_empty() { primary } else { all.join(", ") }},
            "maraka": marakas.iter().find(|(q, _)| *q == p).map_or(Vec::new(), |x| x.1.clone()),
            // by the bhava it occupies, not its sign from the lagna
            "bhava": bhava, "mks": MKS[p - 1] == bhava, "mks_house": MKS[p - 1],
            "combust": rasi.combust(p), "relation": if SS::owns_sign(p, sign) { "Self" } else { CLASS_NAMES[rel as usize] },
            "war": if wins { json!("Wins") } else if loses { json!("Loses") } else { Value::Null },
            "mrityu": N::mrityu_bhaga_distance(name, rasi.lons[p], c.s.bool("mrityu_second_table"), c.s.int("mrityu_location")).1,
            "pushkara_amsa": amsa, "pushkara_bhaga": bhaga,
            "drekkana": tables::drekkana_labels(rasi.lons[p])?,
            "malicious": malicious.iter().filter(|(_, lords)| lords.contains(name)).map(|(label, _)| label.clone()).collect::<Vec<_>>(),
        });
        if p <= 7 {
            let q = seven[p - 1];
            x["shadbala"] = json!({"rupas": q["rupas"], "required": SB::REQUIRED_RUPAS[p - 1], "percent": q["percent"],
                                   "parts": BALAS.iter().map(|k| json!({"key": k, "value": q[*k], "rank": rank(q, k)})).collect::<Vec<_>>()});
        }
        out.push(x);
    }
    Ok(out)
}

/// POST /api/graha_insights
pub fn graha_insights(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let d = match b.get("division") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| (1..=144).contains(d)).ok_or_else(|| Error::Invalid("division: 1 to 144".into()))?,
    };
    let c = ctx::from_body(&b)?;
    Ok(Value::Array(graha_insights_of(&c, d)?))
}
