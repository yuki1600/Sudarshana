//! The Strengths tab (server/strengths.py): POST /api/strengths (the ashtakavarga, shadbala, cusp bala, vimsopaka, the
//! yogas and the bar graphs) and POST /api/bars (the other sets of bar graphs).

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANETS};
use super::{av, body, panel, Request};
use crate::ashtakavarga as A;
use crate::coerce;
use crate::error::{Error, Result};
use crate::houses::house_of;
use crate::jchart::JChart;
use crate::py;
use crate::shadbala::{self as SB, AmsaBala, Shadbala};
use crate::vargas as V;

const NINE: [&str; 9] = ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
const SEVEN: [&str; 7] = ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa"];

fn sign_of(lon: f64) -> i64 {
    py::floordiv(lon, 30.0) as i64
}

fn panel(title: impl Into<String>, labels: &[&str], values: Vec<Value>, digits: i64) -> Value {
    json!({"title": title.into(), "labels": labels, "values": values, "digits": digits})
}

fn with_note(mut v: Value, note: String) -> Value {
    v.as_object_mut().map(|m| m.insert("note".into(), json!(note)));
    v
}

/// The lagna and Sun .. Saturn's rasi signs and their ashtakavarga (ashtakavarga_of).
pub(super) fn ashtakavarga_of(c: &Ctx) -> Value {
    let mut signs = vec![sign_of(c.ch.lagna_lon)];
    signs.extend(PLANETS[..7].iter().map(|p| sign_of(c.lon(p))));
    let (parasara, definition, bhava_driven) = av::options(&c.s);
    let r = A::ashtakavarga_tables(&signs, &parasara, definition, bhava_driven, false);
    json!({"signs": signs, "bav": r.bav, "reduced": r.reduced, "pindas": r.pindas, "sav": r.sav})
}

pub(super) fn shadbala(c: &Ctx) -> Result<Shadbala> {
    let mut sw = swisseph::lock();
    SB::chart_shadbala(&mut sw, &c.birth, &c.ch, &c.cfg)
}

pub(super) fn shadbala_of(sb: &Shadbala) -> Value {
    const KEYS: [&str; 11] = ["sthana", "kala", "dig", "cheshta", "naisargika", "drig", "total", "rupas", "percent", "ishta", "kashta"];
    let planets: Vec<Value> = sb.planets[..7]
        .iter()
        .enumerate()
        .map(|(i, (name, m))| {
            let mut o = Map::new();
            o.insert("name".into(), json!(name));
            for k in KEYS {
                o.insert(k.into(), m[k].clone());
            }
            o.insert("required".into(), json!(SB::REQUIRED_RUPAS[i]));
            Value::Object(o)
        })
        .collect();
    let bhavas: Vec<Value> = sb
        .bhavas
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut o = Map::new();
            o.insert("house".into(), json!(i + 1));
            o.extend(b.clone());
            Value::Object(o)
        })
        .collect();
    json!({"planets": planets, "bhavas": bhavas})
}

/// Each graha's strength by its place in its house: 100% on the cusp, falling linearly to 0 at either edge.
fn cusp_bala_of(c: &Ctx) -> Result<Value> {
    let bh = panel::bhavas(c, 0)?;
    let mut out = Vec::new();
    for p in PLANETS {
        let lon = c.lon(p);
        let i = house_of(lon, &bh);
        let (start, mid, end) = bh[i];
        let off = py::rem(lon - mid + 180.0, 360.0) - 180.0;
        let half = if off < 0.0 { py::rem(mid - start, 360.0) } else { py::rem(end - mid, 360.0) };
        let pct = if half != 0.0 {
            let x = 100.0 * (1.0 - off.abs() / half);
            if x > 0.0 { x } else { 0.0 }
        } else {
            100.0
        };
        out.push(json!({"name": p, "house": i + 1, "lon": lon, "cusp": mid, "from_cusp": off, "percent": pct}));
    }
    Ok(Value::Array(out))
}

/// Sun .. Ketu in the vargas of the strengths (VARGA_ORDER), in the chosen schemes.
fn varga_signs(c: &Ctx) -> Result<[[i64; 9]; 20]> {
    let opt = c.varga_options();
    let mut out = [[0i64; 9]; 20];
    for (v, &n) in SB::VARGA_ORDER.iter().enumerate() {
        for (p, name) in PLANETS.iter().enumerate() {
            out[v][p] = V::varga_sign(c.lon(name), n, &opt)?;
        }
    }
    Ok(out)
}

pub(super) fn vimsopaka_of(c: &Ctx) -> Result<Vec<Value>> {
    let vim = SB::vimsopaka_balas(&varga_signs(c)?, c.s.bool("vimsopaka_from_rasi"));
    Ok(PLANETS
        .iter()
        .zip(vim)
        .map(|(p, [dasa, shodasa, sapta, shad])| json!({"name": p, "dasa": dasa, "shodasa": shodasa, "sapta": sapta, "shad": shad}))
        .collect())
}

/// The note under a vimsopaka bar graph: the vargas of that scheme, in D-number order.
fn vargas_used(group: &str) -> String {
    let idx = SB::VIMSOPAKA_GROUPS.iter().find(|g| g.0 == group).map_or(&[][..], |g| g.1);
    let mut ns: Vec<i64> = idx.iter().map(|&i| SB::VARGA_ORDER[i]).collect();
    ns.sort();
    ns.iter().map(|n| format!("D{n}")).collect::<Vec<_>>().join(", ")
}

fn day_lords(c: &Ctx) -> Result<Value> {
    let mut sw = swisseph::lock();
    crate::ephemeris::day_lords(&mut sw, &c.birth, &c.cfg, c.s.bool("kaala_day_night_separate"), c.s.int("weekday_definition"),
                                c.s.int("mahakala_definition"))
}

/// settings.amsa_bala: the vaiseshikamsa options (none at swarudha 0, where the other flags change nothing).
fn amsa_bala(c: &Ctx, lagna_signs: Vec<i64>, janma_ghatis: f64) -> Option<AmsaBala> {
    let s = &c.s;
    let swarudha = s.int("swarudha");
    if swarudha == 0 {
        return None;
    }
    let f = |k: &str| s.bool(&format!("amsa_{k}"));
    Some(AmsaBala {
        swarudha,
        past_table: true,
        combustion: f("combustion"),
        dispositor_combustion: f("dispositor_combustion"),
        combustion_classical: s.bool("combustion_classical"),
        defeat: f("defeat"),
        dispositor_defeat: f("dispositor_defeat"),
        neecha: f("neecha"),
        dispositor_neecha: f("dispositor_neecha"),
        dispositor_neecha_rasi: f("dispositor_neecha_rasi"),
        poor_vimsopaka: f("poor_vimsopaka"),
        dispositor_poor_vimsopaka: f("dispositor_poor_vimsopaka"),
        sayanadi: f("sayanadi"),
        dispositor_sayanadi: f("dispositor_sayanadi"),
        rasi_lons: PLANETS.iter().map(|p| c.lon(p)).collect(),
        retrograde: PLANETS.iter().map(|p| c.retrograde(p)).collect(),
        lagna_signs,
        lagna_lon: c.ch.lagna_lon,
        ghatis_since_sunrise: janma_ghatis,
    })
}

/// Vaiseshikamsa counts of Sun .. Ketu: [shad, sapta, dasa, shodasa] each.
pub(super) fn vaiseshikamsa_of(c: &Ctx, day: &Value) -> Result<Vec<[i64; 4]>> {
    let opt = c.varga_options();
    let lagna = SB::VARGA_ORDER.iter().map(|&n| V::varga_sign(c.ch.lagna_lon, n, &opt)).collect::<Result<Vec<_>>>()?;
    let amsa = amsa_bala(c, lagna, day["janma_ghatis"].as_f64().unwrap_or(0.0));
    Ok(SB::vaiseshikamsa_counts(&varga_signs(c)?, amsa.as_ref()))
}

/// Strengths > Bar graphs: the panels of the screen, each {title, labels, values}.
fn bars_of(c: &Ctx, av: &Value, sb: &Shadbala, shadbala: &Value, vimsopaka: &[Value], d: i64) -> Result<Vec<Value>> {
    let jc = JChart::with_options(&c.ch, &c.varga_options())?;
    let day = day_lords(c)?;
    let uchcha: [f64; 7] = std::array::from_fn(|i| sb.planets[i].1["uchcha"].as_f64().unwrap_or(0.0));
    let tb = crate::tajika::tajaka_balas(&jc.signs, &jc.lons, &uchcha, day["is_day"].as_bool().unwrap_or(false));
    let vai = vaiseshikamsa_of(c, &day)?;
    let rows = shadbala["planets"].as_array().cloned().unwrap_or_default();
    let col = |key: &str| -> Vec<Value> { rows.iter().map(|r| r[key].clone()).collect() };
    let taj = |key: &str| -> Vec<Value> { tb.iter().map(|(_, m)| m[key].clone()).collect() };
    let signs = av["signs"].as_array().cloned().unwrap_or_default();
    let avb: Vec<Value> = signs.iter().enumerate().map(|(i, s)| av["bav"][i][s.as_u64().unwrap_or(0) as usize].clone()).collect();
    Ok(vec![
        with_note(panel("Vimsopaka Bala (Shodasa)", &NINE, vimsopaka.iter().map(|r| r["shodasa"].clone()).collect(), 1), vargas_used("shodasa")),
        panel("Shadbala (% bala)", &SEVEN, col("percent"), 0),
        panel("Ishta Phala", &SEVEN, col("ishta"), 1),
        panel("Pancha Vargeeya Bala", &SEVEN, taj("pancha_vargeeya"), 1),
        panel("Dwadasa Vargeeya Bala", &SEVEN, taj("dwadasa_vargeeya"), 0),
        panel("Harsha Bala", &SEVEN, taj("harsha"), 0),
        panel("Vaiseshikamsa (Dasa)", &NINE, vai.iter().map(|v| json!(v[2])).collect(), 0),
        panel(format!("Ashtakavarga Bala (D-{d})"), &["As", "Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa"], avb, 0),
    ])
}

/// yogas_of: the chart's yogas as the yogas view lists them.
pub fn yogas_of(c: &Ctx, group: i64, d: i64, bhavas: Option<&[crate::houses::Span]>, cusp_in_middle: bool) -> Vec<Value> {
    let jc = JChart::new(&c.ch);
    let sl = |k: &str| c.ch.special.as_ref().and_then(|sp| sp.special_lagnas.iter().find(|x| x.0 == k)).map_or(0.0, |x| x.1);
    let varga = V::DIVISIONS.iter().position(|&n| n == d).unwrap_or(0);
    crate::yoga::chart_yogas(&jc, sl("Hora_Lagna"), sl("Ghati_Lagna"), c.ch.lagna_lon, group, varga, bhavas, cusp_in_middle)
        .into_iter()
        .map(|r| {
            let mut o = Map::new();
            for k in ["type", "name", "varga", "givers_text", "result", "definition", "basis", "places"] {
                o.insert(k.into(), r[k].clone());
            }
            Value::Object(o)
        })
        .collect()
}

/// POST /api/strengths
pub fn strengths(req: &Request) -> Result<Value> {
    let c = ctx::from_body(&body(req)?)?;
    let av = ashtakavarga_of(&c);
    let sb = shadbala(&c)?;
    let shadbala = shadbala_of(&sb);
    let vimsopaka = vimsopaka_of(&c)?;
    let bars = bars_of(&c, &av, &sb, &shadbala, &vimsopaka, 1)?;
    Ok(json!({"av": av, "shadbala": shadbala, "cusp_bala": cusp_bala_of(&c)?, "vimsopaka": vimsopaka,
              "yogas": yogas_of(&c, 0, 1, None, true), "bars": bars}))
}

/// POST /api/bars: the other sets of bar graphs (bar_group).
pub fn bars(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let kind = match b.get("kind") {
        None => "graha".to_string(),
        Some(v) => coerce::string(v)
            .filter(|k| ["graha", "bhava", "breakup", "vimsopaka", "vaiseshikamsa", "rashmis"].contains(k))
            .ok_or_else(|| Error::Invalid("kind: graha, bhava, breakup, vimsopaka, vaiseshikamsa or rashmis".into()))?
            .to_string(),
    };
    let d = match b.get("division") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("division: one of the divisions".into()))?,
    };
    let c = ctx::from_body(&b)?;
    let sb = shadbala(&c)?;
    let seven_of = |key: &str| -> Vec<Value> { sb.planets[..7].iter().map(|(_, m)| m[key].clone()).collect() };
    let out = match kind.as_str() {
        "bhava" => {
            let labels: Vec<String> = (1..=12).map(|i| i.to_string()).collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            vec![panel("Bhava Bala", &labels, sb.bhavas.iter().map(|b| b["total"].clone()).collect(), 1)]
        }
        "breakup" => [("sthana", "Sthana Bala"), ("kala", "Kaala Bala"), ("dig", "Dig Bala"), ("cheshta", "Cheshta Bala"),
                      ("naisargika", "Naisargika Bala"), ("drig", "Drik Bala")]
            .iter()
            .map(|(k, t)| panel(*t, &SEVEN, seven_of(k), 1))
            .collect(),
        "vimsopaka" => {
            let rows = vimsopaka_of(&c)?;
            [("shodasa", "Shodasa"), ("dasa", "Dasa"), ("sapta", "Sapta"), ("shad", "Shad")]
                .iter()
                .map(|(k, t)| with_note(panel(format!("Vimsopaka Bala ({t})"), &NINE, rows.iter().map(|r| r[*k].clone()).collect(), 1), vargas_used(k)))
                .collect()
        }
        "vaiseshikamsa" => {
            let vai = vaiseshikamsa_of(&c, &day_lords(&c)?)?;
            // vaiseshikamsa_counts gives [shad, sapta, dasa, shodasa]
            [(2, "Dasa"), (3, "Shodasa"), (1, "Sapta"), (0, "Shad")]
                .iter()
                .map(|(k, t)| panel(format!("Vaiseshikamsa ({t})"), &NINE, vai.iter().map(|v| json!(v[*k])).collect(), 0))
                .collect()
        }
        "rashmis" => {
            let ra = SB::rashmis_ishta_kashta(&sb);
            [("uchcha_rashmi", "Uchcha Rashmi"), ("cheshta_rashmi", "Cheshta Rashmi"), ("subha", "Subha Rashmi"), ("asubha", "Asubha Rashmi"),
             ("ishta", "Ishta Phala (Parasara)"), ("kashta", "Kashta Phala (Parasara)")]
                .iter()
                .map(|(k, t)| panel(*t, &SEVEN, ra[..7].iter().map(|(_, m)| m[*k].clone()).collect(), 2))
                .collect()
        }
        _ => {
            let av = av::view(&c, d, None)?;
            let shadbala = shadbala_of(&sb);
            let vim = vimsopaka_of(&c)?;
            bars_of(&c, &av, &sb, &shadbala, &vim, d)?
        }
    };
    Ok(Value::Array(out))
}

/// POST /api/yogas: the yogas of a division, a group or all; `bhava` (the D-1 only): house placements and house lords
/// by the lagna's houses in the chosen house system.
pub fn yogas(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let group = match b.get("group") {
        None => 0,
        Some(v) => coerce::int(v).filter(|g| (0..=10).contains(g)).ok_or_else(|| Error::Invalid("group: 0 to 10".into()))?,
    };
    let d = match b.get("division") {
        None => 1,
        Some(v) => coerce::int(v).filter(|d| V::DIVISIONS.contains(d)).ok_or_else(|| Error::Invalid("division: one of the divisions".into()))?,
    };
    let bhava = match b.get("bhava") {
        None => false,
        Some(v) => coerce::boolean(v).ok_or_else(|| Error::Invalid("bhava: true or false".into()))?,
    };
    let c = ctx::from_body(&b)?;
    let bh = if bhava && d == 1 { Some(panel::bhavas(&c, 0)?) } else { None };
    Ok(Value::Array(yogas_of(&c, group, d, bh.as_deref(), c.s.bool("house_cusp_in_middle"))))
}

/// GET /api/yogas/list: "Just show a list of supported yogas".
pub fn yoga_list(_req: &Request) -> Result<Value> {
    use crate::yoga_tables::{basis_name, BASIS, CATALOGUE, GROUPS};
    let mut out = Vec::new();
    for (g, cat) in CATALOGUE.iter().enumerate() {
        for (i, (n, d, r)) in cat.iter().enumerate() {
            out.push(json!({"index": i + 1, "type": GROUPS[g + 1], "name": n, "definition": d, "result": r,
                            "basis": basis_name(BASIS[g].as_bytes()[i] as char)}));
        }
    }
    Ok(Value::Array(out))
}
