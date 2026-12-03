//! A bhava read for the chart (server/lore.py `bhava_reading`): POST /api/lore/bhava_reading, its rashi, lord, cusp and
//! the cusp's nakshatra with its star and KP sub lords, its span by sign, the grahas in it and aspecting it, its strength,
//! BPHS 11.14-16's tests of whether it prospers, and the classics' readings of each (data/lore/); each part says which
//! table it comes from and what to open.

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx};
use super::domains::lore as load;
use super::houses::kp_sub_levels;
use super::insights::graha_insights_of;
use super::lore::{bhava_record, name_of, table, GRAHAS};
use super::{aspect_table, body, panel, strengths, Request};
use crate::coerce;
use crate::error::{Error, Result};
use crate::houses::house_of;
use crate::py;

const NAK: f64 = 360.0 / 27.0;
const SIGNS: [&str; 12] = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius", "Pisces"];
const SIGN_LORD: [&str; 12] = ["Ma", "Ve", "Me", "Mo", "Su", "Me", "Ve", "Ma", "Ju", "Sa", "Sa", "Ju"];
const NAK_LORDS: [&str; 9] = ["Ke", "Ve", "Su", "Mo", "Ma", "Ra", "Ju", "Sa", "Me"];
const ORDINAL: [&str; 12] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];
const REFS: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
/// BPHS 11.14-16: youthful, adolescent (kishora) against old and dead
const AGE_GOOD: [&str; 2] = ["Yuva", "Kumara"];
const AGE_BAD: [&str; 2] = ["Vriddha", "Mrita"];
/// "the lords of evil and such other bhavas" (11.16)
const DUSTHANA_LORDS: [i64; 5] = [3, 6, 8, 11, 12];

/// Scorpio and Aquarius: the nodes co-own them, as the app counts lordships.
fn co_lord(sign: i64) -> Option<&'static str> {
    match sign {
        8 => Some("Ke"),
        11 => Some("Ra"),
        _ => None,
    }
}

/// lore.the: a graha's name as a sentence carries it ("the Sun", "Mars"); `start`, at the start of a sentence.
fn the(ab: &str, start: bool) -> String {
    let name = format!("{}{}", if ab == "Su" || ab == "Mo" { "the " } else { "" }, name_of(ab));
    if start { capital(&name) } else { name }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// lore._span: how much of the bhava, start to end, lies in each sign, in the order it runs through them, the rounding made
/// to add up to 100 on the largest part.
fn span(start: f64, end: f64, back: bool) -> Vec<Value> {
    let (a, total) = if back { (end, py::rem(start - end, 360.0)) } else { (start, py::rem(end - start, 360.0)) };
    let mut parts: Vec<(i64, f64)> = Vec::new();
    let (mut x, mut left) = (a, total);
    while left > 1e-9 {
        let s = (py::floordiv(x, 30.0) as i64).rem_euclid(12);
        let to_edge = 30.0 * (s + 1) as f64 - x;
        let step = left.min(if to_edge > 1e-9 { to_edge } else { 30.0 });
        match parts.iter_mut().find(|(g, _)| *g == s) {
            Some(p) => p.1 += step,
            None => parts.push((s, step)),
        }
        x = py::rem(x + step, 360.0);
        left -= step;
    }
    let mut out: Vec<(i64, i64)> = if total != 0.0 { parts.iter().map(|&(s, v)| (s, (100.0 * v / total).round_ties_even() as i64)).collect() } else { Vec::new() };
    if !out.is_empty() {
        let mut big = 0;
        for (i, p) in out.iter().enumerate() {
            if p.1 > out[big].1 {
                big = i;
            }
        }
        let sum: i64 = out.iter().map(|p| p.1).sum();
        out[big].1 += 100 - sum;
    }
    out.into_iter().filter(|p| p.1 > 0).map(|(s, pc)| json!({"sign": s + 1, "name": SIGNS[s as usize], "percent": pc})).collect()
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

fn bhava_reading(c: &Ctx, house: i64, reference: usize) -> Result<Value> {
    let s = &c.s;
    let middle = s.bool("house_cusp_in_middle");
    // an arc may run past 360 degrees
    let bh: Vec<(f64, f64, f64)> = panel::bhavas(c, reference)?.iter().map(|&(a, m, e)| (py::rem(a, 360.0), py::rem(m, 360.0), py::rem(e, 360.0))).collect();
    let back = py::sum(bh.iter().map(|&(a, _, e)| py::rem(e - a, 360.0))) > 361.0;
    let (start, mid, end) = bh[(house - 1) as usize];
    let cusp = if middle { mid } else { start };
    let sign = py::index(cusp, 30.0) + 1;
    let (nak, pada) = (py::index(cusp, NAK) + 1, py::index(py::rem(cusp, NAK), NAK / 4.0) + 1);
    let names: Vec<Value> = load("nakshatras.json")?["nakshatras"].as_array().cloned().unwrap_or_default().iter().map(|x| x["name"].clone()).collect();
    let bhava_of = |ab: &str| -> i64 { house_of(c.lon(name_of(ab)), &bh) as i64 + 1 };
    let ins = graha_insights_of(c, 1)?;
    let info = |ab: &str| -> &Value { ins.iter().find(|g| g["name"] == name_of(ab)).expect("a graha's insights") };
    let by_name = |name: &str| -> Option<&Value> { ins.iter().find(|g| g["name"] == name) };
    let benefic = |ab: &str| info(ab)["natural"] == "Benefic";
    let rows = aspect_table::table(c, 1, reference)?["rows"].as_array().cloned().unwrap_or_default();
    let asp = |ab: &str| -> &Value { rows.iter().find(|r| r["body"].as_str().map(|b| b.chars().take(2).collect::<String>()) == Some(ab.to_string())).expect("a graha's row") };
    let full = s.get("aspect_full");
    let full_f = full.as_f64().unwrap_or(100.0);
    let cusp_sign = |h: i64| -> i64 {
        let b = bh[(h - 1) as usize];
        py::index(if middle { b.1 } else { b.0 }, 30.0) + 1
    };
    let lord_of = |h: i64| SIGN_LORD[(cusp_sign(h) - 1) as usize];
    let lord = lord_of(house);
    let kp = kp_sub_levels(cusp, 2)?;
    let star_lord = NAK_LORDS[((nak - 1) % 9) as usize];
    let sub_lord = *GRAHAS.iter().find(|ab| name_of(ab) == kp[1]).ok_or_else(|| Error::Internal("StopIteration".into()))?;
    let rec = bhava_record(house)?;
    let (ordn, bname) = (ORDINAL[(house - 1) as usize], format!("{} bhava", ORDINAL[(house - 1) as usize]));
    let frm = if reference == 0 {
        "the Lagna".to_string()
    } else if ["Sun", "Moon"].contains(&REFS[reference]) {
        format!("the {}", REFS[reference])
    } else {
        REFS[reference].to_string()
    };
    let where_ = |ab: &str| -> Value {
        let g = info(ab);
        json!({"graha": ab, "bhava": bhava_of(ab), "sign": g["sign_no"].as_i64().unwrap_or(0) + 1, "sign_name": g["sign"], "dignity": g["dignity"],
               "retro": c.retrograde(name_of(ab)) && ab != "Ra" && ab != "Ke", "combust": g["combust"]})
    };
    // the reference graha stands in its own 1st bhava: not an occupant of it
    let occupants: Vec<&str> = GRAHAS.iter().enumerate()
        .filter(|(i, ab)| bhava_of(ab) == house && !(reference != 0 && house == 1 && i + 1 == reference)).map(|(_, ab)| *ab).collect();
    let value_on = |ab: &str| asp(ab)["houses"][(house - 1) as usize].as_i64().unwrap_or(0);
    let mut aspects: Vec<Value> = GRAHAS.iter().filter(|ab| value_on(ab) != 0).map(|ab| {
        json!({"graha": ab, "value": value_on(ab), "benefic": if *ab != "Ra" && *ab != "Ke" { asp(ab)["benefic"].clone() } else { json!(false) }})
    }).collect();
    aspects.sort_by_key(|a| -a["value"].as_i64().unwrap_or(0));
    // three quarters of a full aspect or more (BPHS 26's 4th, 8th and 7th): what the reading and its tests count
    let seen = full_f * 0.75;
    let strong: Vec<&Value> = aspects.iter().filter(|a| a["value"].as_i64().unwrap_or(0) as f64 >= seen).collect();
    let k = rec.get("karakas").cloned().unwrap_or(Value::Null);
    let mut karakas: Vec<String> = Vec::new();
    for x in k["bphs"].as_array().into_iter().flatten().chain(k["phaladeepika"].as_array().into_iter().flatten()) {
        let x = text(x);
        if !karakas.contains(&x) {
            karakas.push(x);
        }
    }
    let bala = if reference == 0 {
        let sb = crate::shadbala::chart_shadbala(&mut swisseph::lock(), &c.birth, &c.ch, &c.cfg)?;
        let rupas = sb.bhavas[(house - 1) as usize]["rupas"].as_f64().unwrap_or(0.0);
        json!({"rupas": rupas, "percent": rupas / 7.0 * 100.0}) // as a share of the 7 rupas a bhava needs
    } else {
        Value::Null
    };
    let sav = strengths::ashtakavarga_of(c)["sav"][(sign - 1) as usize].clone();

    // BPHS 11.14-16: what makes a bhava prosper and what destroys it, tested on this chart
    let lg = info(lord);
    let age = lg["avasthas"]["Baaladi (age)"].as_str().unwrap_or("").to_string();
    let alert = lg["avasthas"]["Jaagradadi (alertness)"].as_str().unwrap_or("").to_string();
    let ben_in: Vec<&str> = occupants.iter().filter(|ab| benefic(ab)).copied().collect();
    let ben_asp: Vec<String> = strong.iter().filter(|a| a["benefic"] == true && !occupants.iter().any(|o| a["graha"] == *o)).map(|a| text(&a["graha"])).collect();
    let (lord_in, lord_asp) = (bhava_of(lord) == house, value_on(lord) as f64 >= seen);
    let mates: Vec<String> = lg["with"].as_array().into_iter().flatten().map(text).filter(|x| by_name(x).is_some()).collect();
    let with_bad: Vec<&String> = mates.iter().filter(|x| by_name(x).is_some_and(|g| g["natural"] == "Malefic")).collect();
    let short = |x: &str| x.chars().take(2).collect::<String>();
    let evil: Vec<(String, Vec<i64>)> = mates.iter().map(|x| (x.clone(), DUSTHANA_LORDS.iter().copied().filter(|&h| h != house && lord_of(h) == short(x)).collect::<Vec<_>>()))
        .filter(|(_, hs)| !hs.is_empty()).collect();
    let l = the(lord, false);
    let lcap = capital(&l);
    let awake = alert.starts_with("Jaag") || alert.starts_with("Jag");
    let first = |s: &str| s.split(" (").next().unwrap_or("").to_string();
    let joined = |v: &[&str]| v.iter().map(|x| the(x, false)).collect::<Vec<_>>().join(", ");
    let good_checks: Vec<(bool, String, &str)> = vec![
        (!ben_in.is_empty(), format!("A benefic in it: {}", joined(&ben_in)), "BPHS 11.14"),
        (!ben_asp.is_empty(), format!("A benefic aspects it: {}", ben_asp.iter().map(|x| the(x, false)).collect::<Vec<_>>().join(", ")), "BPHS 11.14"),
        (AGE_GOOD.iter().any(|a| age.starts_with(a)) || awake, format!("Its lord, {l}, is {} in age and {} in alertness", first(&age), first(&alert)), "BPHS 11.14-15"),
        (bhava_of(lord) == 10 && house != 10, format!("Its lord, {l}, is in the 10th"), "BPHS 11.15"),
        (lord_in, format!("Its lord, {l}, is in it"), "BPHS 11.16"),
        (lord_asp && !lord_in, format!("Its lord, {l}, aspects it"), "BPHS 11.16"),
    ];
    let mut checks: Vec<Value> = good_checks.into_iter().filter(|x| x.0).map(|(_, t, src)| json!({"good": true, "text": t, "source": src})).collect();
    let lb = bhava_of(lord);
    let bad: Vec<(bool, String, &str)> = vec![
        (!lord_in && !lord_asp, format!("Its lord, {l}, neither occupies nor aspects it"), "BPHS 11.16"),
        (!with_bad.is_empty(), format!("Its lord, {l}, is joined by a malefic: {}", with_bad.iter().map(|x| the(&short(x), false)).collect::<Vec<_>>().join(", ")), "BPHS 11.16"),
        (!evil.is_empty(), format!("Its lord, {l}, is joined by {}", evil.iter().map(|(x, hs)| {
            format!("{}, lord of the {}", the(&short(x), false), hs.iter().map(|h| ORDINAL[(h - 1) as usize]).collect::<Vec<_>>().join(" and "))
        }).collect::<Vec<_>>().join("; ")), "BPHS 11.16"),
        (lg["war"] == "Loses", format!("Its lord, {l}, lost a graha war"), "BPHS 11.16"),
        (AGE_BAD.iter().any(|a| age.starts_with(a)) || alert.starts_with("Sush"), format!("Its lord, {l}, is {} in age and {} in alertness", first(&age), first(&alert)),
         "BPHS 11.16"),
        ([6, 8, 12].contains(&lb) && !lord_in, format!("Its lord, {l}, is in the {}, a dusthana", ORDINAL[(lb - 1) as usize]), "BPHS 12.1-2, 23.7"),
    ];
    checks.extend(bad.into_iter().filter(|x| x.0).map(|(_, t, src)| json!({"good": false, "text": t, "source": src})));
    let mal_in: Vec<&str> = occupants.iter().filter(|ab| !benefic(ab)).copied().collect();
    if !mal_in.is_empty() && [3, 6, 10, 11].contains(&house) {
        // the upachayas: malefics in them give drive and gains in time
        checks.push(json!({"good": true, "text": format!("A malefic in an upachaya, which gives it drive: {}", joined(&mal_in)), "source": ""}));
    } else if !mal_in.is_empty() && ben_in.is_empty() && ben_asp.is_empty() {
        checks.push(json!({"good": false, "text": format!("A malefic in it, and no benefic in it or aspecting it: {}", joined(&mal_in)), "source": "BPHS 12.3, 23.7"}));
    }
    if [1, 4, 5, 7, 9].contains(&lb) && !lord_in {
        checks.push(json!({"good": true, "text": format!("Its lord, {l}, is in the {}, a kendra or trikona", ORDINAL[(lb - 1) as usize]), "source": "BPHS 12.1-2, 23.7"}));
    }
    let good = checks.iter().filter(|c| c["good"] == true).count();
    let badn = checks.len() - good;
    let word = if good > badn { "Favourable" } else if badn > good { "Afflicted" } else { "Mixed" };

    // the reading, part by part
    let mut parts: Vec<Value> = Vec::new();
    let (rb, nb, gb, ga, gr) = (table("rashi_bhava.json")?, table("nakshatra_bhava.json")?, table("graha_bhava.json")?, table("graha_aspects.json")?,
                                table("graha_rashi.json")?);
    let (si, hi) = ((sign - 1) as usize, (house - 1) as usize);
    if let Some(t) = rb {
        let r = &t["readings"][si]["houses"][hi];
        parts.push(json!({"kind": "rashi", "head": format!("{} on the {ordn} cusp", SIGNS[si]), "jiva": r["jiva"], "ajiva": r["ajiva"],
                          "notes": [format!("{lcap}, lord of {}, rules the {bname}.", SIGNS[si])], "source": "", "link": {"kind": "rashi", "n": sign}}));
    }
    if let Some(t) = nb {
        let r = &t["readings"][(nak - 1) as usize]["houses"][hi];
        let sb = bhava_of(star_lord);
        let first_note = if sb == house {
            format!("Its star lord, {}, is in this bhava itself: its results stay with its own matters.", the(star_lord, false))
        } else {
            format!("Its star lord, {}, is in the {} bhava: the {ordn}'s results come through the {}'s matters.", the(star_lord, false),
                    ORDINAL[(sb - 1) as usize], ORDINAL[(sb - 1) as usize])
        };
        let notes = vec![first_note, format!("KP sub lord of the cusp: {}, in the {}.", the(sub_lord, false), ORDINAL[(bhava_of(sub_lord) - 1) as usize])];
        parts.push(json!({"kind": "nakshatra", "head": format!("The cusp in {}, pada {pada}", text(&names[(nak - 1) as usize])), "jiva": r["jiva"],
                          "ajiva": r["ajiva"], "notes": notes, "source": "", "link": {"kind": "nakshatra", "n": nak}}));
    }
    let slokas = load("bhava_lords.json")?["slokas"].as_array().cloned().unwrap_or_default();
    let sl = slokas.iter().rev().find(|x| x["lord"] == house && x["house"] == lb).ok_or_else(|| Error::Internal(format!("KeyError: ({house}, {lb})")))?;
    let w = where_(lord);
    let mut notes = vec![format!("{lcap} is in {} ({}){}{}.", text(&w["sign_name"]), text(&w["dignity"]).to_lowercase(),
                                 if w["retro"] == true { ", retrograde" } else { "" }, if w["combust"] == true { ", combust" } else { "" })];
    if let Some(t) = gr {
        notes.push(text(&t["readings"][lord][(w["sign"].as_i64().unwrap_or(1) - 1) as usize]["text"]));
    }
    if let Some(co) = co_lord(sign) {
        notes.push(format!("{} co-owns {} and speaks for the {bname} too.", name_of(co), SIGNS[si]));
    }
    parts.push(json!({"kind": "lord", "head": format!("The {ordn} lord, {}, in the {}", name_of(lord), ORDINAL[(lb - 1) as usize]), "text": sl["text"],
                      "notes": notes, "source": format!("BPHS 24.{}", text(&sl["sloka"])), "link": {"kind": "graha", "n": lord}}));
    for ab in &occupants {
        let x = gb.map(|t| &t["readings"][*ab][hi]);
        let g = info(ab);
        let mut notes = vec![format!("{} is in {} ({}).", the(ab, true), text(&g["sign"]), text(&g["dignity"]).to_lowercase())];
        if karakas.iter().any(|k| k == ab) {
            notes.push(format!("{} is a karaka of the {bname}: the classics warn that a karaka in its own bhava can harm what it signifies there (karako bhava nashaya), though Saturn in the 8th gives a long life.", name_of(ab)));
        }
        parts.push(json!({"kind": "occupant", "head": format!("{} in the {ordn}", name_of(ab)), "text": x.map_or(json!(""), |x| x["text"].clone()), "notes": notes,
                          "source": x.map_or(json!(""), |x| x["source"].clone()), "link": {"kind": "graha", "n": ab},
                          "tone": if benefic(ab) { "good" } else { "bad" }}));
    }
    for a in &strong {
        let g = text(&a["graha"]);
        if occupants.contains(&g.as_str()) {
            continue;
        }
        let x = ga.map(|t| t["readings"][g.as_str()][hi].clone());
        // `x or ""`: a missing or empty reading is an empty text
        let x = match x {
            Some(v) if !(v.is_null() || v == "" || v == false) => v,
            _ => json!(""),
        };
        parts.push(json!({"kind": "aspect", "head": format!("{}'s aspect, {} of {} virupas", name_of(&g), a["value"], text(&full)), "text": x, "notes": [],
                          "source": "", "link": {"kind": "graha", "n": g}, "tone": if a["benefic"] == true { "good" } else { "bad" }}));
    }
    for ab in &karakas {
        if occupants.contains(&ab.as_str()) {
            continue;
        }
        let w = where_(ab);
        let wb = w["bhava"].as_i64().unwrap_or(1);
        let in_bphs = k["bphs"].as_array().is_some_and(|a| a.iter().any(|x| x == ab.as_str()));
        parts.push(json!({"kind": "karaka", "head": format!("Karaka {} in the {}", name_of(ab), ORDINAL[(wb - 1) as usize]),
                          "text": format!("{}, a natural significator of the {bname}, is in {} ({}) in the {} bhava; judge the {ordn}'s matters from it as well as from the bhava and its lord.",
                                          the(ab, true), text(&w["sign_name"]), text(&w["dignity"]).to_lowercase(), ORDINAL[(wb - 1) as usize]),
                          "notes": [], "source": if in_bphs { "BPHS 32.31-34" } else { "Phaladeepika 15.17" }, "link": {"kind": "graha", "n": ab}}));
    }
    let mut lord_rec = match where_(lord) {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    lord_rec.insert("co".into(), json!(co_lord(sign)));
    let karaka_rows: Vec<Value> = karakas.iter().map(|ab| {
        let mut m = match where_(ab) {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        m.insert("in_it".into(), json!(bhava_of(ab) == house));
        Value::Object(m)
    }).collect();
    Ok(json!({"house": house, "ref": reference, "from": frm, "name": rec.get("name"), "gloss": rec.get("gloss"), "cusp": cusp, "start": start, "end": end,
              "sign": sign, "sign_name": SIGNS[si],
              "nakshatra": {"n": nak, "name": names[(nak - 1) as usize], "pada": pada, "lord": star_lord, "lord_bhava": bhava_of(star_lord),
                            "sub_lord": sub_lord, "sub_bhava": bhava_of(sub_lord)},
              "span": span(start, end, back), "lord": lord_rec,
              "occupants": occupants.iter().map(|ab| where_(ab)).collect::<Vec<_>>(), "aspects": aspects, "full": full, "bala": bala, "sav": sav,
              "karakas": karaka_rows, "checks": checks, "verdict": {"good": good, "bad": badn, "word": word}, "parts": parts,
              "significations": rec.get("significations"), "about": rec.get("about")}))
}

/// POST /api/lore/bhava_reading: bhava `house` (1-12) from the lagna, or with `ref` from a graha (1 Sun .. 9 Ketu).
pub fn bhava_reading_route(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let int = |k: &str, lo: i64, hi: i64, default: i64| -> Result<i64> {
        match b.get(k) {
            None => Ok(default),
            Some(v) => coerce::int(v).filter(|x| (lo..=hi).contains(x)).ok_or_else(|| Error::Invalid(format!("{k}: {lo} to {hi}"))),
        }
    };
    let (house, reference) = (int("house", 1, 12, 1)?, int("ref", 0, 9, 0)?);
    let c = ctx::from_body(&b)?;
    bhava_reading(&c, house, reference as usize)
}
