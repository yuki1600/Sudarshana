//! Matching two charts (service.matching_compare; core_logic/compatibility/compare.py and factors.py; docs/SOURCES.md
//! section 16): POST /api/matching/compare, the Ashta Kuta with Kuja dosha by each chart's bhavas, the similarities and
//! differences by area (rasi, navamsa, the twelve bhavas, strength), the grid of both charts with the Strengths tab's
//! avasthas, vimsopaka and vaiseshikamsa, each partner's grahas' aspects on the other's, the factors by area of life,
//! and each partner's Vimsottari periods with their ties to marriage.

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANETS};
use super::{aspect_table, body, dasa, insights, panel, strengths, tables, Request};
use crate::compat::{self as C, ordinal, NAKSHATRA_NAMES, RASI_LORDS, RASI_NAMES_EN as SIGN_NAMES};
use crate::dasa::catalogue;
use crate::error::{Error, Result};
use crate::houses::house_of;
use crate::natal::graha_dignity;
use crate::pydt::DateTime;
use crate::py;
use crate::shadbala::{self as SB, Shadbala, REQUIRED_RUPAS};

const SEVEN: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
const MALEFIC_SET: [&str; 5] = ["Sun", "Mars", "Saturn", "Rahu", "Ketu"];
/// the twelve bhavas and what each says about the marriage (BPHS 11)
const BHAVAS: [&str; 12] = ["self", "family", "courage", "home", "children", "disputes", "spouse", "longevity", "fortune", "career", "gains", "bed comforts"];
const BHAVA_NEED: f64 = 7.0;
/// natal_chart.EXALTATION and DEBILITATION's signs, by graha (the nodes in Taurus and Scorpio)
const EXALT_SIGN: [i64; 9] = [0, 1, 9, 5, 3, 11, 6, 1, 7];
const DEBIL_SIGN: [i64; 9] = [6, 7, 3, 11, 9, 5, 0, 7, 1];
const G: &str = "good";
const M: &str = "mid";
const B: &str = "bad";

fn idx(p: &str) -> usize {
    PLANETS.iter().position(|q| *q == p).unwrap_or(0)
}

fn sign_of(lon: f64) -> i64 {
    py::index(py::norm360(lon), 30.0)
}

fn house(sign: i64, from: i64) -> i64 {
    (sign - from).rem_euclid(12) + 1
}

fn apart(a: i64, b: i64) -> String {
    let (h, o) = (house(b, a), house(a, b));
    format!("{}/{}", h.min(o), h.max(o))
}

fn place_class(h: i64) -> &'static str {
    if [6, 8, 12].contains(&h) {
        "dusthana"
    } else if [1, 4, 5, 7, 9, 10].contains(&h) {
        "kendra/trikona"
    } else {
        "neutral"
    }
}

/// compare._sign_dignity: by the sign alone, for a varga.
fn sign_dignity(p: &str, sign: i64) -> &'static str {
    let i = idx(p);
    if EXALT_SIGN[i] == sign {
        "Exalted"
    } else if DEBIL_SIGN[i] == sign {
        "Debilitated"
    } else if RASI_LORDS[sign.rem_euclid(12) as usize] == p {
        "Own Sign"
    } else {
        ""
    }
}

fn who(items: &[&str]) -> String {
    if items.is_empty() { "none".into() } else { items.join(", ") }
}

fn d9(lon: f64) -> i64 {
    crate::vargas::d9(lon, 0)
}

/// Python's `%g` of the rupas a graha needs (5, 6.5).
fn g_fmt(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

fn rupas_of(sb: &Shadbala, p: &str) -> f64 {
    sb.get(p, "rupas")
}

fn bhava_rupas(sb: &Shadbala, h: i64) -> f64 {
    sb.bhavas[(h - 1) as usize]["rupas"].as_f64().unwrap_or(0.0)
}

/// One chart as the comparison reads it.
struct Chart<'a> {
    lons: [f64; 9],
    lag: f64,
    sb: &'a Shadbala,
    mars: Vec<(&'static str, i64)>,
    name: String,
}

impl Chart<'_> {
    fn lon(&self, p: &str) -> f64 {
        self.lons[idx(p)]
    }

    fn pairs(&self) -> Vec<(&'static str, f64)> {
        PLANETS.iter().map(|p| (*p, self.lon(p))).collect()
    }
}

/// compare.compare_charts
fn compare_charts(bride: &Chart, groom: &Chart, aspect_parasara: bool) -> Value {
    let (bl, gl) = (bride, groom);
    let (b_ls, g_ls) = (sign_of(bl.lag), sign_of(gl.lag));
    let mut areas: Vec<(&str, Vec<String>, Vec<String>)> = ["rasi", "navamsa", "houses", "strength"].iter().map(|k| (*k, Vec::new(), Vec::new())).collect();
    fn add(areas: &mut [(&str, Vec<String>, Vec<String>)], area: &str, same: bool, text: String) {
        let a = areas.iter_mut().find(|a| a.0 == area).expect("an area");
        if same { a.1.push(text) } else { a.2.push(text) }
    }
    let relation = |areas: &mut Vec<(&str, Vec<String>, Vec<String>)>, area: &str, what: &str, a: i64, b: i64, hard: &[&str]| {
        let pair = apart(a, b);
        let is_hard = hard.contains(&pair.as_str());
        let text = format!("{what}: {} / {}, {pair} from each other{}", SIGN_NAMES[a as usize], SIGN_NAMES[b as usize], if is_hard { " (hard)" } else { "" });
        add(areas, area, !is_hard, text);
    };
    // Rasi (D-1)
    relation(&mut areas, "rasi", "Lagnas", b_ls, g_ls, &["6/8", "2/12"]);
    relation(&mut areas, "rasi", "Moon signs", sign_of(bl.lon("Moon")), sign_of(gl.lon("Moon")), &["6/8", "2/12", "5/9"]); // 5/9 Moons: Bhakoota dosha
    for p in PLANETS {
        let (bh, gh) = (house(sign_of(bl.lon(p)), b_ls), house(sign_of(gl.lon(p)), g_ls));
        let line = if bh == gh { format!("Both {p} in the {} bhava", ordinal(bh)) } else { format!("{p}: girl {} / boy {} bhava", ordinal(bh), ordinal(gh)) };
        add(&mut areas, "rasi", bh == gh, line);
        if sign_of(bl.lon(p)) == sign_of(gl.lon(p)) && p != "Moon" {
            add(&mut areas, "rasi", true, format!("Both {p} in {}", SIGN_NAMES[sign_of(bl.lon(p)) as usize]));
        }
    }
    let (b_ll, g_ll) = (RASI_LORDS[b_ls as usize], RASI_LORDS[g_ls as usize]);
    if b_ll == g_ll {
        add(&mut areas, "rasi", true, format!("Same lagna lord ({b_ll})"));
    } else {
        let (r1, r2) = (crate::aspects::natural_relationship(b_ll, g_ll), crate::aspects::natural_relationship(g_ll, b_ll));
        let line = format!("Lagna lords {b_ll} (girl) and {g_ll} (boy): {} / {}", r1.to_lowercase(), r2.to_lowercase());
        add(&mut areas, "rasi", r1 != "Enemy" && r2 != "Enemy", line);
        // the lagna lords 3-11 from each other, by their signs
        if apart(sign_of(bl.lon(b_ll)), sign_of(gl.lon(g_ll))) == "3/11" {
            add(&mut areas, "rasi", true, "Lagna lords sit 3/11 from each other".into());
        }
    }
    // one's lagna, Moon or Venus in the other's 7th house
    let mut overlay = Vec::new();
    for (w, other, ch, o_ls) in [("Girl", "boy", bl, g_ls), ("Boy", "girl", gl, b_ls)] {
        for (name, lon) in [("Lagna", ch.lag), ("Moon", ch.lon("Moon")), ("Venus", ch.lon("Venus"))] {
            if house(sign_of(lon), o_ls) == 7 {
                overlay.push(format!("{w}'s {name} falls in the {other}'s 7th bhava"));
            }
        }
    }
    let none_overlay = overlay.is_empty();
    for o in overlay {
        add(&mut areas, "rasi", true, o);
    }
    if none_overlay {
        add(&mut areas, "rasi", false, "Neither's Lagna, Moon or Venus falls in the other's 7th bhava".into());
    }
    // the spouse karakas: the boy's Venus, the girl's Jupiter
    let (kv, kj) = (house(sign_of(gl.lon("Venus")), g_ls), house(sign_of(bl.lon("Jupiter")), b_ls));
    let (cv, cj) = (place_class(kv), place_class(kj));
    add(&mut areas, "rasi", cv != "dusthana" && cj != "dusthana",
        format!("Spouse karakas: boy's Venus in {} ({cv}), girl's Jupiter in {} ({cj})", ordinal(kv), ordinal(kj)));
    // Mangala (Kuja) dosha from Lagna, Moon, Venus
    let b_kuja = C::kuja_dosha(&bl.pairs(), bl.lag, Some(bl.mars.as_slice()), aspect_parasara);
    let g_kuja = C::kuja_dosha(&gl.pairs(), gl.lag, Some(gl.mars.as_slice()), aspect_parasara);
    let mars = |k: &Value| -> String {
        let sources: Vec<String> = k["affliction_sources"].as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        let hs = |x: &str| k["houses"][x].as_i64().unwrap_or(0);
        let r: Vec<String> = ["Venus", "Moon", "Lagna"].iter().filter(|x| sources.contains(&format!("{x} (Bhava {})", hs(x)))).enumerate()
            .map(|(i, x)| if i == 0 { format!("{} bhava from {x}", ordinal(hs(x))) } else { format!("{} from {x}", ordinal(hs(x))) }).collect();
        if r.is_empty() {
            "none".into()
        } else {
            format!("Mars {}{}", r.join(", "), if k["is_cancelled"] == true { " (cancelled)" } else { "" })
        }
    };
    let active = |k: &Value| k["has_kuja_dosha"] == true && k["is_cancelled"] != true;
    let (b_act, g_act) = (active(&b_kuja), active(&g_kuja));
    if b_act && g_act {
        add(&mut areas, "rasi", true, format!("Mangala dosha in both: girl {} / boy {}", mars(&b_kuja), mars(&g_kuja)));
    } else if b_act || g_act {
        add(&mut areas, "rasi", false, format!("Mangala dosha in one: girl {} / boy {}", mars(&b_kuja), mars(&g_kuja)));
    } else if b_kuja["has_kuja_dosha"] == true || g_kuja["has_kuja_dosha"] == true {
        add(&mut areas, "rasi", true, format!("No Mangala dosha left in either: girl {} / boy {}", mars(&b_kuja), mars(&g_kuja)));
    } else {
        add(&mut areas, "rasi", true, "Neither has Mangala dosha".into());
    }
    let notes = json!([{"kind": "kuja", "bride": b_kuja, "groom": g_kuja},
                       {"kind": "moon_separation", "houses": house(sign_of(gl.lon("Moon")), sign_of(bl.lon("Moon")))}]);

    // Navamsa (D-9)
    let (b_d9, g_d9) = (d9(bl.lag), d9(gl.lag));
    relation(&mut areas, "navamsa", "Navamsa lagnas", b_d9, g_d9, &["6/8", "2/12"]);
    for p in PLANETS {
        let (bh, gh) = (house(d9(bl.lon(p)), b_d9), house(d9(gl.lon(p)), g_d9));
        let line = if bh == gh { format!("Both {p} in the {} bhava", ordinal(bh)) } else { format!("{p}: girl {} / boy {} bhava", ordinal(bh), ordinal(gh)) };
        add(&mut areas, "navamsa", bh == gh, line);
    }
    for (what, lh) in [("lagna lord", 1), ("7th lord", 7)] {
        let (bo, go) = (RASI_LORDS[((b_d9 + lh - 1).rem_euclid(12)) as usize], RASI_LORDS[((g_d9 + lh - 1).rem_euclid(12)) as usize]);
        let (bh, gh) = (house(d9(bl.lon(bo)), b_d9), house(d9(gl.lon(go)), g_d9));
        let (bc, gc) = (place_class(bh), place_class(gh));
        let tail = if bc == gc { format!(" (both {bc})") } else { format!(" ({bc} / {gc})") };
        add(&mut areas, "navamsa", bc == gc, format!("D-9 {what}: girl {bo} in {}, boy {go} in {}{tail}", ordinal(bh), ordinal(gh)));
    }
    let bv: Vec<&str> = PLANETS.iter().filter(|p| d9(bl.lon(p)) == sign_of(bl.lon(p))).copied().collect();
    let gv: Vec<&str> = PLANETS.iter().filter(|p| d9(gl.lon(p)) == sign_of(gl.lon(p))).copied().collect();
    let both: Vec<&str> = bv.iter().filter(|p| gv.contains(p)).copied().collect();
    if !both.is_empty() {
        add(&mut areas, "navamsa", true, format!("Both vargottama: {}", both.join(", ")));
    }
    let only_b: Vec<&str> = bv.iter().filter(|p| !gv.contains(p)).copied().collect();
    let only_g: Vec<&str> = gv.iter().filter(|p| !bv.contains(p)).copied().collect();
    if !only_b.is_empty() || !only_g.is_empty() {
        add(&mut areas, "navamsa", false, format!("Vargottama only in one: girl {} / boy {}", who(&only_b), who(&only_g)));
    }
    let (dv, dj) = (sign_dignity("Venus", d9(gl.lon("Venus"))), sign_dignity("Jupiter", d9(bl.lon("Jupiter"))));
    let word = |d: &str| if d.is_empty() { "in an ordinary sign".to_string() } else { d.to_lowercase() };
    add(&mut areas, "navamsa", dv != "Debilitated" && dj != "Debilitated", format!("Spouse karakas: boy's Venus {}, girl's Jupiter {}", word(dv), word(dj)));

    // the twelve bhavas, from each lagna
    for h in 1..=12i64 {
        let about = BHAVAS[(h - 1) as usize];
        let tag = format!("{} ({about})", ordinal(h));
        let (bo, go) = (RASI_LORDS[((b_ls + h - 1).rem_euclid(12)) as usize], RASI_LORDS[((g_ls + h - 1).rem_euclid(12)) as usize]);
        let (bh, gh) = (house(sign_of(bl.lon(bo)), b_ls), house(sign_of(gl.lon(go)), g_ls));
        let (bc, gc) = (place_class(bh), place_class(gh));
        let tail = if bc == gc { format!(" (both {bc})") } else { format!(" ({bc} / {gc})") };
        add(&mut areas, "houses", bc == gc, format!("{tag} lord: girl {bo} in {}, boy {go} in {}{tail}", ordinal(bh), ordinal(gh)));
        let b_in: Vec<&str> = PLANETS.iter().filter(|p| house(sign_of(bl.lon(p)), b_ls) == h).copied().collect();
        let g_in: Vec<&str> = PLANETS.iter().filter(|p| house(sign_of(gl.lon(p)), g_ls) == h).copied().collect();
        if !b_in.is_empty() || !g_in.is_empty() {
            let (bm, gm) = (b_in.iter().any(|p| MALEFIC_SET.contains(p)), g_in.iter().any(|p| MALEFIC_SET.contains(p)));
            add(&mut areas, "houses", bm == gm && b_in.is_empty() == g_in.is_empty(), format!("{tag} holds: girl {} / boy {}", who(&b_in), who(&g_in)));
        }
        // Bhava Bala against its 7 rupas
        let (br, gr) = (bhava_rupas(bl.sb, h), bhava_rupas(gl.sb, h));
        let strong = |r: f64| if r >= BHAVA_NEED { "strong" } else { "weak" };
        let same = strong(br) == strong(gr);
        add(&mut areas, "houses", same, format!("{tag} bala: girl {:.0}%, boy {:.0}% of 7 rupas{}", br / BHAVA_NEED * 100.0, gr / BHAVA_NEED * 100.0,
                                                if same { format!(" (both {})", strong(br)) } else { String::new() }));
    }

    // graha strength: shadbala against its required rupas, and dignity in the rasi and navamsa
    for (i, p) in SEVEN.iter().enumerate() {
        let (br, gr) = (rupas_of(bl.sb, p), rupas_of(gl.sb, p));
        let (bs, gs) = (br >= REQUIRED_RUPAS[i], gr >= REQUIRED_RUPAS[i]);
        let nums = format!("{br:.1} / {gr:.1} rupas, needs {}", g_fmt(REQUIRED_RUPAS[i]));
        let sw = |s: bool| if s { "strong" } else { "weak" };
        if bs == gs {
            add(&mut areas, "strength", true, format!("{p} {} in both ({nums})", sw(bs)));
        } else {
            add(&mut areas, "strength", false, format!("{p}: girl {}, boy {} ({nums})", sw(bs), sw(gs)));
        }
    }
    let plain = |d: &'static str| if d == "General Sign" || d == "Neutral" { "" } else { d };
    for p in PLANETS {
        for (chart, b_dig, g_dig) in [("rasi", plain(graha_dignity(p, bl.lon(p))), plain(graha_dignity(p, gl.lon(p)))),
                                      ("navamsa", sign_dignity(p, d9(bl.lon(p))), sign_dignity(p, d9(gl.lon(p))))] {
            if b_dig.is_empty() && g_dig.is_empty() {
                continue;
            }
            if b_dig == g_dig {
                add(&mut areas, "strength", true, format!("{p} {} in both {chart} charts", b_dig.to_lowercase()));
            } else {
                let o = |d: &str| if d.is_empty() { "ordinary".to_string() } else { d.to_lowercase() };
                add(&mut areas, "strength", false, format!("{p} in {chart}: girl {} / boy {}", o(b_dig), o(g_dig)));
            }
        }
    }

    // one chart's places for the grids
    let side = |ch: &Chart| -> Value {
        let (ls, l9) = (sign_of(ch.lag), d9(ch.lag));
        let mut planets = Map::new();
        let mut houses_of: Vec<(String, i64)> = Vec::new();
        for p in PLANETS {
            let lon = ch.lon(p);
            let i = idx(p);
            let h = house(sign_of(lon), ls);
            houses_of.push((p.to_string(), h));
            let nature = |l: i64| if i < 7 { json!(insights::functional_nature(l, i + 1).0) } else { Value::Null };
            planets.insert(p.to_string(), json!({"lon": py::round(py::norm360(lon), 4), "sign": sign_of(lon), "house": h, "d9_sign": d9(lon),
                                                 "d9_house": house(d9(lon), l9), "dignity": plain(graha_dignity(p, lon)), "d9_dignity": sign_dignity(p, d9(lon)),
                                                 "rupas": if i < 7 { json!(rupas_of(ch.sb, p)) } else { Value::Null }, "nature": nature(ls), "d9_nature": nature(l9)}));
        }
        let mut sorted: Vec<f64> = ch.sb.bhavas.iter().map(|b| b["rupas"].as_f64().unwrap_or(0.0)).collect();
        sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let houses: Vec<Value> = (1..=12i64).map(|h| {
            let lord = RASI_LORDS[((ls + h - 1).rem_euclid(12)) as usize];
            let r = bhava_rupas(ch.sb, h);
            json!({"house": h, "lord": lord, "lord_house": house(sign_of(ch.lon(lord)), ls),
                   "holds": houses_of.iter().filter(|(_, x)| *x == h).map(|(p, _)| p.clone()).collect::<Vec<_>>(),
                   "rank": 1 + sorted.iter().position(|x| *x == r).unwrap_or(0), "rupas": py::round(r, 2)})
        }).collect();
        json!({"lagna": ls, "lagna_lon": py::round(py::norm360(ch.lag), 4), "d9_lagna": l9, "planets": planets, "houses": houses})
    };
    let mut girl = side(bl);
    girl["kuja"] = b_kuja.clone();
    let mut boy = side(gl);
    boy["kuja"] = g_kuja.clone();
    let need: Map<String, Value> = SEVEN.iter().zip(REQUIRED_RUPAS).map(|(p, r)| (p.to_string(), json!(r))).collect();
    let grid = json!({"bodies": PLANETS, "girl": girl, "boy": boy, "need": need, "about": BHAVAS});
    // every line, so the area card's "n alike, m differ" is what the key points list; Mangala dosha leads
    let mut areas_json = Map::new();
    let (mut sim, mut diff) = (Vec::new(), Vec::new());
    for (k, same, dif) in &areas {
        let mut key: Vec<Value> = same.iter().map(|t| json!({"text": t, "same": true})).chain(dif.iter().map(|t| json!({"text": t, "same": false}))).collect();
        key.sort_by_key(|x| !x["text"].as_str().unwrap_or("").contains("Mangala dosha"));
        areas_json.insert(k.to_string(), json!({"same": same, "diff": dif, "key": key}));
        sim.extend(same.iter().cloned());
        diff.extend(dif.iter().cloned());
    }
    let (bp, gp) = (bl.pairs(), gl.pairs());
    let bs = C::Side { moon: bl.lon("Moon"), chart: Some((&bp, bl.lag)), mars_bhavas: Some(bl.mars.as_slice()), aspect_parasara, name: Some(&bl.name) };
    let gs = C::Side { moon: gl.lon("Moon"), chart: Some((&gp, gl.lag)), mars_bhavas: Some(gl.mars.as_slice()), aspect_parasara, name: Some(&gl.name) };
    let mut m = C::horoscope_matching(&bs, &gs);
    let moon = |ch: &Chart| {
        let x = py::norm360(ch.lon("Moon"));
        (py::index(x, 360.0 / 27.0) as usize, (py::index(x, 10.0 / 3.0)).rem_euclid(4) as usize)
    };
    let ((bn, bpd), (gn, gpd)) = (moon(bl), moon(gl));
    let score = C::pada_match_points(bn, bpd, gn, gpd, false);
    m["pada_score"] = json!(score);
    m["pada_level"] = json!(C::pada_match_level(score));
    m["bride_nak"] = json!(bn);
    m["bride_pada"] = json!(bpd);
    m["groom_nak"] = json!(gn);
    m["groom_pada"] = json!(gpd);
    json!({"match": m, "areas": areas_json, "grid": grid, "similarities": sim, "differences": diff, "notes": notes,
           "bride_moon": {"nakshatra": bn, "pada": bpd + 1, "name": NAKSHATRA_NAMES[bn]},
           "groom_moon": {"nakshatra": gn, "pada": gpd + 1, "name": NAKSHATRA_NAMES[gn]}})
}

// ---------------------------------------------------------------------------------------------------------------------
// The factors by area of life (factors.py)
// ---------------------------------------------------------------------------------------------------------------------

/// A Vimsottari mahadasa: its lord, start, end and antardasas (lord, start, end).
type Md = (String, DateTime, DateTime, Vec<(String, DateTime, DateTime)>);

/// One partner's chart as the factors read it (service._match_side).
struct Side {
    who: &'static str,
    lons: [f64; 9],
    ls: i64,
    sb: Shadbala,
    d9: [i64; 10],
    d7: [i64; 10],
    ul: i64,
    dk: String,
    kuja: Value,
    periods: Vec<Md>,
    now: DateTime,
}

fn score(t: Option<&str>) -> Option<i64> {
    match t {
        Some(G) => Some(2),
        Some(M) => Some(1),
        Some(B) => Some(0),
        _ => None,
    }
}

/// The tones' average: good from 1.5 (of 2), middling from 0.75, else bad; None when none has a tone.
fn mix(tones: &[Option<&'static str>]) -> Option<&'static str> {
    let v: Vec<i64> = tones.iter().filter_map(|t| score(*t)).collect();
    if v.is_empty() {
        return None;
    }
    let m = v.iter().sum::<i64>() as f64 / v.len() as f64;
    Some(if m >= 1.5 { G } else if m >= 0.75 { M } else { B })
}

fn place_tone(h: i64) -> Option<&'static str> {
    if [6, 8, 12].contains(&h) {
        Some(B)
    } else if [1, 4, 5, 7, 9, 10].contains(&h) {
        Some(G)
    } else {
        None
    }
}

fn dignity_tone(d: &str) -> Option<&'static str> {
    if d == "Debilitated" {
        Some(B)
    } else if ["Exalted", "Moolatrikona", "Own Sign"].contains(&d) {
        Some(G)
    } else {
        None
    }
}

/// A strength as a share of its minimum: good from 100%, middling from 85% (convention), weak below.
fn strength_tone(pct: Option<i64>) -> Option<&'static str> {
    pct.map(|p| if p >= 100 { G } else if p >= 85 { M } else { B })
}

fn occupants_tone(holds: &[&str]) -> Option<&'static str> {
    if holds.is_empty() {
        return None;
    }
    let bad = holds.iter().filter(|p| MALEFIC_SET.contains(p)).count();
    Some(if bad == holds.len() { B } else if bad > 0 { M } else { G })
}

fn tone_json(t: Option<&str>) -> Value {
    t.map_or(Value::Null, |t| json!(t))
}

/// factors.cell: {text, tone, hint} and the cell's parts.
fn cell(text: impl Into<String>, tone: Option<&str>, hint: impl Into<String>, parts: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    m.insert("text".into(), json!(text.into()));
    m.insert("tone".into(), tone_json(tone));
    m.insert("hint".into(), json!(hint.into()));
    for (k, v) in parts {
        m.insert(k.into(), v);
    }
    Value::Object(m)
}

fn tone_of(c: &Value) -> Option<&'static str> {
    match c["tone"].as_str() {
        Some("good") => Some(G),
        Some("mid") => Some(M),
        Some("bad") => Some(B),
        _ => None,
    }
}

/// Together, for a factor each chart has: both good, both weak, or one making up for the other (convention).
fn carry(a: Option<&str>, b: Option<&str>) -> Value {
    if a.is_none() && b.is_none() {
        return cell("", None, "", vec![]);
    }
    let (sa, sb) = (score(a).unwrap_or(1), score(b).unwrap_or(1));
    if sa == 2 && sb == 2 {
        return cell("both good", Some(G), "", vec![]);
    }
    if sa == 0 && sb == 0 {
        return cell("both weak", Some(B), "", vec![]);
    }
    if (sa, sb) == (0, 2) || (sa, sb) == (2, 0) {
        return cell(format!("{} carries it", if sa == 2 { "girl" } else { "boy" }), Some(M), "Strong in one chart, weak in the other: the stronger makes up for it", vec![]);
    }
    if sa + sb == 3 {
        return cell("good", Some(G), "", vec![]);
    }
    if sa == 1 && sb == 1 {
        return cell("middling", Some(M), "", vec![]);
    }
    cell(format!("{} weak", if sa == 0 { "girl" } else { "boy" }), Some(B), "", vec![])
}

/// Together, for a factor read in one chart only.
fn alone(t: Option<&'static str>) -> Value {
    let text = match t {
        Some(G) => "good",
        Some(M) => "middling",
        Some(B) => "weak",
        _ => "",
    };
    cell(text, t, "", vec![])
}

fn ab(p: &str) -> String {
    p.chars().take(2).collect()
}

impl Side {
    fn lon(&self, p: &str) -> Result<f64> {
        PLANETS.iter().position(|q| *q == p).map(|i| self.lons[i]).ok_or_else(|| Error::Internal(format!("KeyError: '{p}'")))
    }

    fn sign(&self, p: &str) -> Result<i64> {
        if p == "Lagna" { Ok(self.ls) } else { Ok(sign_of(self.lon(p)?)) }
    }

    fn house(&self, p: &str) -> Result<i64> {
        Ok(house(self.sign(p)?, self.ls))
    }

    fn lord(&self, h: i64) -> &'static str {
        RASI_LORDS[((self.ls + h - 1).rem_euclid(12)) as usize]
    }

    fn holds(&self, h: i64) -> Result<Vec<&'static str>> {
        let mut out = Vec::new();
        for p in PLANETS {
            if self.house(p)? == h {
                out.push(p);
            }
        }
        Ok(out)
    }

    fn need(p: &str) -> Option<f64> {
        SEVEN.iter().position(|q| *q == p).map(|i| REQUIRED_RUPAS[i])
    }

    /// Shadbala as a share of the rupas the graha needs (BPHS 27.32-36).
    fn pct(&self, p: &str) -> Option<i64> {
        Self::need(p).map(|n| (rupas_of(&self.sb, p) / n * 100.0).round_ties_even() as i64)
    }

    fn bhava_pct(&self, h: i64) -> Option<i64> {
        Some((bhava_rupas(&self.sb, h) / BHAVA_NEED * 100.0).round_ties_even() as i64)
    }

    fn dignity(&self, p: &str) -> Result<&'static str> {
        let d = graha_dignity(p, self.lon(p)?);
        Ok(if d == "General Sign" || d == "Neutral" { "" } else { d })
    }

    /// A graha's bhava, dignity and strength: "Ve 6th, own sign · 84%".
    fn graha(&self, p: &str, label: &str) -> Result<Value> {
        let (h, d, pc) = (self.house(p)?, self.dignity(p)?, self.pct(p));
        let g = if label.is_empty() { ab(p) } else { label.to_string() };
        let mut text = format!("{g} {}", ordinal(h));
        if dignity_tone(d).is_some() {
            text += &format!(", {}", d.to_lowercase());
        }
        if let Some(pc) = pc {
            text += &format!(" · {pc}%");
        }
        let tone = mix(&[place_tone(h), dignity_tone(d), strength_tone(pc)]);
        let rupas = match (pc, Self::need(p)) {
            (Some(pc), Some(n)) => format!(", Shadbala {:.2} of the {} rupas it needs ({pc}%)", rupas_of(&self.sb, p), g_fmt(n)),
            _ => String::new(),
        };
        let s = SIGN_NAMES[self.sign(p)? as usize];
        Ok(cell(text, tone, format!("{p} in the {} bhava, in {s}{rupas}", ordinal(h)),
                vec![("g", json!(g)), ("h", json!(h)), ("s", json!(s)), ("dig", json!(if dignity_tone(d).is_some() { d } else { "" })), ("pct", json!(pc))]))
    }

    /// A bhava's strength, who is in it, and where its lord sits: "86% · Sa · lord Ju 9th".
    fn bhava(&self, h: i64, with_lord: bool) -> Result<Value> {
        let (pc, holds, lo) = (self.bhava_pct(h), self.holds(h)?, self.lord(h));
        let lh = self.house(lo)?;
        let mut parts: Vec<String> = Vec::new();
        if let Some(pc) = pc {
            parts.push(format!("{pc}%"));
        }
        if !holds.is_empty() {
            parts.push(holds.iter().map(|p| ab(p)).collect::<Vec<_>>().join(" "));
        }
        if with_lord {
            parts.push(format!("lord {} {}", ab(lo), ordinal(lh)));
        }
        let tone = mix(&[strength_tone(pc), occupants_tone(&holds), if with_lord { place_tone(lh) } else { None }]);
        let sign = SIGN_NAMES[((self.ls + h - 1).rem_euclid(12)) as usize];
        let mut hint = format!("{} bhava in {sign}", ordinal(h));
        if let Some(pc) = pc {
            hint += &format!(": Bhava Bala {:.2} of the 7 rupas it needs ({pc}%)", bhava_rupas(&self.sb, h));
        }
        hint += &if holds.is_empty() { "; empty".to_string() } else { format!("; holds {}", holds.join(", ")) };
        if with_lord {
            hint += &format!("; its lord {lo} in the {}", ordinal(lh));
        }
        let mut cp = vec![("pct", json!(pc)), ("s", json!(sign)), ("holds", json!(holds.iter().map(|p| ab(p)).collect::<Vec<_>>()))];
        if with_lord {
            cp.push(("lord", json!({"g": ab(lo), "h": lh})));
        }
        Ok(cell(parts.join(" · "), tone, hint, cp))
    }

    /// A dasa lord by its functional nature for the lagna (Laghu Parasari): benefic or yogakaraka good, malefic bad.
    fn nature(&self, p: &str) -> Option<&'static str> {
        let c = SEVEN.iter().position(|q| *q == p).map_or("", |i| insights::functional_nature(self.ls, i + 1).0);
        Some(if c == "Functional Benefic" || c == "Yogakaraka" { G } else if c == "Functional Malefic" { B } else { M })
    }

    /// Papa samya: each of Su Ma Sa Ra Ke in the 1st, 2nd, 4th, 7th, 8th or 12th from Venus, the Moon and the Lagna, a point.
    fn papa(&self) -> Result<(usize, Vec<(&'static str, &'static str, Vec<String>)>)> {
        let refs = [("Venus", "Ve", self.sign("Venus")?), ("Moon", "Mo", self.sign("Moon")?), ("Lagna", "As", self.ls)];
        let mut by = Vec::new();
        for (n, a, r) in refs {
            let mut hs = Vec::new();
            for q in MALEFIC_SET {
                let h = house(self.sign(q)?, r);
                if [1, 2, 4, 7, 8, 12].contains(&h) {
                    hs.push(format!("{} {}", ab(q), ordinal(h)));
                }
            }
            by.push((n, a, hs));
        }
        Ok((by.iter().map(|x| x.2.len()).sum(), by))
    }
}

/// A factor's row: "together" the pair's tone; "pair" marks one read from the two charts at once.
fn row(key: &str, factor: &str, girl: Value, boy: Value, together: Option<Value>, rule: &str, about: &str) -> Value {
    let pair = together.is_some() && !girl["text"].as_str().unwrap_or("").is_empty() && !boy["text"].as_str().unwrap_or("").is_empty();
    let together = together.unwrap_or_else(|| carry(tone_of(&girl), tone_of(&boy)));
    json!({"key": key, "factor": factor, "about": about, "girl": girl, "boy": boy, "together": together, "pair": pair, "rule": rule})
}

fn with_pair(mut r: Value, pair: bool) -> Value {
    r["pair"] = json!(pair);
    r
}

fn doshas(g: &Side, b: &Side) -> Result<Vec<Value>> {
    let kuja_from = |s: &Side| -> Value {
        // Mars's bhava counted from Venus, the Moon and the Lagna in one line; red when any is the 1st, 2nd, 4th, 7th, 8th or 12th
        let hs = &s.kuja["houses"];
        let refs: Vec<(&str, &str, i64)> = [("Venus", "Ve"), ("Moon", "Mo"), ("Lagna", "As")].iter()
            .filter_map(|(r, a)| hs[*r].as_i64().filter(|h| *h != 0).map(|h| (*r, *a, h))).collect();
        if refs.is_empty() {
            return cell("", None, "", vec![]);
        }
        let basis = if s.kuja["basis"] == "bhava" { "by the bhava cusps" } else { "by sign" };
        let kuja_h = [1, 2, 4, 7, 8, 12];
        let hit: Vec<String> = refs.iter().filter(|x| kuja_h.contains(&x.2)).map(|(r, _, h)| format!("the {} from {r}", ordinal(*h))).collect();
        let text = refs.iter().map(|(_, a, h)| format!("{a} – {}", ordinal(*h))).collect::<Vec<_>>().join(" · ");
        let hint = format!("Mars {basis}: {}", if hit.is_empty() { "in none of the 1st, 2nd, 4th, 7th, 8th or 12th".to_string() } else { format!("in {}", hit.join(" and ")) });
        let parts: Vec<Value> = refs.iter().map(|(_, a, h)| json!({"text": format!("{a} – {}", ordinal(*h)), "tone": if kuja_h.contains(h) { B } else { G }})).collect();
        cell(text, Some(if hit.is_empty() { G } else { B }), hint, vec![("parts", json!(parts))])
    };
    let kuja_cancelled = |s: &Side| -> Value {
        let k = &s.kuja;
        if k["has_kuja_dosha"] != true {
            return cell("no dosha", Some(G), "Mars in none of the 1st, 2nd, 4th, 7th, 8th or 12th from the Lagna, the Moon or Venus", vec![]);
        }
        if k["is_cancelled"] == true {
            let why: Vec<Value> = k["cancel"].as_array().into_iter().flatten().map(|c| match c["kind"].as_str() {
                Some("dignity") => json!({"text": if c["dig"] == "Exalted" { "Ma exalted" } else { "Ma in" }, "tone": null, "dig": c["dig"]}),
                Some("yuti") => json!({"text": format!("Ju conjunct {}°", c["deg"]), "tone": null}),
                Some("drishti") => json!({"text": format!("Ju aspect {}%", c["pct"]), "tone": null}),
                _ => json!({"text": c["text"].as_str().unwrap_or("").replace("Mars in ", "Ma in "), "tone": null}),
            }).collect();
            let cancellations: Vec<String> = k["cancellations"].as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
            let mut parts = vec![json!({"text": "yes", "tone": G})];
            parts.extend(why);
            return cell("yes", Some(G), format!("Cancelled: {}", cancellations.join("; ")), vec![("parts", json!(parts))]);
        }
        cell("no", Some(B), "Kuja dosha, not cancelled", vec![])
    };
    let active = |s: &Side| s.kuja["has_kuja_dosha"] == true && s.kuja["is_cancelled"] != true;
    let (ga, ba) = (active(g), active(b));
    let kt = if ga && ba {
        cell("balanced", Some(G), "Both have it: one cancels the other", vec![])
    } else if !(ga || ba) {
        cell("none", Some(G), "", vec![])
    } else {
        cell(format!("only the {}", if ga { "girl" } else { "boy" }), Some(B), "One has an active dosha and the other has none", vec![])
    };
    let (gp, gl) = g.papa()?;
    let (bp, bl) = b.papa()?;
    let papa = |n: usize, by: &[(&str, &str, Vec<String>)]| -> Value {
        let parts_of: Vec<String> = by.iter().filter(|x| !x.2.is_empty()).map(|(r, _, h)| format!("from {r}: {}", h.join(", "))).collect();
        let hint = if parts_of.is_empty() { "No malefic in those bhavas from any of the three".to_string() } else { parts_of.join("; ") };
        let mut parts = vec![json!({"text": n.to_string(), "tone": null})];
        parts.extend(by.iter().map(|(_, a, h)| json!({"text": format!("{a} – {}", h.len()), "tone": if h.is_empty() { G } else { B }})));
        cell(n.to_string(), None, hint, vec![("parts", json!(parts))])
    };
    let d = gp as i64 - bp as i64;
    let papa_t = if d <= 0 {
        cell("boy's at least the girl's", Some(G), "", vec![])
    } else {
        cell(format!("girl's {d} more"), Some(if d <= 2 { M } else { B }), "The boy's malefic points should be at least the girl's", vec![])
    };
    Ok(vec![
        // shown, not judged: the Cancelled row carries the verdict
        with_pair(row("kuja_ref", "Kuja – wrt ref", kuja_from(g), kuja_from(b), Some(cell("", None, "", vec![])),
                      "Mars's bhava from Venus, the Moon and the Lagna: the 1st, 2nd, 4th, 7th, 8th or 12th from any gives Kuja dosha", "Mars from Ve, Mo, As"), false),
        row("kuja", "Kuja · cancelled", kuja_cancelled(g), kuja_cancelled(b), Some(kt),
            "Mars in its own sign or exalted, Jupiter with it or aspecting it, or Mars in certain signs in those bhavas cancels it; both having it balances",
            "undone, and by what"),
        row("papa", "Papa samya", papa(gp, &gl), papa(bp, &bl), Some(papa_t),
            "A point for each of Su Ma Sa Ra Ke in the 1st, 2nd, 4th, 7th, 8th or 12th from Venus, the Moon and the Lagna; the boy's total should be at least the girl's",
            "malefics from Ve, Mo, As"),
    ])
}

fn mind(g: &Side, b: &Side) -> Result<Vec<Value>> {
    let moon = |s: &Side| -> Result<Value> {
        let mut c = s.graha("Moon", "")?;
        let t = c["text"].as_str().unwrap_or("").to_string();
        let rest = t.split_once(' ').map_or("", |x| x.1).to_string();
        c["text"] = json!(format!("{}, {rest}", SIGN_NAMES[s.sign("Moon")? as usize]));
        Ok(c)
    };
    let other = |s: &Side, o: &Side| -> Result<Value> {
        let h = house(s.sign("Moon")?, o.ls);
        Ok(cell(format!("{} from the {}'s Lagna", ordinal(h), if s.who == "girl" { "boy" } else { "girl" }), place_tone(h),
                format!("The {}'s Moon falls in the {} bhava of the other's chart", s.who, ordinal(h)), vec![]))
    };
    Ok(vec![
        row("moon", "Moon", moon(g)?, moon(b)?, None, "The Moon, karaka of the mind: its sign, bhava, dignity and Shadbala", "the mind"),
        row("moon_other", "Moon from the other's Lagna", other(g, b)?, other(b, g)?, None,
            "Each one's Moon counted from the other's Lagna: a kendra or trikona good, the 6th, 8th or 12th bad", "how each mind sits with the other"),
    ])
}

/// BPHS 26: the houses each graha aspects besides the 7th
fn drishti(p: &str) -> Option<&'static [i64]> {
    match p {
        "Sun" | "Moon" | "Mercury" | "Venus" => Some(&[7]),
        "Mars" => Some(&[4, 7, 8]),
        "Jupiter" => Some(&[5, 7, 9]),
        "Saturn" => Some(&[3, 7, 10]),
        _ => None,
    }
}

fn marriage(g: &Side, b: &Side) -> Result<Vec<Value>> {
    let pair = apart(g.ls, b.ls);
    let lt = cell(pair.clone(), Some(if pair == "6/8" || pair == "2/12" { B } else { G }), "", vec![]);
    let (gl, bl) = (g.lord(1), b.lord(1));
    let llt = if gl == bl {
        cell("same lord", Some(G), "", vec![])
    } else {
        let rel = [crate::aspects::natural_relationship(gl, bl), crate::aspects::natural_relationship(bl, gl)];
        if rel.contains(&"Enemy") {
            cell("enemies", Some(B), "", vec![])
        } else if rel.iter().all(|r| *r == "Friend") {
            cell("friends", Some(G), "", vec![])
        } else {
            cell("neutral", Some(M), "", vec![])
        }
    };
    let d9_lord = |s: &Side, h: i64| -> Value {
        let l9 = s.d9[0];
        let lo = RASI_LORDS[((l9 + h - 1).rem_euclid(12)) as usize];
        let x = s.d9[idx(lo) + 1];
        let (hh, dg) = (house(x, l9), sign_dignity(lo, x));
        let text = format!("{} {}{}", ab(lo), ordinal(hh), if dg.is_empty() { String::new() } else { format!(", {}", dg.to_lowercase()) });
        cell(text, mix(&[place_tone(hh), dignity_tone(dg)]), format!("The navamsa's {} lord, {lo}, in its {}", ordinal(h), ordinal(hh)),
             vec![("g", json!(ab(lo))), ("h", json!(hh)), ("s", json!(SIGN_NAMES[x as usize])), ("dig", json!(dg))])
    };
    let d9_of = |s: &Side, p: &str| -> Result<Value> {
        let l9 = s.d9[0];
        let x = s.d9[idx(p) + 1];
        let (hh, dg) = (house(x, l9), sign_dignity(p, x));
        let vg = x == s.sign(p)?;
        let text = format!("{}{}{}", ordinal(hh), if dg.is_empty() { String::new() } else { format!(", {}", dg.to_lowercase()) }, if vg { ", vargottama" } else { "" });
        Ok(cell(text, mix(&[place_tone(hh), dignity_tone(dg), if vg { Some(G) } else { None }]),
                format!("{p} in the navamsa's {}{}", ordinal(hh), if vg { ", vargottama: the same sign as in the rasi chart" } else { "" }),
                vec![("g", json!(ab(p))), ("h", json!(hh)), ("s", json!(SIGN_NAMES[x as usize])), ("dig", json!(dg)), ("vg", json!(vg))]))
    };
    let ul = |s: &Side| -> Result<Value> {
        let h = house(s.ul, s.ls);
        let second = (s.ul + 1).rem_euclid(12);
        let mut inn = Vec::new();
        for p in PLANETS {
            if s.sign(p)? == second {
                inn.push(p);
            }
        }
        let mut seen = Vec::new();
        for p in ["Sun", "Moon", "Mercury", "Venus", "Mars", "Jupiter", "Saturn"] {
            if let Some(ds) = drishti(p) {
                if ds.contains(&house(second, s.sign(p)?)) && !inn.contains(&p) {
                    seen.push(p);
                }
            }
        }
        let all: Vec<&str> = inn.iter().chain(seen.iter()).copied().collect();
        let mal = all.iter().any(|p| MALEFIC_SET.contains(p));
        let ben = all.iter().any(|p| !MALEFIC_SET.contains(p));
        let tone = if mal && !ben { Some(B) } else if mal { Some(M) } else if ben { Some(G) } else { None };
        let mut bits = Vec::new();
        if !inn.is_empty() {
            bits.push(inn.iter().map(|p| ab(p)).collect::<Vec<_>>().join(" "));
        }
        if !seen.is_empty() {
            bits.push(format!("asp {}", seen.iter().map(|p| ab(p)).collect::<Vec<_>>().join(" ")));
        }
        Ok(cell(format!("{} ({}) · 2nd: {}", SIGN_NAMES[s.ul as usize], ordinal(h), if bits.is_empty() { "clean".to_string() } else { bits.join(", ") }), tone,
                "Upapada, the arudha of the 12th; the 2nd from it with malefics in or aspecting it threatens the marriage's continuance, with benefics it holds", vec![]))
    };
    let lagna = |s: &Side, lo: &str| cell(format!("{} · lord {}", SIGN_NAMES[s.ls as usize], ab(lo)), None, format!("Lagna {}, its lord {lo}", SIGN_NAMES[s.ls as usize]), vec![]);
    let gj = g.graha("Jupiter", "")?;
    let gj_tone = tone_of(&gj);
    Ok(vec![
        row("lagnas", "Lagna to Lagna", lagna(g, gl), lagna(b, bl), Some(lt), "The two Lagnas 6/8 or 2/12 from each other are hard", "how the two lagnas sit"),
        row("lagna_lords", "Lagna lords", g.graha(gl, "")?, b.graha(bl, "")?, Some(llt), "Each Lagna lord's place and strength; together, how the two lords regard each other",
            "the two selves"),
        row("seventh", "7th bhava", g.bhava(7, false)?, b.bhava(7, false)?, None, "The spouse: the 7th's Bhava Bala (of 7 rupas) and who is in it", "the spouse"),
        row("seventh_lord", "7th lord", g.graha(g.lord(7), "")?, b.graha(b.lord(7), "")?, None, "The 7th lord's bhava, dignity and Shadbala", "the spouse"),
        row("venus", "Venus", g.graha("Venus", "")?, b.graha("Venus", "")?, None, "Venus, the karaka of marriage: its bhava, dignity and Shadbala", "karaka of marriage"),
        // read in her chart alone
        with_pair(row("jupiter", "Jupiter", gj, b.graha("Jupiter", "")?, Some(alone(gj_tone)),
                      "Jupiter, the karaka of the husband, read in the girl's chart (the boy's karaka of the wife is Venus); his Jupiter beside it, not counted in the verdict",
                      "karaka of the husband"), false),
        row("d9_seventh", "D-9 7th lord", d9_lord(g, 7), d9_lord(b, 7), None, "The navamsa's 7th lord in its bhava and dignity", "the spouse in the navamsa"),
        row("d9_venus", "Venus in D-9", d9_of(g, "Venus")?, d9_of(b, "Venus")?, None, "Venus's bhava and dignity in the navamsa; vargottama good", "marriage in the navamsa"),
        row("dk", "Darakaraka", g.graha(&g.dk, "")?, b.graha(&b.dk, "")?, None, "The Darakaraka (the chara karaka of the spouse): its bhava, dignity and Shadbala",
            "karaka of the spouse"),
        row("upapada", "Upapada", ul(g)?, ul(b)?, None, "Upapada and the 2nd from it: malefics there break, benefics keep", "the marriage's continuance"),
    ])
}

/// miscellany.fertility_reading (Phaladeepika 12.14): a man's Beeja sphuta in an odd sign and navamsa, a woman's Kshetra
/// sphuta in an even sign and navamsa, gives children; of different kinds, children with effort; both of the other kind, bad.
fn fertility_reading(sphuta: f64, male: bool) -> &'static str {
    let lon = py::norm360(sphuta);
    let odd_sign = py::index(lon, 30.0).rem_euclid(2) == 0;
    let odd_nav = py::index(lon, 10.0 / 3.0).rem_euclid(12).rem_euclid(2) == 0;
    if odd_sign != odd_nav {
        return M;
    }
    if odd_sign == male { G } else { B }
}

fn family(g: &Side, b: &Side) -> Result<Vec<Value>> {
    let d7 = |s: &Side| -> Value {
        let l7 = s.d7[0];
        let lo = RASI_LORDS[((l7 + 4).rem_euclid(12)) as usize];
        let x = s.d7[idx(lo) + 1];
        let (hh, dg) = (house(x, l7), sign_dignity(lo, x));
        cell(format!("{} {}{}", ab(lo), ordinal(hh), if dg.is_empty() { String::new() } else { format!(", {}", dg.to_lowercase()) }),
             mix(&[place_tone(hh), dignity_tone(dg)]), format!("The saptamsa's 5th lord, {lo}, in its {}", ordinal(hh)),
             vec![("g", json!(ab(lo))), ("h", json!(hh)), ("s", json!(SIGN_NAMES[x as usize])), ("dig", json!(dg))])
    };
    let sphuta = |s: &Side| -> Result<Value> {
        let male = s.who == "boy";
        let lon = if male {
            py::norm360(s.lon("Sun")? + s.lon("Venus")? + s.lon("Jupiter")?)
        } else {
            py::norm360(s.lon("Moon")? + s.lon("Mars")? + s.lon("Jupiter")?)
        };
        let r = fertility_reading(lon, male);
        let nav = py::index(lon, 10.0 / 3.0).rem_euclid(12);
        let odd = |i: i64| if i.rem_euclid(2) == 0 { "odd" } else { "even" };
        let what = match r {
            G => "children",
            M => "children with effort",
            _ => "difficulty",
        };
        Ok(cell(format!("{} {}, {}", if male { "Beeja" } else { "Kshetra" }, odd(sign_of(lon)), odd(nav)), Some(r),
                format!("{} = {}, navamsa {}: {what}", if male { "Su + Ve + Ju" } else { "Mo + Ma + Ju" }, SIGN_NAMES[sign_of(lon) as usize], SIGN_NAMES[nav as usize]),
                vec![]))
    };
    Ok(vec![
        row("fifth", "5th bhava", g.bhava(5, true)?, b.bhava(5, true)?, None, "Children: the 5th's Bhava Bala, who is in it, and where its lord sits", "children"),
        row("fifth_lord", "5th lord", g.graha(g.lord(5), "")?, b.graha(b.lord(5), "")?, None, "The 5th lord's bhava, dignity and Shadbala", "children"),
        row("putra", "Jupiter", g.graha("Jupiter", "")?, b.graha("Jupiter", "")?, None, "Jupiter, the karaka of children", "karaka of children"),
        row("d7", "D-7 5th lord", d7(g), d7(b), None, "The saptamsa (the varga of children): its 5th lord's bhava and dignity", "children in the saptamsa"),
        row("sphuta", "Beeja · Kshetra", sphuta(g)?, sphuta(b)?, None,
            "The boy's Beeja sphuta (Su + Ve + Ju) in an odd sign and navamsa, the girl's Kshetra sphuta (Mo + Ma + Ju) in an even sign and navamsa: children; mixed, with effort",
            "fertility"),
        row("fourth", "4th bhava", g.bhava(4, true)?, b.bhava(4, true)?, None, "Home and comforts: the 4th's Bhava Bala, occupants and lord", "home and comforts"),
        row("second", "2nd bhava", g.bhava(2, true)?, b.bhava(2, true)?, None, "Family and wealth: the 2nd's Bhava Bala, occupants and lord", "family and wealth"),
        row("eleventh", "11th bhava", g.bhava(11, true)?, b.bhava(11, true)?, None, "Gains: the 11th's Bhava Bala, occupants and lord", "gains"),
    ])
}

fn health(g: &Side, b: &Side) -> Result<Vec<Value>> {
    Ok(vec![
        row("lagna", "1st bhava", g.bhava(1, false)?, b.bhava(1, false)?, None, "The body: the 1st's Bhava Bala and who is in it", "the body"),
        row("lagna_lord", "Lagna lord", g.graha(g.lord(1), "")?, b.graha(b.lord(1), "")?, None, "The Lagna lord's bhava, dignity and Shadbala", "vitality"),
        row("eighth", "8th bhava", g.bhava(8, true)?, b.bhava(8, true)?, None,
            "Longevity (and in the girl's chart the mangalya, the marriage's life): the 8th's Bhava Bala, occupants and lord", "longevity"),
        row("sixth", "6th bhava", g.bhava(6, true)?, b.bhava(6, true)?, None, "Illness and disputes: the 6th's Bhava Bala, occupants and lord", "illness and disputes"),
    ])
}

const MONTH_ABBR: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// factors._when: "%b %Y".
fn when(d: &DateTime) -> String {
    format!("{} {}", MONTH_ABBR[(d.month - 1) as usize], d.year)
}

type Running<'a> = Option<((&'a str, &'a (String, DateTime, DateTime)), Option<&'a Md>)>;

/// The running mahadasa and antardasa, and the next mahadasa; none when the 120 years are over.
fn running(s: &Side) -> Result<Running<'_>> {
    let mds: Vec<&Md> = s.periods.iter().filter(|m| m.2 > s.now).collect();
    let Some(first) = mds.first() else { return Ok(None) };
    let ad = first.3.iter().find(|a| a.2 > s.now).ok_or_else(|| Error::Internal("StopIteration".into()))?;
    Ok(Some(((first.0.as_str(), ad), mds.get(1).copied())))
}

fn timing(g: &Side, b: &Side) -> Result<Vec<Value>> {
    // the running Vimsottari periods and the next mahadasa; none when a chart's 120 years are over
    let (Some((gn, gx)), Some((bn, bx))) = (running(g)?, running(b)?) else { return Ok(Vec::new()) };
    let now = |s: &Side, md_ad: (&str, &(String, DateTime, DateTime))| {
        let (md, ad) = (md_ad.0, md_ad.1.0.as_str());
        cell(format!("{}–{} to {}", ab(md), ab(ad), when(&md_ad.1.2)), mix(&[s.nature(md), s.nature(ad)]),
             format!("{md} mahadasa, {ad} antardasa; by their functional nature for the Lagna"), vec![])
    };
    let next_md = |s: &Side, m: Option<&Md>| match m {
        Some(m) => cell(format!("{} from {}", ab(&m.0), when(&m.1)), s.nature(&m.0), format!("{} mahadasa next, from {}", m.0, when(&m.1)), vec![]),
        None => cell("", None, "", vec![]),
    };
    let sandhi = match (gx, bx) {
        // timedelta.days: the whole days, floored
        (Some(a), Some(c)) if a.1.minus(&c.1).div_euclid(86_400_000_000).abs() <= 365 => {
            cell(format!("both change around {}", when(&std::cmp::min(a.1, c.1))), Some(B), "Both mahadasas change within a year of each other (dasa sandhi in both)", vec![])
        }
        _ => cell("apart", Some(G), "The two mahadasas change more than a year apart", vec![]),
    };
    Ok(vec![
        row("dasa_now", "Dasa now", now(g, gn), now(b, bn), None, "The running Vimsottari periods, by the functional nature of their lords for each Lagna",
            "the running periods"),
        row("dasa_next", "Next mahadasa", next_md(g, gx), next_md(b, bx), Some(sandhi), "The next mahadasa; both changing within a year of each other is avoided",
            "when the periods change"),
    ])
}

/// the lords whose periods bring marriage, the first four the strongest (convention)
const STRONG: [&str; 4] = ["7th lord", "in the 7th", "Venus", "Darakaraka"];

/// factors.marriage_lords: each graha's ties to marriage.
fn marriage_lords(s: &Side) -> Result<Vec<(String, Vec<&'static str>)>> {
    let mut tags: Vec<(String, Vec<&'static str>)> = Vec::new();
    let mut add = |p: &str, t: &'static str| match tags.iter_mut().find(|(q, _)| q == p) {
        Some(e) => e.1.push(t),
        None => tags.push((p.to_string(), vec![t])),
    };
    add(s.lord(7), "7th lord");
    for p in s.holds(7)? {
        add(p, "in the 7th");
    }
    add("Venus", "Venus");
    add(&s.dk.clone(), "Darakaraka");
    if s.who == "girl" {
        add("Jupiter", "husband's karaka");
    }
    add(RASI_LORDS[((s.d9[0] + 6).rem_euclid(12)) as usize], "D-9 7th lord");
    add(RASI_LORDS[s.ul.rem_euclid(12) as usize], "Upapada lord");
    Ok(tags)
}

/// factors.marriage_dasas: every Vimsottari mahadasa and antardasa, each with its lord's ties to marriage; an antardasa is
/// "likely" when both lords are tied, one strongly, "possible" when either is tied strongly.
fn marriage_dasas(s: &Side) -> Result<Value> {
    let tags = marriage_lords(s)?;
    let tags_of = |p: &str| tags.iter().find(|(q, _)| q == p).map(|x| x.1.clone());
    let strong = |p: &str| tags_of(p).is_some_and(|t| t.iter().any(|x| STRONG.contains(x)));
    let periods: Vec<Value> = s.periods.iter().map(|(md, start, end, ads)| {
        let rows: Vec<Value> = ads.iter().map(|(ad, a0, a1)| {
            let both = tags_of(md).is_some() && tags_of(ad).is_some() && (strong(md) || strong(ad));
            let level = if both { json!("likely") } else if strong(md) || strong(ad) { json!("possible") } else { Value::Null };
            json!({"lord": ad, "start": a0.isoformat(), "end": a1.isoformat(), "tags": tags_of(ad).unwrap_or_default(), "level": level})
        }).collect();
        json!({"lord": md, "start": start.isoformat(), "end": end.isoformat(), "tags": tags_of(md).unwrap_or_default(), "ads": rows,
               "now": *start <= s.now && s.now < *end})
    }).collect();
    let tags_json: Map<String, Value> = tags.iter().map(|(p, t)| (p.clone(), json!(t))).collect();
    Ok(json!({"tags": tags_json, "periods": periods}))
}

fn match_factors(g: &Side, b: &Side) -> Result<Value> {
    let areas: Vec<(&str, &str, Vec<Value>)> = vec![("doshas", "Doshas", doshas(g, b)?), ("mind", "Mind", mind(g, b)?), ("marriage", "Marriage", marriage(g, b)?),
                                                     ("family", "Family", family(g, b)?), ("health", "Health", health(g, b)?), ("timing", "Timing", timing(g, b)?)];
    let mut out = Vec::new();
    for (key, name, rows) in areas {
        if rows.is_empty() {
            continue;
        }
        let tones: Vec<Option<&'static str>> = rows.iter().map(|r| tone_of(&r["together"])).collect();
        let tone = if key == "doshas" {
            Some(if tones.contains(&Some(B)) { B } else if tones.contains(&Some(M)) { M } else { G })
        } else {
            mix(&tones)
        };
        out.push(json!({"id": key, "name": name, "tone": tone_json(tone), "rows": rows}));
    }
    Ok(Value::Array(out))
}

// ---------------------------------------------------------------------------------------------------------------------
// The route
// ---------------------------------------------------------------------------------------------------------------------

/// houses.mars_bhavas: Mars's bhava from the lagna, the Moon and Venus, each in its own bhava chakra.
fn mars_bhavas(c: &Ctx) -> Result<Vec<(&'static str, i64)>> {
    let mars = c.lon("Mars");
    Ok(vec![("Lagna", house_of(mars, &panel::bhavas(c, 0)?) as i64 + 1), ("Moon", house_of(mars, &panel::bhavas(c, 2)?) as i64 + 1),
            ("Venus", house_of(mars, &panel::bhavas(c, 6)?) as i64 + 1)])
}

/// service._match_side: one partner's chart as the factors read it, in the user's varga options and chara karaka scheme.
fn match_side(c: &Ctx, sb: Shadbala, kuja: Value, who: &'static str) -> Result<Side> {
    let opt = c.varga_options();
    let nine = c.nine();
    let signs: Vec<i64> = nine.iter().map(|&x| py::index(x, 30.0)).collect();
    let vs = |d: i64| -> Result<[i64; 10]> {
        let mut out = [0; 10];
        for (i, x) in nine.iter().enumerate() {
            out[i] = crate::vargas::varga_sign(*x, d, &opt)?;
        }
        Ok(out)
    };
    let slots = crate::natal::chara_karaka_slots(&nine, &signs, c.s.int("chara_karakas"));
    let dk_slot = crate::natal::KARAKA_SLOTS.iter().position(|k| *k == "DK").and_then(|i| slots.get(i).copied()).unwrap_or(0);
    let dk = if dk_slot == 0 { "Lagna".to_string() } else { PLANETS[dk_slot - 1].to_string() };
    let ul = crate::strength::bhava_arudhas(&signs, &nine, c.s.bool("arudha_exceptions_bhava"), c.s.bool("arudha_nodes"))[11];
    let key = "vimsottari_dasa";
    let (dc, mds) = dasa::natal_dasa(c, key)?;
    let clock = crate::dasa::Clock::of(&c.birth, &c.cfg, c.s.int("year_definition"), c.s.float("year_length"))?;
    let kw = catalogue::options(key, &c.s);
    // "Jup" -> "Jupiter"
    let full = |short: &str| -> Result<String> {
        let k: String = short.chars().take(3).collect();
        PLANETS.iter().find(|p| p.starts_with(&k)).map(|p| p.to_string()).ok_or_else(|| Error::Internal("StopIteration".into()))
    };
    let mut periods = Vec::new();
    for (i, m) in mds.iter().enumerate() {
        let (_, rows) = catalogue::level_periods(key, &dc, &clock, &mds, &[i as i64], false, &kw).map_err(|e| match e {
            Error::Value(m) => Error::Internal(m),
            e => e,
        })?;
        let ads = rows.iter().map(|(label, p)| Ok((full(label)?, p.start, p.end))).collect::<Result<Vec<_>>>()?;
        periods.push((full(&catalogue::dasa_label(key, m)?)?, m.start, m.end, ads));
    }
    let mut lons = [0.0; 9];
    for (i, p) in PLANETS.iter().enumerate() {
        lons[i] = c.lon(p);
    }
    Ok(Side { who, lons, ls: py::index(c.ch.lagna_lon, 30.0), sb, d9: vs(9)?, d7: vs(7)?, ul, dk, kuja, periods, now: crate::pydt::now_local()? })
}

/// The Strength area's additions to one side of the grid and its houses' cusps and SAV (service.matching_compare).
fn grid_extras(c: &Ctx, grid_side: &mut Value) -> Result<()> {
    let av = tables::avasthas_of(c, 1)?;
    let vim = strengths::vimsopaka_of(c)?;
    let vai = strengths::vaiseshikamsa_of(c, &crate::ephemeris::day_lords(&mut swisseph::lock(), &c.birth, &c.cfg, c.s.bool("kaala_day_night_separate"),
                                                                       c.s.int("weekday_definition"), c.s.int("mahakala_definition"))?)?;
    let amsa = |n: i64, table: &str| -> Result<String> {
        if n < 2 {
            return Ok(String::new());
        }
        let x = crate::data::string_tables()[table].get((n - 2) as usize).and_then(Value::as_str)
            .ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?;
        let x = py::strip(x);
        Ok(x.split_once('-').map_or(x, |s| s.1).to_string())
    };
    let bh = panel::bhavas(c, 0)?;
    let ak = strengths::ashtakavarga_of(c);
    let sav: Vec<i64> = (0..12).map(|i| ak["sav"][i].as_i64().unwrap_or(0) + ak["bav"][0][i].as_i64().unwrap_or(0)).collect();
    let ins = insights::graha_insights_of(c, 1)?;
    let middle = c.s.bool("house_cusp_in_middle");
    let lagna_sign = py::index(c.ch.lagna_lon, 30.0);
    if let Some(houses) = grid_side["houses"].as_array_mut() {
        for (h, row) in bh.iter().zip(houses.iter_mut()) {
            row["cusp"] = json!(py::round(py::rem(if middle { h.1 } else { h.0 }, 360.0), 4));
            let n = row["house"].as_i64().unwrap_or(1);
            row["sav"] = json!(sav[((lagna_sign + n - 1).rem_euclid(12)) as usize]);
        }
    }
    if let Some(planets) = grid_side["planets"].as_object_mut() {
        for (p, x) in planets.iter_mut() {
            let Some(v) = vim.iter().find(|r| r["name"] == p.as_str()) else { continue };
            let a = &av.iter().find(|(n, _)| n == p).expect("a graha's avasthas").1;
            let i = idx(p);
            let laj = ins.iter().find(|g| g["name"] == p.as_str()).map_or(json!(""), |g| g["avasthas"]["Lajjitadi"].clone());
            let o = x.as_object_mut().expect("a graha's row");
            o.insert("age".into(), a["age_name"].clone());
            o.insert("alertness".into(), a["parashara_alertness_name"].clone());
            o.insert("mood".into(), a["parashara_mood_names"].clone());
            o.insert("vimsopaka".into(), v["shodasa"].clone());
            o.insert("activity".into(), a["activity_name"].clone());
            o.insert("lajjitadi".into(), laj);
            o.insert("vaiseshikamsa".into(), json!({"dasa": amsa(vai[i][2], "vaiseshikamsa_dasa")?, "shodasa": amsa(vai[i][3], "vaiseshikamsa_shodasa")?,
                                                    "dasa_n": vai[i][2], "shodasa_n": vai[i][3]}));
        }
    }
    Ok(())
}

/// Each partner's grahas on the other's grahas and bhava cusps (BPHS 26), as the Aspects tab's table: the aspecting
/// graha's marks and relation from its own chart, the values on the other's longitudes and cusps.
fn cross(c: &Ctx, other: &Ctx, other_houses: &Value) -> Result<Value> {
    let mut t = aspect_table::table(c, 1, 0)?;
    let signs: Vec<i64> = PLANETS.iter().map(|p| py::index(c.lon(p), 30.0)).collect();
    let compound = SB::compound_relationships(&signs);
    let scale = c.s.float("aspect_full") / 100.0;
    let parasara = c.s.bool("aspect_parasara");
    let on: Vec<f64> = PLANETS.iter().map(|p| other.lon(p)).collect();
    let cusps: Vec<f64> = other_houses.as_array().into_iter().flatten().map(|h| h["cusp"].as_f64().unwrap_or(0.0)).collect();
    if let Some(rows) = t["rows"].as_array_mut() {
        for (i, r) in rows.iter_mut().enumerate() {
            let me = c.lon(PLANETS[i]);
            let val = |x: f64| (SB::aspect_value(x - me, i as i64 + 1, parasara) * scale).trunc() as i64;
            r["cells"] = json!(on.iter().map(|&x| val(x)).collect::<Vec<_>>());
            r["houses"] = json!(cusps.iter().map(|&x| val(x)).collect::<Vec<_>>());
            r["lord_class"] = json!(cusps.iter().map(|&x| compound[i][crate::strength::SIGN_LORDS[py::index(py::rem(x, 360.0), 30.0) as usize] - 1]).collect::<Vec<_>>());
        }
    }
    Ok(t)
}

/// POST /api/matching/compare: the bride's and groom's charts in one settings.
pub fn matching_compare(req: &Request) -> Result<Value> {
    let b = body(req)?;
    if !b.is_object() {
        return Err(Error::Invalid("the body: an object".into()));
    }
    let name = |k: &str, default: &str| -> Result<String> {
        match b.get(k) {
            None => Ok(default.to_string()),
            Some(v) => crate::coerce::string(v).map(str::to_string).ok_or_else(|| Error::Invalid(format!("{k}: a string"))),
        }
    };
    let (bride_name, groom_name) = (name("bride_name", "Bride")?, name("groom_name", "Groom")?);
    let bride_v = b.get("bride").ok_or_else(|| Error::Invalid("bride: required".into()))?;
    let groom_v = b.get("groom").ok_or_else(|| Error::Invalid("groom: required".into()))?;
    crate::birth::parse(bride_v)?;
    crate::birth::parse(groom_v)?;
    let bc = ctx::raw(bride_v, b.get("settings"))?;
    let gc = ctx::raw(groom_v, b.get("settings"))?;
    ctx::apply_process_wide(&bc.s);
    let (bsb, gsb) = (strengths::shadbala(&bc)?, strengths::shadbala(&gc)?);
    let (bm, gm) = (mars_bhavas(&bc)?, mars_bhavas(&gc)?);
    let nine = |c: &Ctx| -> [f64; 9] { std::array::from_fn(|i| c.lon(PLANETS[i])) };
    let bride = Chart { lons: nine(&bc), lag: bc.ch.lagna_lon, sb: &bsb, mars: bm, name: bride_name };
    let groom = Chart { lons: nine(&gc), lag: gc.ch.lagna_lon, sb: &gsb, mars: gm, name: groom_name };
    let mut out = compare_charts(&bride, &groom, bc.s.bool("aspect_parasara"));
    // each bhava's karaka (BPHS 32.31-34), as Lore gives it
    let karakas: Vec<Value> = super::domains::lore("bhavas.json")?["bhavas"].as_array().into_iter().flatten().map(|x| x["karakas"]["bphs"].clone()).collect();
    out["grid"]["karakas"] = json!(karakas);
    grid_extras(&bc, &mut out["grid"]["girl"])?;
    grid_extras(&gc, &mut out["grid"]["boy"])?;
    // "girl": her grahas on him
    let girl_cross = cross(&bc, &gc, &out["grid"]["boy"]["houses"])?;
    let boy_cross = cross(&gc, &bc, &out["grid"]["girl"]["houses"])?;
    out["cross"] = json!({"girl": girl_cross, "boy": boy_cross});
    let girl = match_side(&bc, bsb, out["grid"]["girl"]["kuja"].clone(), "girl")?; // the shadbala above, as the Python passes it
    let boy = match_side(&gc, gsb, out["grid"]["boy"]["kuja"].clone(), "boy")?;
    out["factors"] = match_factors(&girl, &boy)?;
    out["dasas"] = json!({"girl": marriage_dasas(&girl)?, "boy": marriage_dasas(&boy)?});
    Ok(out)
}
