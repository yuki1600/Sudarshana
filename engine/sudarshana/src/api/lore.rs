//! What the books say (server/lore.py; data/lore/README.md maps the files): GET /api/lore/nakshatra/{n},
//! /api/lore/graha/{ab}, /api/lore/rashi/{n} and /api/lore/bhava/{n}, the pop-ups of Starlight's lore panel: each
//! record as the book gives it, with what the app works out beside it (a nakshatra's padas, a rashi's stars and
//! dignities, a graha's relations and lordships, BPHS 24 on a bhava's lord) and every pairing table's row for it.

use serde_json::{json, Map, Value};

use super::domains::lore as load;
use super::Request;
use crate::error::{Error, Result};
use crate::py;

const NAK: f64 = 360.0 / 27.0;
const SIGNS: [&str; 12] = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius", "Pisces"];
const SIGN_LORD: [&str; 12] = ["Ma", "Ve", "Me", "Mo", "Su", "Me", "Ve", "Ma", "Ju", "Sa", "Sa", "Ju"];
/// a navamsa's purushartha by its sign's element: fire, earth, air, water
const AIM: [&str; 4] = ["Dharma", "Artha", "Kama", "Moksha"];
const EXALT: [(&str, f64); 7] = [("Su", 10.0), ("Mo", 33.0), ("Ma", 298.0), ("Me", 165.0), ("Ju", 95.0), ("Ve", 357.0), ("Sa", 200.0)];
pub const GRAHAS: [&str; 9] = ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
/// Ashwini's lord, Ketu, and on round the Vimshottari order
const NAK_LORDS: [&str; 9] = ["Ke", "Ve", "Su", "Mo", "Ma", "Ra", "Ju", "Sa", "Me"];
/// the signs each owns (1-12), the nodes as co-lords
const OWN: [&[i64]; 9] = [&[5], &[4], &[1, 8], &[3, 6], &[9, 12], &[2, 7], &[10, 11], &[11], &[8]];
/// moolatrikona from .. to (BPHS 3.51-54, the nodes' signs 47.34-39)
const MOOLA: [(&str, f64, f64); 9] = [("Su", 120.0, 140.0), ("Mo", 33.0, 60.0), ("Ma", 0.0, 12.0), ("Me", 165.0, 170.0), ("Ju", 240.0, 250.0),
                                      ("Ve", 180.0, 195.0), ("Sa", 300.0, 320.0), ("Ra", 60.0, 90.0), ("Ke", 240.0, 270.0)];
/// the nodes' exaltations (47.34-39; the app's default, nodal_parasara)
const NODE_EXALT: [(&str, i64); 2] = [("Ra", 2), ("Ke", 8)];

pub fn name_of(ab: &str) -> &'static str {
    match ab {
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

fn missing(what: &str) -> Error {
    Error::Internal(format!("KeyError: {what}"))
}

/// A record's copy, to add to as `dict(rec)` is.
fn record(v: &Value) -> Result<Map<String, Value>> {
    v.as_object().cloned().ok_or_else(|| missing("a lore record"))
}

/// lore._table: a combination table, or None until it is written.
pub fn table(name: &str) -> Result<Option<&'static Value>> {
    let path = std::path::Path::new(&crate::paths::get().data).join("lore").join(name);
    if !path.exists() {
        return Ok(None);
    }
    load(name).map(Some)
}

/// Python's str() of a JSON value, as an f-string writes it.
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => (if *b { "True" } else { "False" }).into(),
        v => v.to_string(),
    }
}

fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

/// lore.significations: each side and each part named (jiva_ajiva.json), empty parts left out, an item given twice once.
pub fn significations(sides: &Value) -> Result<Value> {
    let mut out = Vec::new();
    for g in list(&load("jiva_ajiva.json")?["groups"]) {
        let gid = g["id"].as_str().unwrap_or("");
        let mut parts = Vec::new();
        for p in list(&g["parts"]) {
            let pid = p["id"].as_str().unwrap_or("");
            let mut items: Vec<String> = Vec::new();
            for x in list(&sides[gid][pid]) {
                let Some(s) = x.as_str() else {
                    if x.is_null() || x == json!(false) || x == json!(0) {
                        continue;
                    }
                    return Err(Error::Internal("AttributeError: strip".into()));
                };
                let t = py::strip(s);
                if !s.is_empty() && !t.is_empty() && !items.iter().any(|i| i == t) {
                    items.push(t.to_string());
                }
            }
            if !items.is_empty() {
                parts.push(json!({"id": p["id"], "name": p["name"], "items": items}));
            }
        }
        out.push(json!({"id": g["id"], "name": g["name"], "gloss": g["gloss"], "parts": parts}));
    }
    Ok(Value::Array(out))
}

/// A whole number of 1 .. `hi` in a path, as FastAPI's int reads it; anything else that isn't plainly out of range is
/// left to the Python's own reading.
fn path_int(req: &Request, hi: i64) -> Result<i64> {
    let seg = req.path.rsplit('/').next().unwrap_or("");
    if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) || seg.len() > 18 {
        return Err(Error::NotPorted("a path's number written another way"));
    }
    let n: i64 = seg.parse().map_err(|_| Error::NotPorted("a path's number written another way"))?;
    if !(1..=hi).contains(&n) {
        return Err(Error::Invalid(format!("the path's number: 1 to {hi}")));
    }
    Ok(n)
}

/// GET /api/lore/nakshatra/{n}: nakshatra n (1 Ashwini .. 27 Revati) as the book gives it, with its four padas worked
/// out (each one's navamsa sign and lord, purushartha, vargottama, pushkara navamsa), the readings as the Lagna's, the
/// Moon's and the Sun's star, the exaltation points in it, its significations and its rows of the pairing tables.
pub fn nakshatra(req: &Request) -> Result<Value> {
    let n = path_int(req, 27)?;
    let book = load("nakshatras.json")?;
    let mut rec = record(&book["nakshatras"][(n - 1) as usize])?;
    let padas: Vec<Value> = (0..4).map(|k| {
        let mid = (n - 1) as f64 * NAK + (k as f64 + 0.5) * NAK / 4.0;
        let nav = (((n - 1) * 4 + k) % 12) as usize;
        json!({"pada": k + 1, "sign": SIGNS[nav], "lord": SIGN_LORD[nav], "aim": AIM[nav % 4], "vargottama": nav as i64 == py::index(mid, 30.0),
               "pushkara": crate::natal::pushkara_position(mid, false).0})
    }).collect();
    rec.insert("pada_facts".into(), json!(padas));
    let rd = load("nakshatra_readings.json")?;
    let mut reading: Map<String, Value> = record(&rd["readings"][(n - 1) as usize])?.into_iter().filter(|(k, _)| k != "n").collect();
    reading.insert("source".into(), rd["source"].clone());
    rec.insert("reading".into(), Value::Object(reading));
    // the deepest exaltation and debilitation points that fall in it, with their pada
    let mut dignities = Vec::new();
    for (g, lon) in EXALT {
        for (kind, x) in [("exalted", lon), ("debilitated", py::rem(lon + 180.0, 360.0))] {
            if py::index(x, NAK) + 1 == n {
                dignities.push(json!({"graha": g, "kind": kind, "pada": py::index(py::rem(x, NAK), NAK / 4.0) + 1}));
            }
        }
    }
    rec.insert("dignities".into(), json!(dignities));
    if n == 21 || n == 22 {
        rec.insert("abhijit".into(), book["abhijit"].clone());
    }
    // its living and non-living significations, with the book's body part, yoni and tree, careers and places
    let own = &load("nakshatra_significations.json")?["nakshatras"][(n - 1) as usize];
    let yoni_raw = rec.get("yoni").and_then(Value::as_str).unwrap_or("").to_string();
    // "Female Horse)": a bracket left by the book's table
    let yoni = if yoni_raw.contains('(') { yoni_raw } else { yoni_raw.trim_end_matches(')').to_string() };
    let tree = rec.get("tree").and_then(|t| t["names"].as_str()).unwrap_or("").split(',').next().unwrap_or("").to_string();
    let more: Vec<(&str, Vec<Value>)> = vec![
        ("body", vec![rec.get("body").cloned().unwrap_or(Value::Null)]),
        ("creatures", vec![json!(format!("{yoni} (its yoni)")), json!(format!("{} (its tree)", py::strip(&tree)))]),
        ("work", list(&rec.get("careers").map_or(Value::Null, |c| c["items"].clone()))),
        ("places", list(&rec.get("places").map_or(Value::Null, |c| c["items"].clone()))),
    ];
    let mut sides = Map::new();
    for side in ["jiva", "ajiva"] {
        let mut m = Map::new();
        for (k, v) in own[side].as_object().cloned().unwrap_or_default() {
            let mut items = list(&v);
            if let Some((_, extra)) = more.iter().find(|(name, _)| *name == k) {
                items.extend(extra.iter().cloned());
            }
            m.insert(k, json!(items));
        }
        sides.insert(side.into(), Value::Object(m));
    }
    rec.insert("significations".into(), significations(&Value::Object(sides))?);
    let (nb, gn) = (table("nakshatra_bhava.json")?, table("graha_nakshatra.json")?);
    rec.insert("on_bhava".into(), nb.map_or(json!([]), |t| t["readings"][(n - 1) as usize]["houses"].clone()));
    rec.insert("grahas_in".into(), match gn {
        Some(t) => json!(GRAHAS.iter().map(|g| json!({"graha": g, "text": t["readings"][g][(n - 1) as usize]})).collect::<Vec<_>>()),
        None => json!([]),
    });
    Ok(Value::Object(rec))
}

/// GET /api/lore/graha/{ab}: graha `ab` (Su .. Ke) as the classics give it, with what it rules, the bhavas it is a
/// karaka of (BPHS 32.34; Phaladeepika 15.17), its natural friends and enemies (BPHS 3.55), the BPHS slokas on it and its
/// rows of the pairing tables.
pub fn graha(req: &Request) -> Result<Value> {
    let ab = req.path.rsplit('/').next().unwrap_or("");
    let i = GRAHAS.iter().position(|g| *g == ab).ok_or_else(|| Error::Invalid("ab: Su, Mo, Ma, Me, Ju, Ve, Sa, Ra or Ke".into()))?;
    let d = load("grahas.json")?;
    let found = list(&d["grahas"]).into_iter().find(|g| g["id"] == ab).ok_or_else(|| Error::Internal("StopIteration".into()))?;
    let mut rec = record(&found)?;
    let sig = rec.get("significations").cloned().unwrap_or(Value::Null);
    rec.insert("significations".into(), significations(&sig)?);
    let row = crate::shadbala::NATURAL_RELATIONS_9[i];
    let pick = |code: i64| -> Vec<&str> { (0..9).filter(|&j| row[j] == code).map(|j| GRAHAS[j]).collect() };
    rec.insert("relations".into(), json!({"friends": pick(2), "neutral": pick(3), "enemies": pick(4)}));
    let naks: Vec<i64> = (1..28).filter(|n| NAK_LORDS[((n - 1) % 9) as usize] == ab).collect();
    rec.insert("rules".into(), json!({"signs": OWN[i], "nakshatras": naks}));
    let bh = list(&load("bhavas.json")?["bhavas"]);
    let mut karaka_of = Map::new();
    for k in ["bphs", "phaladeepika"] {
        let ns: Vec<Value> = bh.iter().filter(|b| list(&b["karakas"][k]).iter().any(|x| x == ab)).map(|b| b["n"].clone()).collect();
        karaka_of.insert(k.into(), json!(ns));
    }
    rec.insert("karaka_of".into(), Value::Object(karaka_of));
    let q = load("bphs_quotes.json")?;
    rec.insert("classics".into(), q["grahas"][ab].clone());
    rec.insert("classics_all".into(), q["grahas_all"].clone());
    rec.insert("aspects_note".into(), d["aspects_note"].clone());
    rec.insert("source".into(), d["source"].clone());
    let (gb, ga, gr, gn) = (table("graha_bhava.json")?, table("graha_aspects.json")?, table("graha_rashi.json")?, table("graha_nakshatra.json")?);
    rec.insert("in_bhava".into(), gb.map_or(json!([]), |t| t["readings"][ab].clone()));
    rec.insert("bhava_note".into(), gb.map_or(json!(""), |t| t["note"].clone()));
    rec.insert("aspect_on".into(), ga.map_or(json!([]), |t| t["readings"][ab].clone()));
    rec.insert("aspect_note".into(), ga.map_or(json!(""), |t| t["note"].clone()));
    rec.insert("in_rashi".into(), gr.map_or(json!([]), |t| t["readings"][ab].clone()));
    rec.insert("in_nakshatra".into(), gn.map_or(json!([]), |t| t["readings"][ab].clone()));
    Ok(Value::Object(rec))
}

/// lore._dignities: the grahas exalted, debilitated, in moolatrikona or in their own sign in rashi `sign` (1-12).
fn dignities(sign: i64) -> Vec<Value> {
    let round = |x: f64| x.round_ties_even() as i64;
    let mut out = Vec::new();
    for (g, lon) in EXALT {
        if py::index(lon, 30.0) + 1 == sign {
            out.push(json!({"graha": g, "kind": "exalted", "deg": round(py::rem(lon, 30.0))}));
        }
        if py::index(py::rem(lon + 180.0, 360.0), 30.0) + 1 == sign {
            out.push(json!({"graha": g, "kind": "debilitated", "deg": round(py::rem(lon, 30.0))}));
        }
    }
    for (g, s) in NODE_EXALT {
        if s == sign {
            out.push(json!({"graha": g, "kind": "exalted", "deg": null}));
        }
        if (s + 5) % 12 + 1 == sign {
            out.push(json!({"graha": g, "kind": "debilitated", "deg": null}));
        }
    }
    for (g, a, b) in MOOLA {
        if py::index(a, 30.0) + 1 == sign {
            out.push(json!({"graha": g, "kind": "moolatrikona", "deg": [round(py::rem(a, 30.0)), round(b - 30.0 * (sign - 1) as f64)]}));
        }
    }
    for (i, g) in GRAHAS.iter().enumerate() {
        if OWN[i].contains(&sign) {
            out.push(json!({"graha": g, "kind": "own", "deg": null}));
        }
    }
    out
}

/// `{"graha": g, **row}`: the graha first, the row's own keys after it (one named "graha" takes its place).
fn with_graha(g: &str, row: &Value) -> Value {
    let mut m = Map::new();
    m.insert("graha".into(), json!(g));
    if let Some(o) = row.as_object() {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

/// GET /api/lore/rashi/{n}: rashi n (1 Aries .. 12 Pisces) as the classics give it, with the nakshatras and padas in it,
/// the grahas exalted, debilitated, moolatrikona or own there, its BPHS sloka and its rows of the pairing tables.
pub fn rashi(req: &Request) -> Result<Value> {
    let n = path_int(req, 12)?;
    let d = load("rashis.json")?;
    let mut rec = record(&d["rashis"][(n - 1) as usize])?;
    let sig = rec.get("significations").cloned().unwrap_or(Value::Null);
    rec.insert("significations".into(), significations(&sig)?);
    let names: Vec<Value> = list(&load("nakshatras.json")?["nakshatras"]).iter().map(|x| x["name"].clone()).collect();
    let mut stars: Vec<(i64, Vec<i64>)> = Vec::new(); // nine padas to a rashi
    for p in (n - 1) * 9..n * 9 {
        let k = p / 4 + 1;
        match stars.iter_mut().find(|(s, _)| *s == k) {
            Some(e) => e.1.push(p % 4 + 1),
            None => stars.push((k, vec![p % 4 + 1])),
        }
    }
    rec.insert("nakshatras".into(), json!(stars.iter().map(|(k, v)| json!({"n": k, "name": names[(k - 1) as usize], "padas": v,
                                                                              "lord": NAK_LORDS[((k - 1) % 9) as usize]})).collect::<Vec<_>>()));
    rec.insert("dignities".into(), json!(dignities(n)));
    rec.insert("lord".into(), json!(SIGN_LORD[(n - 1) as usize]));
    let q = load("bphs_quotes.json")?;
    rec.insert("classics".into(), q["rashis"][n.to_string()].clone());
    rec.insert("classics_all".into(), q["rashis_all"].clone());
    rec.insert("source".into(), d["source"].clone());
    let (rb, gr) = (table("rashi_bhava.json")?, table("graha_rashi.json")?);
    rec.insert("on_bhava".into(), rb.map_or(json!([]), |t| t["readings"][(n - 1) as usize]["houses"].clone()));
    rec.insert("grahas_in".into(), match gr {
        Some(t) => json!(GRAHAS.iter().map(|g| with_graha(g, &t["readings"][g][(n - 1) as usize])).collect::<Vec<_>>()),
        None => json!([]),
    });
    Ok(Value::Object(rec))
}

/// lore.bhava: bhava n (1-12) as the classics give it, with its facts, its BPHS slokas (Ch. 11 and its own chapter), BPHS
/// 24 on its lord in each bhava and on each lord in it, and every rashi, nakshatra and graha on its cusp, in it and on it.
pub fn bhava_record(n: i64) -> Result<Map<String, Value>> {
    let d = load("bhavas.json")?;
    let mut rec = record(&d["bhavas"][(n - 1) as usize])?;
    let sig = rec.get("significations").cloned().unwrap_or(Value::Null);
    rec.insert("significations".into(), significations(&sig)?);
    let k = rec.get("karakas").cloned().unwrap_or(Value::Null);
    let names = |v: &Value| list(v).iter().map(|g| name_of(g.as_str().unwrap_or(""))).collect::<Vec<_>>().join(", ");
    let strs = |v: Option<&Value>| list(v.unwrap_or(&Value::Null)).iter().map(text).collect::<Vec<_>>().join(", ");
    let get = |key: &str| rec.get(key).map(text).unwrap_or_default();
    rec.insert("facts".into(), json!([
        {"name": "What it is", "rows": [
            {"k": "Name", "v": format!("{} ({})", get("name"), get("gloss")), "src": "BPHS 11", "tile": true},
            {"k": "Also called", "v": strs(rec.get("names")), "src": "Phaladeepika 1.10-16"},
            {"k": "Kind", "v": strs(rec.get("kinds")), "src": "BPHS 32.35-37", "tile": true},
            {"k": "Purushartha", "v": rec.get("purushartha").cloned().unwrap_or(Value::Null), "src": "", "tile": true}]},
        {"name": "Who and what", "rows": [
            {"k": "Karaka", "v": names(&k["bphs"]), "src": "BPHS 32.31-34", "tile": true},
            {"k": "Karakas, by Phaladeepika", "v": names(&k["phaladeepika"]), "src": "Phaladeepika 15.17"},
            {"k": "Limb of Kalapurusha", "v": rec.get("limb").cloned().unwrap_or(Value::Null), "src": "BPHS 4.4", "tile": true},
            {"k": "Relations", "v": strs(rec.get("relatives")), "src": "BPHS 11"}]},
    ]));
    let q = load("bphs_quotes.json")?;
    rec.insert("classics".into(), q["bhavas"][n.to_string()].clone());
    rec.insert("judge".into(), q["bhavas_judge"].clone());
    rec.insert("karaka_slokas".into(), q["bhavas_karakas"].clone());
    let lords = list(&load("bhava_lords.json")?["slokas"]);
    let src = |s: &Value| format!("BPHS 24.{}", text(&s["sloka"]));
    let from: Vec<Value> = lords.iter().filter(|s| s["lord"] == n).map(|s| json!({"house": s["house"], "text": s["text"], "source": src(s)})).collect();
    let into: Vec<Value> = lords.iter().filter(|s| s["house"] == n).map(|s| json!({"lord": s["lord"], "text": s["text"], "source": src(s)})).collect();
    rec.insert("lords".into(), json!({"from": from, "into": into}));
    rec.insert("source".into(), d["source"].clone());
    let (rb, nb, gb, ga) = (table("rashi_bhava.json")?, table("nakshatra_bhava.json")?, table("graha_bhava.json")?, table("graha_aspects.json")?);
    let col = |t: Option<&Value>| -> Value { t.map_or(json!([]), |t| json!(list(&t["readings"]).iter().map(|r| r["houses"][(n - 1) as usize].clone()).collect::<Vec<_>>())) };
    rec.insert("on_cusp".into(), json!({"rashis": col(rb), "nakshatras": col(nb)}));
    rec.insert("grahas_in".into(), match gb {
        Some(t) => json!(GRAHAS.iter().map(|g| with_graha(g, &t["readings"][g][(n - 1) as usize])).collect::<Vec<_>>()),
        None => json!([]),
    });
    rec.insert("aspects_on".into(), match ga {
        Some(t) => json!(GRAHAS.iter().map(|g| json!({"graha": g, "text": t["readings"][g][(n - 1) as usize]})).collect::<Vec<_>>()),
        None => json!([]),
    });
    Ok(rec)
}

/// GET /api/lore/bhava/{n}: a bhava's pop-up, read for no chart.
pub fn bhava(req: &Request) -> Result<Value> {
    Ok(Value::Object(bhava_record(path_int(req, 12)?)?))
}
