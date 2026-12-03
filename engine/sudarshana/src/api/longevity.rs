//! The Longevity tab (server/longevity.py, POST /api/longevity): each method of [`crate::ayurdaya`] as a section {id,
//! name, source, verdict, tables, notes, primary, data}, its tables in the {columns, rows} of the other views. Rudra and
//! Trishoola follow the Shoola dasas of Jaimini (JUS 2.2-2.3; PVR ch. 22-23).

use serde_json::{json, Map, Value};

use super::ctx::{Ctx, PLANETS, SIGNS as SHORT_SIGNS};
use super::{body, ctx, Request};
use crate::ayurdaya::{self as A, Natal, Pairs, Spans, Why};
use crate::dasa::{DasaChart, Period};
use crate::error::Result;
use crate::houses::house_of;
use crate::natal::RASI_NAMES_EN as SIGNS;
use crate::py;
use crate::strength as SS;
use crate::vargas as V;

const MODES: [&str; 3] = ["movable", "fixed", "dual"];
/// Starlight's two-letter grahas
const AB: [&str; 10] = ["As", "Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
const BODIES: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
/// the help's first, middle and last 4 of a Shoola dasa's 12
const AGE_ROWS: [&str; 3] = [A::SHORT, A::MEDIUM, A::LONG];

/// 44.10-14: the ages of each class of life
fn window(class: &str) -> (f64, f64) {
    match class {
        A::MEDIUM => (32.0, 64.0),
        A::LONG => (64.0, 100.0),
        A::EXTREME => (100.0, 120.0),
        _ => (0.0, 32.0),
    }
}

/// what stands for the years of the two outer classes
fn beyond(class: &str) -> &'static str {
    if class == A::VERY_SHORT { "Up to 20 (Yog Arisht, 43.53)" } else { "Above 100 (44.10-14)" }
}

fn span_name(k: &str) -> &'static str {
    match k {
        "amsa" => "Amsayu",
        "pinda" => "Pindayu",
        _ => "Nisargayu",
    }
}

fn judge(k: &str) -> &'static str {
    match k {
        "amsa" => "Lagna (Bhava Bala)",
        "pinda" => "Sun (Shadbala)",
        _ => "Moon (Shadbala)",
    }
}

/// Python's max(a, b): the first unless the second is larger (max(-0.0, 0.0) is -0.0).
fn pymax(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

fn named(title: impl Into<String>, columns: &[&str], rows: Vec<Vec<String>>) -> Value {
    json!({"title": title.into(), "columns": columns, "rows": rows})
}

#[allow(clippy::too_many_arguments)]
fn section(id: &str, name: &str, source: &str, verdict: String, tables: Vec<Value>, notes: Vec<String>, headline: Option<Value>, primary: bool,
           data: Value) -> Value {
    let mut out = Map::new();
    for (k, v) in [("id", json!(id)), ("name", json!(name)), ("source", json!(source)), ("verdict", json!(verdict)), ("tables", json!(tables)),
                   ("notes", json!(notes)), ("primary", json!(primary)), ("data", data)] {
        out.insert(k.into(), v);
    }
    if let Some(h) = headline {
        out.insert("headline".into(), h);
    }
    Value::Object(out)
}

fn y(x: f64) -> String {
    format!("{x:.2}")
}

fn nth(h: i64) -> String {
    format!("{h}{}", match h {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    })
}

fn names(points: &[usize]) -> String {
    if points.is_empty() { "-".into() } else { points.iter().map(|&p| BODIES[p]).collect::<Vec<_>>().join(", ") }
}

fn yes(on: bool) -> String {
    (if on { "Yes" } else { "-" }).into()
}

fn s(x: &str) -> String {
    x.to_string()
}

/// tables._lon: the longitude text, rounded to 0.01 arc second.
fn lon(x: f64) -> String {
    let h = (py::rem(x, 360.0) * 360000.0).round_ties_even() as i64 % 129600000;
    format!("{} {} {:02}' {:05.2}\"", h / 360000 % 30, SHORT_SIGNS[(h / 10800000) as usize], h % 360000 / 6000, (h % 6000) as f64 / 100.0)
}

/// The years of a three-pairs result, or what stands for them in the classes with no table.
fn span_text(r: &Pairs) -> String {
    match r.years {
        Some(yrs) if yrs != 0 => yrs.to_string(),
        _ => beyond(r.class).into(),
    }
}

fn body_text(label: &str, p: Option<usize>, sign: i64) -> String {
    let name = match p {
        Some(p) if !["Saturn", "Moon", "Lagna"].contains(&label) => format!("{label} {}", BODIES[p]),
        _ => label.to_string(),
    };
    format!("{name} in {} ({})", SIGNS[sign as usize], MODES[sign.rem_euclid(3) as usize])
}

pub(super) fn natal_of(c: &Ctx) -> Result<(Natal, crate::shadbala::Shadbala)> {
    let mut sw = swisseph::lock();
    let sb = crate::shadbala::chart_shadbala(&mut sw, &c.birth, &c.ch, &c.cfg)?;
    let day = crate::ephemeris::day_lords(&mut sw, &c.birth, &c.cfg, c.s.bool("kaala_day_night_separate"), c.s.int("weekday_definition"),
                                          c.s.int("mahakala_definition"))?;
    drop(sw);
    let vai = super::strengths::vaiseshikamsa_of(c, &day)?;
    let f = |k: &str| day[k].as_f64().unwrap_or(0.0);
    let (ghatis, day_length) = (f("janma_ghatis"), f("day_ghatis"));
    let points = c.nine();
    let per = |key: &str| -> [f64; 10] {
        let mut out = [0.0; 10];
        for (i, p) in PLANETS[..7].iter().enumerate() {
            out[i + 1] = sb.get(p, key);
        }
        out
    };
    let bh = super::panel::bhavas(c, 0)?;
    let mut retro = [false; 10];
    for (i, p) in PLANETS.iter().enumerate() {
        retro[i + 1] = c.retrograde(p);
    }
    let mut amsa = [0i64; 10];
    for i in 0..9 {
        amsa[i + 1] = vai[i][2];
    }
    let sp = c.ch.special.as_ref().expect("a chart with its special points");
    let hora = sp.special_lagnas.iter().find(|x| x.0 == "Hora_Lagna").map_or(0.0, |x| x.1);
    let n = Natal::new(points, hora, retro, per("total"), per("percent"), sb.bhavas[0]["total"].as_f64().unwrap_or(0.0), sb.natures, amsa,
                       day["is_day"].as_bool().unwrap_or(false),
                       // 9.14: 3 ghatis either side of the night
                       day_length + f("night_ghatis") - ghatis <= 3.0 || (day_length <= ghatis && ghatis <= day_length + 3.0),
                       day["hora_lord"].as_i64() == Some(2), c.s.bool("combustion_by_motion"), c.s.bool("combustion_classical"),
                       points.iter().map(|&x| house_of(x, &bh) as i64 + 1).collect(), c.s.bool("longevity_orbs"), bh.iter().map(|b| b.1).collect(),
                       c.s.int("longevity_saturn"), c.s.bool("longevity_jupiter"), c.s.bool("longevity_outer_years"));
    Ok((n, sb))
}

fn pairs_section(n: &Natal, r: &Pairs) -> Value {
    let rows: Vec<Vec<String>> = (0..3)
        .map(|i| {
            let ([a, b], (sa, sb), c) = (r.groups[i], r.signs[i], r.classes[i]);
            vec![format!("{} and {}", a.0, b.0), body_text(a.0, a.1, sa), body_text(b.0, b.1, sb), s(c)]
        })
        .collect();
    let mut steps = vec![vec![s("How it is decided"), r.decided.clone()], vec![s("Class before Saturn and Jupiter"), s(r.base)],
                         vec![s("Contributors"), r.contributors.join(", ")], vec![s("Their average degree in the sign"), y(r.average)],
                         vec![s("Saturn (43.47)"), s(r.saturn)], vec![s("Jupiter (43.48)"), s(r.jupiter)], vec![s("Final class"), s(r.class)],
                         vec![s("Span by class and agreement (43.41-44)"), span_text(r)]];
    let has_years = r.years.is_some_and(|x| x != 0);
    if has_years {
        steps.push(vec![s("Rectified inside the class, Jaimini compartment"),
                        format!("{} (the span runs from {} down to {} across the sign)", y(r.rectified.unwrap_or(0.0)), r.years.unwrap_or(0),
                                r.floor.unwrap_or(0.0) as i64)]);
        steps.push(vec![s("Rectified literally, 43.45-46"), format!("{} (full at the start of a sign, nil at its end)", y(r.literal.unwrap_or(0.0)))]);
    }
    let verdict = format!("{}: {} years", r.class, span_text(r)) + &if has_years { format!(", rectified {}", y(r.rectified.unwrap_or(0.0))) } else { String::new() };
    let body = |label: &str, p: Option<usize>, sign: i64| {
        let graha = match p {
            Some(p) if !["Saturn", "Moon", "Lagna"].contains(&label) => json!(AB[p]),
            _ => Value::Null,
        };
        json!({"label": label, "graha": graha, "sign": SHORT_SIGNS[sign as usize], "mode": sign.rem_euclid(3)})
    };
    let pairs: Vec<Value> = (0..3)
        .map(|i| {
            let ([a, b], (sa, sb), c) = (r.groups[i], r.signs[i], r.classes[i]);
            json!({"name": format!("{} and {}", a.0, b.0), "a": body(a.0, a.1, sa), "b": body(b.0, b.1, sb), "class": c, "contributes": c == r.base})
        })
        .collect();
    // 43.45-46: each contributor's degrees in its sign (the nodes counted back), whose average rectifies the span
    let degrees: Vec<Value> = (0..3)
        .filter(|&i| r.classes[i] == r.base)
        .flat_map(|i| r.groups[i].iter().map(|(label, p)| json!({"label": label, "graha": p.map(|p| AB[p]), "deg": A::degrees(n, *p)})))
        .collect();
    let data = json!({"pairs": pairs, "decided": r.decided, "votes": r.votes, "base": r.base, "saturn": r.saturn, "jupiter": r.jupiter, "falls": r.falls,
                      "rises": r.rises, "class": r.class, "years": r.years, "span": span_text(r), "floor": r.floor, "rectified": r.rectified,
                      "average": r.average, "contributors": r.contributors, "degrees": degrees});
    section("pairs", "Three Pairs", "BPHS 43.33-50; Jaimini Upadesa Sutras", verdict,
            vec![named("The three pairs", &["Pair", "First", "Second", "Class"], rows), named("The result", &["Step", "Result"], steps)],
            vec![s("Both movable, or fixed and dual: long. Movable and fixed, or both dual: medium. Movable and dual, or both fixed: short."),
                 s("The compartments are the usual Jaimini reading and are not in our BPHS text. Taken literally, 43.45-46 can drop a long-life chart below its own class."),
                 s("43.47 also records the opposite opinion, that some raise the class when Saturn contributes. This screen lowers it, the verse's first reading, so a short class can fall to very short.")],
            None, true, data)
}

fn reduced(x: f64) -> String {
    if x != 0.0 { format!("{x:.3}") } else { s("-") }
}

fn arc_table(title: &str, n: &Natal, span: &A::Span) -> Value {
    let mut rows: Vec<Vec<String>> = span
        .rows
        .iter()
        .map(|r| {
            let cut = r.lagna_cut.unwrap_or(0.0);
            vec![s(BODIES[r.point]), lon(n.lons[r.point]), r.full.unwrap_or(0).to_string(), y(r.gross), reduced(r.r.visible), yes(r.r.combust),
                 yes(r.r.enemy), if cut != 0.0 { y(cut) } else { s("-") }, y(r.net)]
        })
        .collect();
    rows.push(vec![s("Lagna"), lon(n.lons[0]), s("-"), y(span.lagna), s("-"), s("-"), s("-"), s("-"), y(span.lagna)]);
    rows.push(vec![s("Total"), s(""), s(""), s(""), s(""), s(""), s(""), s(""), y(span.total)]);
    named(format!("{title} (the lagna counted by {})", span.lagna_basis.unwrap_or("navamsas")),
          &["Body", "Longitude", "Full years", "By arc", "Visible half", "Combust", "Enemy sign", "Malefic in lagna", "Net years"], rows)
}

fn amsa_table(n: &Natal, span: &A::Span) -> Value {
    let mut rows: Vec<Vec<String>> = span
        .rows
        .iter()
        .map(|r| {
            let f = match r.factor {
                Some(3) => "x3",
                Some(2) => "x2",
                _ => "-",
            };
            vec![s(BODIES[r.point]), lon(n.lons[r.point]), y(r.gross), s(f), reduced(r.r.visible), yes(r.r.combust), yes(r.r.enemy), y(r.net)]
        })
        .collect();
    rows.push(vec![s("Lagna"), lon(n.lons[0]), y(span.lagna), s("-"), s("-"), s("-"), s("-"), y(span.lagna)]);
    rows.push(vec![s("Total"), s(""), s(""), s(""), s(""), s(""), s(""), y(span.total)]);
    named("Amsayu", &["Body", "Longitude", "Navamsa years", "Trebled or doubled", "Visible half", "Combust", "Enemy sign", "Net years"], rows)
}

fn spans_section(n: &Natal, sp: &Spans) -> Value {
    let keys = ["amsa", "pinda", "nisarga"];
    let verdict = format!("{}: {} years, {}", sp.chosen.iter().map(|k| span_name(k)).collect::<Vec<_>>().join(" and "), y(sp.years),
                          A::class_of_years(sp.years));
    let choice: Vec<Vec<String>> = keys
        .iter()
        .map(|k| {
            vec![s(judge(k)), format!("{:.2}", sp.strength_of(k) / 60.0), format!("{:.0}%", sp.percent_of(k)), s(span_name(k)), y(sp.span(k).total),
                 s(A::class_of_years(sp.span(k).total)), yes(sp.chosen.contains(k))]
        })
        .collect();
    let rows = |span: &A::Span| -> Vec<Value> {
        span.rows
            .iter()
            .map(|r| {
                json!({"graha": AB[r.point], "lon": lon(n.lons[r.point]), "full": r.full, "gross": r.gross, "factor": r.factor.unwrap_or(1),
                       "visible": r.r.visible, "combust": r.r.combust, "enemy": r.r.enemy, "lagnaCut": r.lagna_cut.unwrap_or(0.0), "net": r.net})
            })
            .collect()
    };
    let judges: Vec<Value> = keys
        .iter()
        .enumerate()
        .map(|(i, k)| {
            json!({"id": k, "judge": (["Lagna", "Su", "Mo"][i]), "rupas": sp.strength_of(k) / 60.0, "percent": sp.percent_of(k), "span": span_name(k),
                   "years": sp.span(k).total, "class": A::class_of_years(sp.span(k).total), "chosen": sp.chosen.contains(k)})
        })
        .collect();
    let mut spans = Map::new();
    for k in ["pinda", "amsa", "nisarga"] {
        let x = sp.span(k);
        spans.insert(k.into(), json!({"rows": rows(x), "lagna": x.lagna, "lagnaLon": lon(n.lons[0]), "basis": x.lagna_basis.unwrap_or("navamsas"),
                                      "total": x.total}));
    }
    let data = json!({"judges": judges, "years": sp.years, "class": A::class_of_years(sp.years), "spans": spans});
    section("spans", "Pinda Amsa Nisarga", "BPHS 43.4-22, 43.30-32", verdict,
            vec![named("Which span applies (43.30-32)", &["Bala of", "Rupas", "Of its minimum", "Span it picks", "Years", "Class (44.10-14)", "Chosen"], choice),
                 arc_table("Pindayu", n, &sp.pinda), amsa_table(n, &sp.amsa), arc_table("Nisargayu", n, &sp.nisarga)],
            vec![s("Visible half: the share a graha in the 7th to 12th loses; only the strongest in a bhava loses it. Combust and enemy sign together only halve (43.22)."),
                 s("Strongest against its minimum: the Lagna's Bhava Bala over 7 rupas, the Sun's and Moon's Shadbala over their required rupas."),
                 s("BPHS gives Nisargayu only its fixed years, so it is worked here by the arc and reductions of Pindayu, as later texts do.")],
            None, false, data)
}

struct LifeDeath {
    life: f64,
    death: f64,
    life_lords: Option<f64>,
    death_lords: Option<f64>,
    outcome: &'static str,
}

impl LifeDeath {
    fn json(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("life".into(), json!(self.life));
        m.insert("death".into(), json!(self.death));
        m.insert("lifeLords".into(), json!(self.life_lords));
        m.insert("deathLords".into(), json!(self.death_lords));
        m.insert("outcome".into(), json!(self.outcome));
        m
    }
}

fn rupas_of(sb: &crate::shadbala::Shadbala, h: i64) -> f64 {
    sb.bhavas[(h - 1) as usize]["rupas"].as_f64().unwrap_or(0.0)
}

/// The help: for good longevity the 3rd and 8th bhavas and their lords strong, the 2nd and 7th and theirs weak.
fn life_and_death(n: &Natal, sb: &crate::shadbala::Shadbala) -> LifeDeath {
    let rupas = |hs: [i64; 2]| py::sum(hs.iter().map(|&h| rupas_of(sb, h)));
    let lords = |hs: [i64; 2]| -> Vec<f64> {
        // a set of the lords, iterated as Python's set of small ints is: ascending
        let mut ls: Vec<usize> = hs.iter().map(|&h| n.lord(h)).collect();
        ls.sort();
        ls.dedup();
        ls.into_iter().filter(|p| (1..=7).contains(p)).map(|p| n.percent[p]).collect()
    };
    let mean = |xs: Vec<f64>| if xs.is_empty() { None } else { Some(py::sum(xs.iter().copied()) / xs.len() as f64) };
    let (life, death, life_lords, death_lords) = (rupas([3, 8]), rupas([2, 7]), mean(lords([3, 8])), mean(lords([2, 7])));
    let mut votes = vec![life > death];
    if let (Some(a), Some(b)) = (life_lords, death_lords) {
        votes.push(a > b);
    }
    let outcome = if votes.iter().all(|v| *v) {
        "Supports long life"
    } else if !votes.iter().any(|v| *v) {
        "Shortens life"
    } else {
        "Mixed"
    };
    LifeDeath { life, death, life_lords, death_lords, outcome }
}

fn eighth_section(n: &Natal, sb: &crate::shadbala::Shadbala, av: &Value) -> Value {
    let (pl, sr, ld) = (A::placement(n), A::sun_relation(n), life_and_death(n, sb));
    let strength = |p: usize| if (1..=7).contains(&p) { format!("{:.0}%", n.percent[p]) } else { s("-") };
    let in_bhava = |h: i64| -> Vec<usize> { (1..10).filter(|&p| n.bhava(p) == h).collect() };
    let placed = vec![
        vec![s("Lagna lord"), s(BODIES[pl.lagna_lord]), strength(pl.lagna_lord), s(SIGNS[n.s[pl.lagna_lord] as usize]), nth(n.bhava(pl.lagna_lord))],
        vec![s("8th lord"), s(BODIES[pl.eighth_lord]), strength(pl.eighth_lord), s(SIGNS[n.s[pl.eighth_lord] as usize]), nth(n.bhava(pl.eighth_lord))],
    ];
    let relation = vec![vec![format!("Lagna lord {} towards the Sun", BODIES[sr.lord]), s(sr.relation), s(sr.class.unwrap_or("No reading: the Sun is the lord"))]];
    let (mut houses, mut rows) = (Vec::new(), Vec::new());
    let sav = |sign: i64| av["sav"][sign as usize].as_i64().unwrap_or(0);
    for (h, role) in [(8, "Longevity"), (3, "Vitality"), (2, "Death: the stronger maraka bhava"), (7, "Death")] {
        let (lord, sign) = (n.lord(h), n.house_sign(h));
        let aspects: Vec<usize> = (1..10).filter(|&p| n.aspects(p, sign) && n.house(p) != h).collect();
        rows.push(json!({"house": h, "life": h == 3 || h == 8, "sign": SHORT_SIGNS[sign as usize], "lord": AB[lord], "lordIn": n.bhava(lord),
                         "lordBala": if (1..=7).contains(&lord) { json!(n.percent[lord]) } else { Value::Null }, "rupas": rupas_of(sb, h),
                         "occupants": in_bhava(h).iter().map(|&p| AB[p]).collect::<Vec<_>>(), "aspects": aspects.iter().map(|&p| AB[p]).collect::<Vec<_>>(),
                         "sav": sav(sign)}));
        houses.push(vec![nth(h), s(role), s(SIGNS[sign as usize]), s(BODIES[lord]), nth(n.bhava(lord)), strength(lord), format!("{:.2}", rupas_of(sb, h)),
                         names(&in_bhava(h)), names(&aspects), sav(sign).to_string()]);
    }
    let lords_text = match (ld.life_lords, ld.death_lords) {
        (Some(a), Some(b)) => format!(" (lords {a:.0}% against {b:.0}%)"),
        _ => String::new(),
    };
    let verdict = format!("The stronger lord, {}, is in the {} bhava, a {}: {}. Bhavas of life {:.2} rupas against bhavas of death {:.2}{}: {}.",
                          BODIES[pl.stronger], nth(pl.house), pl.kind.to_lowercase(), pl.class, ld.life, ld.death, lords_text, ld.outcome.to_lowercase());
    let bala = |p: usize| if (1..=7).contains(&p) { json!(n.percent[p]) } else { Value::Null };
    let mut data = Map::new();
    data.insert("placement".into(), json!({"lagnaLord": AB[pl.lagna_lord], "eighthLord": AB[pl.eighth_lord], "lagnaBala": bala(pl.lagna_lord),
                                           "eighthBala": bala(pl.eighth_lord), "lagnaIn": n.bhava(pl.lagna_lord), "eighthIn": n.bhava(pl.eighth_lord),
                                           "stronger": AB[pl.stronger], "house": pl.house, "kind": pl.kind, "class": pl.class}));
    data.insert("sun".into(), json!({"lord": AB[sr.lord], "relation": sr.relation, "class": sr.class}));
    data.insert("houses".into(), json!(rows));
    data.extend(ld.json());
    section("eighth", "8th Bhava", "BPHS 43.71-73, 44.2-5", verdict,
            vec![named("The lagna lord against the 8th lord (43.71-72)", &["Lord", "Graha", "Bala", "Sign", "Bhava"], placed),
                 named("The lagna lord against the Sun (43.72-73)", &["Lord", "Relation", "Gives"], relation),
                 named("Bhavas of life and death", &["Bhava", "Stands for", "Sign", "Lord", "Lord in", "Lord's bala", "Bhava Bala", "Occupants", "Aspected by", "SAV"], houses)],
            vec![s("In a kendra, panaphara or apoklima bhava the stronger lord gives long, medium or short life; bhavas are of the chosen house system."),
                 s("For good longevity the 3rd and 8th and their lords should be strong, the 2nd and 7th and their lords weak (help).")],
            None, false, Value::Object(data))
}

fn date(p: &crate::pydt::DateTime) -> String {
    format!("{:04}-{:02}-{:02}", p.year, p.month, p.day)
}

fn age(p: &Period) -> String {
    format!("{:.1} to {:.1}", pymax(p.t, 0.0), p.t + p.years)
}

fn trines(sign: i64) -> [i64; 3] {
    [0, 4, 8].map(|k| (sign + k).rem_euclid(12))
}

fn occupied_or_aspected(n: &Natal, sign: i64, group: &[usize]) -> bool {
    group.iter().any(|&p| SS::rasi_drishti(n.s[p], sign))
}

fn ad_item(ad: &Period, from_dasa: Option<i64>, aspects: bool, preferred: bool) -> Value {
    json!({"sign": SHORT_SIGNS[ad.lord as usize], "from": date(&ad.start), "to": date(&ad.end), "age": [pymax(ad.t, 0.0), ad.t + ad.years],
           "fromDasa": from_dasa, "aspects": aspects, "preferred": preferred})
}

/// A period's marks, in the order found, and whether it is protected.
type Marks = (Vec<String>, bool);

struct Candidate {
    sign: &'static str,
    age: String,
    from: String,
    to: String,
    marks: Vec<String>,
    period: Period,
    index: usize,
}

/// The dasa's periods with what marks each; a period of the life class's ages that carries a mark and no protection is a
/// candidate (`first`: only the first such period, Varnada's limit). Also the periods as values, for the Starlight view.
fn period_table(title: &str, periods: &[Period], marks: &dyn Fn(i64) -> Marks, windows: bool, wanted: &str, first: bool)
                -> (Value, Vec<String>, Vec<Candidate>, Vec<Map<String, Value>>) {
    let (mut rows, mut found, mut details, mut items) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, p) in periods.iter().enumerate() {
        let (mark_names, guard) = marks(p.lord);
        let window = AGE_ROWS[(i / 4).min(2)];
        let candidate = !mark_names.is_empty() && !guard && (!windows || window == wanted) && !(first && !found.is_empty());
        let sign = SIGNS[p.lord as usize];
        if candidate {
            found.push(format!("{sign} (age {})", age(p)));
            details.push(Candidate { sign, age: age(p), from: date(&p.start), to: date(&p.end), marks: mark_names.clone(), period: p.clone(), index: i });
        }
        let mut row = vec![s(sign), date(&p.start), date(&p.end), age(p)];
        if windows {
            row.push(window.split(' ').next().unwrap_or("").to_string());
        }
        let mut shown = mark_names.clone();
        if guard {
            shown.push(s("Protected"));
        }
        row.push(if shown.is_empty() { s("-") } else { shown.join(", ") });
        row.push(yes(candidate));
        rows.push(row);
        let ads: Vec<Value> = p.antardasas.iter().flatten().filter(|ad| ad.years > 0.0).map(|ad| ad_item(ad, None, false, false)).collect();
        let mut item = Map::new();
        for (k, v) in [("sign", json!(SHORT_SIGNS[p.lord as usize])), ("from", json!(date(&p.start))), ("to", json!(date(&p.end))),
                       ("age", json!([pymax(p.t, 0.0), p.t + p.years])), ("inWindow", json!(windows && window == wanted)), ("marks", json!(mark_names)),
                       ("guarded", json!(guard)), ("candidate", json!(candidate)), ("ads", json!(ads))] {
            item.insert(k.into(), v);
        }
        items.push(item);
    }
    let mut columns = vec!["Rasi", "From", "To", "Age"];
    if windows {
        columns.push("Class of these ages");
    }
    columns.extend(["Marks", "Candidate"]);
    (named(title, &columns, rows), found, details, items)
}

/// Niryana Shoola timing (PVR ch. 22): AD of 6/7/8/12 from MD, or AD of a rasi that aspects the navamsa of the
/// 8th-lord-from-MD; intersection preferred.
fn niryana_antardasas(n: &Natal, md: &Period, opt: &V::VargaOptions) -> Result<(Vec<Vec<String>>, Vec<String>, Vec<Value>)> {
    let md_sign = md.lord;
    let eighth_sign = (md_sign + 7).rem_euclid(12);
    let eighth_lord = SS::sign_lord(eighth_sign, &n.s, &n.lons);
    let d9_sign = V::varga_sign(n.lons[eighth_lord], 9, opt)?;
    let (mut rows, mut preferred, mut items) = (Vec::new(), Vec::new(), Vec::new());
    for ad in md.antardasas.iter().flatten() {
        let ad_sign = ad.lord;
        let from = (ad_sign - md_sign).rem_euclid(12) + 1;
        let from_md = [6, 7, 8, 12].contains(&from);
        let aspects = SS::rasi_drishti(ad_sign, d9_sign);
        if !(from_md || aspects) {
            items.push(ad_item(ad, None, false, false));
            continue;
        }
        let mut reasons = Vec::new();
        if from_md {
            reasons.push(format!("{} from dasa", nth(from)));
        }
        if aspects {
            reasons.push(format!("Aspects D-9 of 8th lord from dasa ({} in {})", BODIES[eighth_lord], SIGNS[d9_sign as usize]));
        }
        let hit = from_md && aspects;
        rows.push(vec![s(SIGNS[md_sign as usize]), s(SIGNS[ad_sign as usize]), date(&ad.start), date(&ad.end), age(ad), reasons.join(", "), yes(hit)]);
        items.push(ad_item(ad, if from_md { Some(from) } else { None }, aspects, hit));
        if hit {
            preferred.push(format!("{} / {} (age {})", SIGNS[md_sign as usize], SIGNS[ad_sign as usize], age(ad)));
        }
    }
    Ok((rows, preferred, items))
}

/// key_info.brahma_rudra_maheswara (JUS 2.1): Brahma; Rudra, the stronger of the lords of the 8th from the lagna and
/// from the 7th; Maheswara from the lord of the 8th from the atmakaraka (the 6th if a node is in either).
pub(super) fn brahma_rudra_maheswara(dc: &DasaChart) -> (usize, usize, usize) {
    let (sg, lons) = (&dc.jc.signs[0], &dc.jc.lons);
    let rudra = SS::stronger_by_dignity(SS::sign_lord((sg[0] + 7).rem_euclid(12), sg, lons), SS::sign_lord((sg[0] + 1).rem_euclid(12), sg, lons), sg, lons);
    let ak = sg[dc.jc.atmakaraka()];
    let mut h = (ak + 7).rem_euclid(12);
    if h == sg[8] || h == sg[9] || ak == sg[8] || ak == sg[9] {
        h = (ak + 5).rem_euclid(12);
    }
    let lord = SS::sign_lord(h, sg, lons);
    let s_ = sg[lord];
    let mahes = if s_ == h || s_ == SS::exaltation(lord) || SS::sign_lord(s_, sg, lons) == lord { SS::sign_lord((s_ + 7).rem_euclid(12), sg, lons) } else { lord };
    (crate::dasa::brahma_planet(dc), rudra, mahes)
}

fn wanted_of(class: &'static str) -> &'static str {
    match class {
        A::VERY_SHORT => A::SHORT,
        A::EXTREME => A::LONG,
        c => c,
    }
}

/// What the Rudra section gives the summary: the section, Niryana Shoola's candidates, their detail and the preferred
/// antardasas.
struct Rudra {
    section: Value,
    found: Vec<String>,
    headline: Vec<Value>,
    preferred: Vec<String>,
}

fn rudra_section(n: &Natal, dc: &DasaChart, c: &Ctx, r: &Pairs, why: &Why, dasa: &dyn Fn(&str) -> Result<Vec<Period>>) -> Result<Rudra> {
    let (brahma, rudra, mahes) = brahma_rudra_maheswara(dc);
    let (second, eighth) = (n.lord(2), n.lord(8));
    let aprani = if rudra == eighth { second } else { eighth };
    let tri = trines(n.s[rudra]);
    let arudha = SS::bhava_arudhas(&n.s, &n.lons, c.s.bool("arudha_exceptions_bhava"), c.s.bool("arudha_nodes"))[0];
    let al_trines = trines(arudha);
    let ak = dc.jc.atmakaraka();
    // the help: AK or Jupiter protects a rasi, unless it is Rudra
    let mut guards: Vec<usize> = Vec::new();
    for p in [ak, 5] {
        if !guards.contains(&p) && p != rudra {
            guards.push(p);
        }
    }
    let wanted = wanted_of(r.class);
    let primary = [n.lord(2), n.lord(7)];
    let mut hitters: Vec<usize> = Vec::new();
    for p in n.malefics.iter().copied().chain(why.iter().map(|x| x.0)) {
        if !hitters.contains(&p) {
            hitters.push(p);
        }
    }
    let opt = c.varga_options();
    let niryana = |sign: i64| -> Marks {
        let guard = occupied_or_aspected(n, sign, &guards);
        let mut m = Vec::new();
        if tri.contains(&sign) {
            m.push(s("Trishoola"));
        }
        if sign == n.house_sign(2) || sign == n.house_sign(7) {
            m.push(s("Maraka rasi"));
        }
        if primary.iter().any(|&p| n.s[p] == sign) {
            m.push(s("Holds a maraka lord"));
        }
        if why.iter().any(|(p, _)| n.s[*p] == sign) {
            m.push(s("Holds a maraka graha"));
        }
        if n.house(rudra) == 12 && n.s[rudra] == sign {
            m.push(s("Rudra in the 12th"));
        }
        (m, guard)
    };
    let shoola = |sign: i64| -> Marks {
        let guard = occupied_or_aspected(n, sign, &guards);
        let mut m = Vec::new();
        if tri.contains(&sign) {
            m.push(s("Trishoola"));
        }
        if al_trines.contains(&sign) {
            m.push(s("AL or its trine"));
        }
        for (k, name) in [(2, "3rd from AL"), (7, "8th from AL")] {
            if sign == (arudha + k).rem_euclid(12) && occupied_or_aspected(n, sign, &hitters) {
                m.push(format!("{name} with a malefic or maraka on it"));
            }
        }
        (m, guard)
    };
    let varnada_sign = dc.varnada_sign.unwrap_or(0);
    let varnada = |sign: i64| -> Marks {
        if trines(varnada_sign).contains(&sign) && occupied_or_aspected(n, sign, &n.malefics) {
            (vec![s("Kona of the Varnada, a malefic on it")], false)
        } else {
            (Vec::new(), false)
        }
    };
    let ns_periods = dasa("niryana_shoola_dasa")?;
    let (ns, ns_found, ns_details, mut ns_items) = period_table("Niryana Shoola dasa: the motion of prana", &ns_periods, &niryana, true, wanted, false);
    let (sh, _, _, sh_items) = period_table("Shoola dasa: the motion of Shiva", &dasa("shoola_dasa")?, &shoola, true, wanted, false);
    let vd_periods: Vec<Period> = dasa("varnada_dasa")?.into_iter().filter(|p| p.years > 0.0 && p.t < 120.0).collect();
    let (vd, _, _, vd_items) = period_table("Varnada dasa (5.16-20)", &vd_periods, &varnada, false, wanted, true);

    let (mut ad_rows, mut preferred_ads, mut headline) = (Vec::new(), Vec::new(), Vec::new());
    for d in &ns_details {
        let (rows, pref, items) = niryana_antardasas(n, &d.period, &opt)?;
        ns_items[d.index].insert("ads".into(), json!(items));
        ad_rows.extend(rows);
        preferred_ads.extend(pref.clone());
        headline.push(json!({"sign": d.sign, "age": d.age, "from": d.from, "to": d.to, "marks": d.marks, "preferredAds": pref}));
    }
    let ad_table = named("Niryana Shoola antardasas of the candidate mahadasas (help)", &["Maha", "Antar", "From", "To", "Age", "Why", "Preferred"], ad_rows);
    let row = |name: &str, p: usize, how: &str| vec![s(name), s(BODIES[p]), s(SIGNS[n.s[p] as usize]), nth(n.house(p)), s(how)];
    let who = vec![
        row("Prani Rudra", rudra, "The stronger of the lords of the 2nd and 8th"),
        row("Aprani Rudra", aprani, "The weaker of them"),
        row("Maheshwara", mahes, "From the 8th from the atmakaraka: the Key Info rule"),
        row("Brahma", brahma, "Starts the Brahma and Sthira dasas"),
        row("Atmakaraka", ak, "Protects a rasi it occupies or aspects"),
        vec![s("Arudha Lagna"), s("-"), s(SIGNS[arudha as usize]), nth((arudha - n.s[0]).rem_euclid(12) + 1), s("Its trines and 3rd and 8th matter in Shoola dasa")],
    ];
    let moon_on: Vec<&str> = [1i64, 7].iter().filter(|&&x| SS::rasi_drishti(n.s[2], x)).map(|&x| SIGNS[x as usize]).collect();
    let tris: Vec<Vec<String>> = tri
        .iter()
        .map(|&x| vec![s(SIGNS[x as usize]), nth((x - n.s[rudra]).rem_euclid(12) + 1), names(&(1..10).filter(|&p| n.s[p] == x).collect::<Vec<_>>())])
        .collect();
    let ad_note = if preferred_ads.is_empty() { String::new() } else { format!("; preferred antardasas: {}", preferred_ads.join("; ")) };
    let verdict = format!("Rudra is {} in {}. Trishoola rasis: {}. For {}, Niryana Shoola points to {}{}.", BODIES[rudra], SIGNS[n.s[rudra] as usize],
                          tri.iter().map(|&x| SIGNS[x as usize]).collect::<Vec<_>>().join(", "), r.class,
                          if ns_found.is_empty() { s("none of its periods") } else { ns_found.join("; ") }, ad_note);
    let place = |name: &str, p: usize| json!({"name": name, "graha": AB[p], "sign": SHORT_SIGNS[n.s[p] as usize], "house": n.house(p)});
    let data = json!({"who": [place("Rudra", rudra), place("Aprani Rudra", aprani), place("Maheshwara", mahes), place("AK", ak),
                              {"name": "AL", "graha": null, "sign": SHORT_SIGNS[arudha as usize], "house": (arudha - n.s[0]).rem_euclid(12) + 1}],
                      "trishoola": tri.iter().map(|&x| SHORT_SIGNS[x as usize]).collect::<Vec<_>>(), "class": r.class,
                      "rudraYoga": ([1i64, 7].iter().filter(|&&x| SS::rasi_drishti(n.s[2], x)).map(|&x| SHORT_SIGNS[x as usize]).collect::<Vec<_>>()),
                      "dasas": [{"id": "niryana", "name": "Niryana Shoola", "periods": ns_items}, {"id": "shoola", "name": "Shoola", "periods": sh_items},
                                {"id": "varnada", "name": "Varnada", "periods": vd_items}]});
    let tables = vec![named("Rudra and the other deities", &["Name", "Graha", "Sign", "Bhava", "How it is found"], who),
                      named("Trishoola rasis: the trines from Rudra", &["Rasi", "From Rudra", "Occupants"], tris), ns, ad_table, sh, vd];
    let section = section("rudra", "Rudra Trishoola", "JUS 2.2-2.3; PVR ch. 23; BPHS 5.16-20", verdict, tables,
                          vec![s("Niryana Shoola is the primary death timer: praana hitting Trishoola or a maraka rasi. Prefer antardasas that are the 6th, 7th, 8th or 12th from the dasa rasi, or that aspect the navamsa of the 8th lord from the dasa; a rasi common to both is strongest."),
                               s("Shoola dasa is secondary: Shiva's force hitting AL trines or the 3rd/8th from AL."),
                               format!("A rasi occupied or aspected by the atmakaraka or Jupiter usually does not kill, unless that graha is Rudra. Rudra yoga (Moon's rasi aspect on Taurus or Scorpio): {}.",
                                       if moon_on.is_empty() { s("absent") } else { moon_on.join(", ") }),
                               s("The last 4 periods of a dasa stand for long life, the middle 4 for medium and the first 4 for short.")],
                          None, true, data);
    Ok(Rudra { section, found: ns_found, headline, preferred: preferred_ads })
}

/// A maraka's reason as a short label and its verse: "Malefic with the 2nd lord (44.3)" -> ("with 2nd lord", "44.3").
fn chip(reason: &str) -> Value {
    let inner = &reason[..reason.len() - 1];
    let (text, verse) = inner.rsplit_once(" (").unwrap_or((inner, ""));
    let mut text = text.to_string();
    // re.sub(r"Lord of the (\w+)", r"\1 lord", text)
    while let Some(i) = text.find("Lord of the ") {
        let rest = &text[i + "Lord of the ".len()..];
        let w: String = rest.chars().take_while(|ch| ch.is_alphanumeric() || *ch == '_').collect();
        if w.is_empty() {
            break;
        }
        text = format!("{}{} lord{}", &text[..i], w, &rest[w.len()..]);
    }
    for (a, b) in [("Malefic in the ", "in "), ("Malefic with the ", "with "), ("Malefic aspecting the ", "aspects "), ("Benefic with the ", "with "),
                   ("Node in the ", "in "), ("Node with", "with"), ("Exclusive malefic", "owns only bad houses"),
                   ("Saturn related to a maraka", "tied to a maraka"), ("Rahu for Scorpio or Capricorn lagna", "Sc or Cp lagna")] {
        text = text.replace(a, b);
    }
    json!({"label": text, "verse": verse})
}

/// key_info.lords_of_sign: the lord's name as the view prints it; both lords for Aquarius only.
pub(super) fn lords_of_sign(sign: i64) -> &'static str {
    if sign == 10 {
        return "Saturn and Rahu";
    }
    ["Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Saturn", "Jupiter"][sign as usize]
}

/// key_info.malicious_divisions: the lords of the 64th navamsa (PM 8.61) and the 22nd drekkana (PM 9.4) from the lagna
/// and from the Moon; both are the point + 210 degrees.
pub(super) fn malicious_divisions(lagna: f64, moon: f64) -> Result<Vec<(String, &'static str)>> {
    let (x, yy) = (py::rem(lagna + 210.0, 360.0), py::rem(moon + 210.0, 360.0));
    let mut rows = vec![(s("The 64th navamsa"), lords_of_sign(V::d9(x, 0)))];
    for (nm, sc) in [("Pararsara", 0), ("Parivritti traya", 1), ("Somanatha", 2), ("Uma-Shambhu", 4)] {
        rows.push((format!("The 22nd {nm} drekkana"), lords_of_sign(V::d3(x, sc)?)));
    }
    rows.push((s("The 64th navamsa from Moon"), lords_of_sign(V::d9(yy, 0))));
    for (nm, sc) in [("Parasara", 0), ("Parivritti traya", 1), ("Somanatha", 2), ("Uma-Shambhu", 4), ("Jagannatha", 3)] {
        rows.push((format!("The 22nd {nm} drekkana from Moon"), lords_of_sign(V::d3(yy, sc)?)));
    }
    rows.push((s("The 22nd Jagannatha drekkana"), lords_of_sign(V::d3(x, 3)?)));
    Ok(rows)
}

fn maraka_section(n: &Natal, dc: &DasaChart, r: &Pairs, why: &Why, dasa: &dyn Fn(&str) -> Result<Vec<Period>>) -> Result<Value> {
    let mds = dasa("vimsottari_dasa")?;
    let (lo, hi) = window(r.class);
    let (mut rows, mut periods) = (Vec::new(), Vec::new());
    let prime_set: Vec<usize> = why.iter().filter(|(_, rs)| A::prime(rs)).map(|x| x.0).collect();
    for md in &mds {
        if A::has(why, md.lord as usize) {
            for ad in md.antardasas.iter().flatten() {
                if A::has(why, ad.lord as usize) && ad.t + ad.years > lo && ad.t < hi {
                    rows.push(vec![format!("{} / {}", BODIES[md.lord as usize], BODIES[ad.lord as usize]), date(&ad.start), date(&ad.end), age(ad)]);
                    periods.push(json!({"md": AB[md.lord as usize], "ad": AB[ad.lord as usize], "from": date(&ad.start), "to": date(&ad.end),
                                        "age": [pymax(ad.t, 0.0), ad.t + ad.years],
                                        "prime": prime_set.contains(&(md.lord as usize)) && prime_set.contains(&(ad.lord as usize))}));
                }
            }
        }
    }
    let sorted = A::sorted(why);
    let planets: Vec<Vec<String>> = sorted.iter().map(|&p| vec![s(BODIES[p]), A::reasons(why, p).join("; ")]).collect();
    let star = |i: i64| crate::data::string("nakshatras", i as usize);
    let moon = n.lons[2] + dc.correction;
    let stars = A::maraka_stars(moon);
    let star_rows: Vec<Vec<String>> = stars.iter().map(|x| vec![s(x.name), x.count.to_string(), s(star(x.star)), s(x.lord), s(x.for_)]).collect();
    let malicious = malicious_divisions(n.lons[0], n.lons[2])?;
    let cancer = vec![vec![s("Lords of the 2nd and 12th from Cancer"), s("Sun, Mercury"),
                           format!("Death with a malefic Moon, disease with a benefic one: the Moon is {} here", if n.benefic(2) { "benefic" } else { "malefic" })]];
    let death = A::death_circumstances(n);
    let mut death_rows: Vec<Vec<String>> = death.manners.iter().map(|m| vec![s("Manner"), m.clone()]).collect();
    death_rows.extend([vec![s("Place (3rd's mode)"), s(death.place)], vec![s("Place quality (3rd)"), s(death.shrine_3rd)],
                       vec![s("Shrine reading (8th)"), s(death.shrine_8th)], vec![s("Consciousness"), s(death.consciousness)]]);
    let verdict = format!("Marakas: {}. In the ages of {} ({} to {}) {} Vimsottari periods have marakas for both lords.", names(&sorted), r.class, lo as i64,
                          hi as i64, rows.len());
    let wanted = wanted_of(r.class);
    let mut by_prime = sorted.clone();
    by_prime.sort_by_key(|p| (!prime_set.contains(p), *p));
    // stable: the prime periods first
    let mut ordered: Vec<&Value> = periods.iter().filter(|p| p["prime"] == json!(true)).collect();
    ordered.extend(periods.iter().filter(|p| p["prime"] != json!(true)));
    let lord_ab = |name: &str| AB[PLANETS.iter().position(|p| *p == name).map_or(0, |i| i + 1)];
    let data = json!({
        "grahas": by_prime.iter().map(|&p| json!({"graha": AB[p], "prime": prime_set.contains(&p), "reasons": A::reasons(why, p).iter().map(|x| chip(x)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "class": r.class, "window": [lo, hi], "periods": ordered,
        "stars": stars.iter().map(|x| json!({"name": x.name, "count": x.count, "nakshatra": star(x.star), "lord": lord_ab(x.lord), "current": x.for_ == wanted})).collect::<Vec<_>>(),
        "readings": [["Manner", death.manners.join("; ")], ["Place", death.place], ["Place quality", death.shrine_3rd], ["Shrine", death.shrine_8th],
                     ["Consciousness", death.consciousness],
                     ["2nd and 12th from Cn", format!("Su, Me: {}", if n.benefic(2) { "disease, the Moon being benefic" } else { "death, the Moon being malefic" })]],
        // the Parasara rows of malicious_divisions: from the lagna, then from the Moon
        "divisions": [["64th navamsa", malicious[0].1], ["22nd drekkana", malicious[1].1], ["64th navamsa from Mo", malicious[5].1], ["22nd drekkana from Mo", malicious[6].1]],
    });
    Ok(section("marakas", "Marakas", "BPHS 44", verdict,
               vec![named("Maraka grahas", &["Graha", "Why"], planets),
                    named("Manner and place of death (44.25-39)", &["Topic", "Reading"], death_rows),
                    named("Stars from the birth star (44.15-21)", &["Star", "Count", "Nakshatra", "Lord", "Class of life"], star_rows),
                    named("Other lords (44.15-21)", &["Rule", "Graha", "Effect"], cancer),
                    named("The 22nd drekkana and 64th navamsa", &["Division", "Lord"], malicious.iter().map(|(a, b)| vec![a.clone(), s(b)]).collect()),
                    named("Vimsottari periods with marakas for both lords, in the ages of the life class", &["Period", "From", "To", "Age"], rows)],
               vec![s("The 2nd is the stronger maraka bhava. In a chart with many marakas they cause disease and trouble, not only death (44.15-21)."),
                    s("Rahu and Ketu become marakas in the 1st, 7th, 8th or 12th, with or 7th from a maraka lord, or for Scorpio/Capricorn lagna (44.22-24)."),
                    s("Manner and place readings are classical significations for study, not medical or forensic claims.")],
               None, true, data))
}

fn ashtakavarga_section(n: &Natal, av: &Value) -> (Value, f64) {
    let bav: Vec<Vec<i64>> = av["bav"].as_array().map_or(Vec::new(), |rows| {
        rows.iter().map(|r| r.as_array().map_or(Vec::new(), |x| x.iter().map(|v| v.as_i64().unwrap_or(0)).collect())).collect()
    });
    let (rows_y, _, years) = A::ashtakavarga_years(&bav);
    let mut rows: Vec<Vec<String>> = ["Lagna"].iter().chain(PLANETS[..7].iter()).zip(&bav).zip(&rows_y)
        .map(|((name, row), yy)| {
            let mut v = vec![s(name)];
            v.extend(row.iter().map(|x| x.to_string()));
            v.push(y(*yy));
            v
        })
        .collect();
    let pinda = av["pindas"][7][0].as_i64().unwrap_or(0);
    let sat = A::saturn_ashtakavarga(&bav[7], pinda, n.s[0], n.s[7]);
    let star = |i: i64| crate::data::string("nakshatras", i as usize);
    let distress = vec![vec![s("Rekhas from the lagna to Saturn"), sat.lagna_to_saturn.to_string()],
                        vec![s("Rekhas from Saturn to the lagna"), sat.saturn_to_lagna.to_string()],
                        vec![s("Their total, with an Arishta dasa running"), sat.total.to_string()]];
    let or_dash = |v: Vec<&str>| if v.is_empty() { s("-") } else { v.join(", ") };
    let pinda_rows = vec![vec![s("Yoga pinda of Saturn"), pinda.to_string()], vec![s("Rekhas in the 8th from Saturn"), sat.rekhas.to_string()],
                          vec![s("Their product"), sat.product.to_string()],
                          vec![s("Saturn's transit of these nakshatras"), or_dash(sat.stars.iter().map(|&x| star(x)).collect())],
                          vec![s("Saturn's transit of these rasis"), or_dash(sat.signs.iter().map(|&x| SIGNS[x as usize]).collect())]];
    let verdict = format!("{} years, {}", y(years), A::class_of_years(years));
    let data = json!({"rows": bav.iter().zip(&rows_y).enumerate().map(|(i, (row, yy))| json!({"name": AB[i], "rekhas": row, "years": yy})).collect::<Vec<_>>(),
                      "years": years, "class": A::class_of_years(years), "distress": [sat.lagna_to_saturn, sat.saturn_to_lagna, sat.total],
                      "saturn": {"pinda": pinda, "rekhas": sat.rekhas, "product": sat.product, "stars": sat.stars.iter().map(|&x| star(x)).collect::<Vec<_>>(),
                                 "signs": sat.signs.iter().map(|&x| SHORT_SIGNS[x as usize]).collect::<Vec<_>>()}});
    let mut half = vec![s("Half of the sum")];
    half.extend(std::iter::repeat_n(s(""), 12));
    half.push(y(years));
    rows.push(half);
    let mut cols = vec!["Ashtakavarga"];
    cols.extend(SHORT_SIGNS);
    cols.push("Years");
    (section("ashtakavarga", "Ashtakavarga", "BPHS 71.1-4, 70.37-42", verdict,
             vec![named("Rekhas in each ashtakavarga, and their years (71.1-4)", &cols, rows), named("Ages of distress (70.37-40)", &["Count", "Age"], distress),
                  named("Saturn's transits (70.41-42)", &["Step", "Result"], pinda_rows)],
             vec![s("0 rekhas give 2 days, 1 gives 1.5, 2 gives 1, 3 gives half a day, 4 gives 7.5 days; 5 give 2 years, 6 give 4, 7 give 6, 8 give 8. A year here has 360 days.")],
             None, false, data),
     years)
}

type Found = Vec<(&'static str, &'static str, &'static str, bool)>;

fn rule_rows(found: &Found) -> Vec<Vec<String>> {
    let mut v: Vec<&(&str, &str, &str, bool)> = found.iter().filter(|x| x.3).collect();
    v.extend(found.iter().filter(|x| !x.3));
    v.iter().map(|x| vec![s(x.0), s(x.2), s(x.1), yes(x.3)]).collect()
}

fn yogas_section(n: &Natal) -> (Value, [usize; 4]) {
    let (long_, short, arishta, antidote) = (A::rules(n, &A::LONG_LIFE), A::rules(n, &A::SHORT_LIFE), A::rules(n, &A::BALARISHTA), A::rules(n, &A::ANTIDOTES));
    let count = |rows: &Found| rows.iter().filter(|x| x.3).count();
    let columns = ["Verse", "Condition", "Gives", "Present"];
    let counts = [count(&long_), count(&short), count(&arishta), count(&antidote)];
    let verdict = format!("Present: {} long-life yogas, {} short-life yogas, {} Balarishtas, {} antidotes.", counts[0], counts[1], counts[2], counts[3]);
    let as_json = |rows: &Found| rows.iter().map(|x| json!({"verse": x.0, "gives": x.1, "condition": x.2, "present": x.3})).collect::<Vec<_>>();
    let data = json!({"groups": [{"id": "long", "name": "Long life", "rules": as_json(&long_)}, {"id": "short", "name": "Short and medium life", "rules": as_json(&short)},
                                 {"id": "arishta", "name": "Balarishta", "rules": as_json(&arishta)}, {"id": "antidotes", "name": "Antidotes", "rules": as_json(&antidote)}]});
    let orbs = if n.orbs {
        "; yuti and drishti within the smaller of the two deeptamsas, drishti on a bhava within the graha's deeptamsa of its cusp (Settings: Longevity)"
    } else {
        ""
    };
    (section("yogas", "Yogas and Arishta", "BPHS 43.55-78, 9.3-23, 10.2-8", verdict,
             vec![named("Yogas of long life (43.55-70)", &columns, rule_rows(&long_)), named("Yogas of short and medium life (43.74-78)", &columns, rule_rows(&short)),
                  named("Balarishta: evils at birth (9.3-23)", &columns, rule_rows(&arishta)), named("Antidotes (10.2-8)", &columns, rule_rows(&antidote))],
             vec![format!("Evils at birth run up to the 24th year, so no definite span should be fixed before it (9.2). Aspects are graha drishti{orbs}. Strong means Shadbala at or above the rupas required."),
                  s("All the malefics means the Sun, Mars, Saturn and a malefic Moon or Mercury; the nodes cannot both sit in such bhavas.")],
             None, false, data),
     counts)
}

/// longevity.sections: Summary, Three Pairs, Marakas, Rudra/Niryana, then the corroborating spans, 8th house,
/// Ashtakavarga and yogas. `dasa(key)`: a natal dasa of this chart, as the Dasas tab builds it.
fn sections(c: &Ctx, dasa: &dyn Fn(&str) -> Result<(DasaChart, Vec<Period>)>) -> Result<Vec<Value>> {
    let (n, sb) = natal_of(c)?;
    let (dc, _) = dasa("vimsottari_dasa")?;
    let mds = |key: &str| dasa(key).map(|x| x.1);
    let r = A::three_pairs(&n);
    let sp = A::spans(&n)?;
    let why = A::marakas(&n);
    let (pl, sr) = (A::placement(&n), A::sun_relation(&n));
    let av = super::av::view(c, 1, None)?;
    let (av_sec, av_years) = ashtakavarga_section(&n, &av);
    let rudra = rudra_section(&n, &dc, c, &r, &why, &mds)?;
    let (yoga_sec, [long_n, short_n, arishta_n, antidote_n]) = yogas_section(&n);
    let ld = life_and_death(&n, &sb);
    let (life, death) = (ld.life, ld.death);
    let sorted = A::sorted(&why);
    let rect = |r: &Pairs| if r.years.is_some_and(|x| x != 0) { format!(" (rectified {})", y(r.rectified.unwrap_or(0.0))) } else { String::new() };

    // Primary rows first, then corroboration
    let preferred3 = if rudra.preferred.is_empty() {
        s("-")
    } else {
        rudra.preferred.iter().take(3).cloned().collect::<Vec<_>>().join("; ") + if rudra.preferred.len() > 3 { "…" } else { "" }
    };
    let primary_rows = vec![
        vec![s("Three pairs: Lagna lord + 8th lord, Saturn + Moon, Lagna + Hora Lagna"), s("BPHS 43.33-50"), s(r.class), span_text(&r) + &rect(&r), s("primary")],
        vec![format!("Marakas: {}", names(&sorted)), s("BPHS 44"), format!("{} killers", why.len()), s("-"), s("primary")],
        vec![s("Niryana Shoola: Trishoola or maraka rasi in the ages of the class"), s("PVR ch. 22"),
             if rudra.found.is_empty() { s("None") } else { rudra.found.join("; ") }, preferred3, s("primary")],
    ];
    let mut secondary_rows = vec![vec![format!("The span chosen by the strongest of Lagna, Sun and Moon against their minimums: {}",
                                               sp.chosen.iter().map(|k| span_name(k)).collect::<Vec<_>>().join(" and ")),
                                       s("BPHS 43.30-32"), s(A::class_of_years(sp.years)), y(sp.years), s("secondary")]];
    for (k, src) in [("pinda", "BPHS 43.4-15"), ("amsa", "BPHS 43.18-22"), ("nisarga", "BPHS 43.16-17")] {
        secondary_rows.push(vec![s(span_name(k)), s(src), s(A::class_of_years(sp.span(k).total)), y(sp.span(k).total), s("secondary")]);
    }
    secondary_rows.extend([
        vec![format!("The stronger of the lagna and 8th lords, {} in the {}", BODIES[pl.stronger], nth(pl.house)), s("BPHS 43.71-72"), s(pl.class), s("-"), s("secondary")],
        vec![format!("The lagna lord {} and the Sun: {}", BODIES[sr.lord], sr.relation.to_lowercase()), s("BPHS 43.72-73"), s(sr.class.unwrap_or("-")), s("-"), s("secondary")],
        vec![s("Bhavas of life (3+8) vs death (2+7)"), s("BPHS 44.2-5; help"), format!("{}: life {life:.2} / death {death:.2} rupas", ld.outcome), s("-"), s("secondary")],
        vec![s("Ashtakavarga rekhas"), s("BPHS 71.1-4"), s(A::class_of_years(av_years)), y(av_years), s("secondary")],
        vec![s("Yogas of long life"), s("BPHS 43.55-70"), format!("{long_n} present"), s("-"), s("secondary")],
        vec![s("Yogas of short and medium life"), s("BPHS 43.74-78"), format!("{short_n} present"), s("-"), s("secondary")],
        vec![s("Balarishta, with its antidotes"), s("BPHS 9, 10"), format!("{arishta_n} present; antidotes present: {antidote_n}"), s("-"), s("secondary")],
    ]);
    // (name, class, years or None, the sub tab that works it); the three spans are one method, the chosen one's years
    let pairs_figure = match c.s.str("longevity_pairs_figure") {
        "literal" => r.literal,
        _ => r.rectified,
    };
    let mut methods: Vec<(String, &str, Option<f64>, &str)> = vec![
        (s("Three pairs"), r.class, pairs_figure, "pairs"),
        (s("Pindayu"), A::class_of_years(sp.pinda.total), Some(sp.pinda.total), "spans"),
        (s("Amsayu"), A::class_of_years(sp.amsa.total), Some(sp.amsa.total), "spans"),
        (s("Nisargayu"), A::class_of_years(sp.nisarga.total), Some(sp.nisarga.total), "spans"),
        (s("Ashtakavarga"), A::class_of_years(av_years), Some(av_years), "ashtakavarga"),
        (s("Lagna/8th lord"), pl.class, None, "eighth"), // the rules that give only a class come last
    ];
    if let Some(cl) = sr.class {
        methods.push((s("Lagna lord vs Sun"), cl, None, "eighth"));
    }
    let mut class_methods: Vec<(String, &str)> = methods.iter().filter(|m| m.3 != "spans").map(|m| (m.0.clone(), m.1)).collect();
    class_methods.insert(1, (s("Chosen span"), A::class_of_years(sp.years)));
    let agree: Vec<&String> = class_methods.iter().filter(|(_, cl)| *cl == r.class).map(|(nm, _)| nm).collect();
    let chosen_names: Vec<&str> = sp.chosen.iter().map(|k| span_name(k)).collect();

    let mut headline = json!({
        "class": r.class,
        "pairYears": r.years,
        "pairSpan": span_text(&r),
        "rectified": r.rectified,
        "marakas": sorted.iter().map(|&p| json!({"planet": BODIES[p], "why": A::reasons(&why, p)})).collect::<Vec<_>>(),
        "niryana": rudra.headline,
        "preferredAds": rudra.preferred,
        "span": {
            "chosen": chosen_names,
            "years": sp.years,
            "class": A::class_of_years(sp.years),
            "judges": (["amsa", "pinda", "nisarga"].iter().map(|k| json!({"judge": judge(k), "rupas": py::round(sp.strength_of(k) / 60.0, 2),
                                                                         "percent": py::round(sp.percent_of(k), 1), "span": span_name(k),
                                                                         "years": sp.span(k).total, "chosen": sp.chosen.contains(k)})).collect::<Vec<_>>()),
        },
        "lifeDeath": {"life": life, "death": death},
        "corroboration": {"agree": agree, "total": class_methods.len(), "methods": class_methods.iter().map(|(a, b)| json!({"name": a, "class": b})).collect::<Vec<_>>()},
        "yogas": {"long": long_n, "short": short_n, "balarishta": arishta_n, "antidotes": antidote_n},
        "methods": methods.iter().map(|(name, cl, yy, tab)| json!({"name": name, "class": cl, "years": yy, "tab": tab, "agrees": *cl == r.class,
                                                                    "chosen": chosen_names.contains(&name.as_str())})).collect::<Vec<_>>(),
        "primeMarakas": sorted.iter().filter(|&&p| A::prime(A::reasons(&why, p))).map(|&p| AB[p]).collect::<Vec<_>>(),
    });
    let verdict = format!("{} · {} years from the pairs{}. Marakas: {}. Niryana: {}.", r.class, span_text(&r), rect(&r),
                          if sorted.is_empty() { s("none") } else { names(&sorted) },
                          if rudra.found.is_empty() { s("no candidate in class window") } else { rudra.found.join("; ") });
    let marakas_sec = maraka_section(&n, &dc, &r, &why, &mds)?;
    let prime_periods: Vec<Value> = marakas_sec["data"]["periods"].as_array().map_or(Vec::new(), |v| v.iter().filter(|p| p["prime"] == json!(true)).cloned().collect());
    headline["periods"] = json!(prime_periods);
    let summary = section("summary", "Summary", "BPHS primary path + corroboration", verdict,
                          vec![named("Primary methods", &["Method", "Source", "Result", "Years", "Weight"], primary_rows),
                               named("Corroborating methods", &["Method", "Source", "Result", "Years", "Weight"], secondary_rows)],
                          vec![s("Read class from the three pairs, killers from the marakas, and timing from Niryana Shoola (help). Pinda/Amsa/Nisarga and the other rows corroborate; the texts need not agree."),
                               s("Short life is before 32, medium to 64, long to 100, and beyond that supreme (44.10-14). Longevity cannot be fixed before age 20 (44.10-14).")],
                          Some(headline), true, json!({}));
    Ok(vec![summary, pairs_section(&n, &r), marakas_sec, rudra.section, spans_section(&n, &sp), eighth_section(&n, &sb, &av), av_sec, yoga_sec])
}

/// POST /api/longevity
pub fn longevity(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let c = super::found(ctx::from_body(&b))?;
    super::modes::found_or_overflow(sections(&c, &|key| super::dasa::natal_dasa(&c, key)).map(Value::Array))
}
