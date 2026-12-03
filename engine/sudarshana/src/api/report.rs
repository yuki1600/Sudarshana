//! Edit > Copy basic calculations and Copy complete calculations (server/report.py): POST /api/report, the whole chart as
//! text: Core Info, the Key Info list, the charts (South Indian), the karakas, the ashtakavarga, the strengths and the
//! avasthas, and the dasas with their antardasas. Each part is the view's own, written as the Python writes it.

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANET_ABBR, SIGNS};
use super::keyinfo::points_table;
use super::panel::{panel_of, Spec};
use super::{ask, basics, body, dasa, found, strengths, tables, Request};
use crate::coerce;
use crate::dasa::catalogue;
use crate::dasa::kalachakra::{kalachakra_sign, KALACHAKRA_YEARS};
use crate::dasa::Clock;
use crate::error::{Error, Result};
use crate::py;

fn round(x: f64) -> Result<i64> {
    if x.is_finite() { Ok(x.round_ties_even() as i64) } else { Err(Error::Value("cannot convert float to integer".into())) }
}

/// report._lon: "%2d Sg 01' 02.03\"", rounded to 0.01 arc second.
fn lon_text(x: f64) -> Result<String> {
    let h = round(py::rem(x, 360.0) * 360000.0)?.rem_euclid(129_600_000);
    Ok(format!("{:2} {} {:02}' {:05.2}\"", (h / 360_000) % 30, SIGNS[(h / 10_800_000) as usize], h % 360_000 / 6000, (h % 6000) as f64 / 100.0))
}

/// `"%-n s" % s`: left-justified in `n` characters.
fn ljust(s: &str, n: usize) -> String {
    let k = s.chars().count();
    if k >= n { s.to_string() } else { format!("{s}{}", " ".repeat(n - k)) }
}

fn header(c: &Ctx, name: &str, title: &str, place: &str) -> Result<Vec<String>> {
    let core = basics::core_info(c)?;
    let line = |k: &str| -> String {
        let v = core.iter().find(|[l, _]| l == k).map_or("", |[_, v]| v.as_str());
        format!("{} {v}", ljust(&format!("{k}:"), 14))
    };
    let mut out = vec![name.to_string(), String::new(), title.to_string(), String::new()];
    out.extend(["Date", "Time", "Time Zone", "Place"].iter().map(|k| line(k)));
    if !place.is_empty() {
        out.push(format!("{} {place}", ljust("", 14)));
    }
    out.push(line("Altitude"));
    out.push(String::new());
    out.extend(["Lunar Yr-Mo", "Tithi", "Vedic Weekday", "Nakshatra", "Yoga", "Karana", "Hora Lord", "Mahakala Hora", "Kaala Lord"].iter().map(|k| line(k)));
    out.push(String::new());
    out.extend(["Sunrise", "Sunset", "Janma Ghatis"].iter().map(|k| line(k)));
    out.push(String::new());
    out.extend(["Ayanamsa", "Sidereal Time"].iter().map(|k| line(k)));
    out.push(String::new());
    Ok(out)
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        v => v.to_string(),
    }
}

fn points(c: &Ctx) -> Result<Vec<String>> {
    let mut out = vec!["Body                    Longitude        Nakshatra Pada Rasi Navamsa".to_string(), String::new()];
    for r in points_table(c, 1, &[], &[])? {
        // the nodes too, by their motion
        let karaka = if r["karaka"].is_null() { String::new() } else { format!(" - {}", text(&r["karaka"])) };
        let label = format!("{}{}{karaka}", text(&r["name"]), if r["retrograde"] == true { " (R)" } else { "" });
        let sign = |k: &str| -> Result<&str> {
            let g = r[k].as_i64().unwrap_or(0);
            SIGNS.get(if g < 0 { (g + 12) as usize } else { g as usize }).copied().ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))
        };
        out.push(format!("{}{}{}{}{}{}", ljust(&label, 24), ljust(&lon_text(r["lon"].as_f64().unwrap_or(0.0))?, 17), ljust(&text(&r["nakshatra"]), 10),
                         ljust(&r["pada"].as_i64().unwrap_or(0).to_string(), 5), ljust(sign("rasi")?, 5), sign("navamsa")?));
    }
    out.push(String::new());
    Ok(out)
}

/// report.chart_box: the varga's South Indian chart, a retrograde graha marked in every varga.
fn chart_box(c: &Ctx, d: i64) -> Result<Vec<String>> {
    let spec = Spec { kind: "varga".into(), d, ..Spec::default() };
    let p = panel_of(c, &spec, "standard", &Map::new(), &[], &[], None, true)?;
    let boxes: Vec<Vec<String>> = (0..12).map(|g| {
        p["boxes"][g.to_string()].as_array().map(|a| a.iter().map(|x| text(x)).collect()).unwrap_or_default()
    }).collect();
    let mut out: Vec<String> = ask::text_south(&boxes, p["title"].as_str().unwrap_or("")).split('\n').map(str::to_string).collect();
    out.push(" ".into());
    Ok(out)
}

/// report._short: a dasa label as the report writes it.
fn short(label: &str) -> &str {
    match label {
        "Me" => "Merc",
        "Ma" => "Mars",
        "Ju" => "Jup",
        "Ve" => "Ven",
        "Sa" => "Sat",
        "Su" => "Sun",
        "Mo" => "Moon",
        "Ra" => "Rah",
        "Ke" => "Ket",
        l => l,
    }
}

fn title_of(key: &str) -> Result<String> {
    Ok(match key {
        "vimsottari_dasa" => "Vimsottari Dasa ()".into(),
        "moola_dasa" => "Moola Dasa (dasa showing the root of events - past karma)".into(),
        "ashtottari_dasa" => "Ashtottari Dasa (conditional nakshatra dasa)".into(),
        "narayana_dasa_of_d_1_chart" => "Narayana Dasa of D-1 chart (a versatile phalita rasi dasa)".into(),
        "sudasa" => "Sudasa (phalita dasa showing Lakshmi's blessings)".into(),
        k => format!("{} Dasa", catalogue::title(k).ok_or_else(|| Error::Internal(format!("KeyError: '{k}'")))?),
    })
}

/// report.kalachakra_title (BPHS 46.52-95): the seed's row of the table, its years, and the signs that start and end it
/// (Rohini's 4th pada in Leo, the default, whatever the setting).
fn kalachakra_title(c: &Ctx) -> String {
    let moon = c.lon("Moon");
    let p = ((moon / (360.0 / 108.0)) as i64).rem_euclid(108);
    let e0 = p.rem_euclid(24) * 9;
    let row: Vec<i64> = (0..9).map(|j| e0 / 9 * 9 + j).collect();
    // the nine periods listed (the default method's), not the row
    let years: f64 = (0..9).map(|i| KALACHAKRA_YEARS[kalachakra_sign(((p + i) % 108) as usize) as usize]).sum();
    let (deha, jiva) = if e0 < 108 { (row[0], row[8]) } else { (row[8], row[0]) };
    format!("Kalachakra Dasa (From Moon of D-1, {}, Paramayush: {} yr, Deha: {}, Jiva: {})", if e0 < 108 { "Savya" } else { "Apasavya" }, years as i64,
            SIGNS[kalachakra_sign(deha as usize) as usize], SIGNS[kalachakra_sign(jiva as usize) as usize])
}

/// report.dasa_block: a dasa's mahadasas, each with its antardasas' starts three to a line; `cycle` mahadasas only.
fn dasa_block(c: &Ctx, key: &str, title: Option<String>, cycle: Option<usize>) -> Result<Vec<String>> {
    let dc = dasa::dasa_chart(c)?;
    let clock = Clock::of(&c.birth, &c.cfg, c.s.int("year_definition"), c.s.float("year_length"))?;
    let kw: Map<String, Value> = catalogue::options(key, &c.s);
    let mds = catalogue::build(key, &dc, &clock, &kw)?;
    let mut out = vec![format!("{}:", match title {
        Some(t) => t,
        None => title_of(key)?,
    }), String::new()];
    let n = cycle.map_or(mds.len(), |k| k.min(mds.len()));
    for i in 0..n {
        let subs = catalogue::antardasas(key, &dc, &clock, &mds, i as i64, &kw)?;
        // a lord past the labels is the Python's IndexError: a 500 here, not a ValueError's 422
        let label = |p: &crate::dasa::Period| catalogue::dasa_label(key, p).map_err(|e| match e {
            Error::Value(m) => Error::Internal(m),
            e => e,
        });
        let head = short(&label(&mds[i])?).to_string();
        let pad = " ".repeat(head.chars().count() + 2);
        let cells: Vec<String> = subs.iter().map(|a| -> Result<String> {
            let s = &a.start;
            Ok(format!("{} {:04}-{:02}-{:02}", short(&label(a)?), s.year, s.month, s.day))
        }).collect::<Result<_>>()?;
        for (k, chunk) in cells.chunks(3).enumerate() {
            let lead = if k == 0 { format!("{head}  ") } else { pad.clone() };
            out.push(lead + &chunk.iter().map(|c| format!("{c}  ")).collect::<String>());
        }
    }
    out.push(String::new());
    Ok(out)
}

/// report._table_text: a {columns, rows} table as text, each column as wide as its widest cell.
fn table_text(t: &Value) -> Vec<String> {
    let cols: Vec<String> = t["columns"].as_array().into_iter().flatten().map(text).collect();
    let rows: Vec<Vec<String>> = t["rows"].as_array().into_iter().flatten().map(|r| r.as_array().into_iter().flatten().map(text).collect()).collect();
    let width: Vec<usize> = cols.iter().enumerate().map(|(i, c)| {
        rows.iter().map(|r| r.get(i).map_or(0, |x| x.chars().count())).chain(std::iter::once(c.chars().count())).max().unwrap_or(0)
    }).collect();
    let line = |cells: &[String]| cells.iter().zip(&width).map(|(c, w)| ljust(c, *w)).collect::<Vec<_>>().join(" ").trim_end().to_string();
    let mut out = vec![line(&cols), String::new()];
    out.extend(rows.iter().map(|r| line(r)));
    out.push(String::new());
    out
}

fn av_text(c: &Ctx) -> Vec<String> {
    let av = strengths::ashtakavarga_of(c);
    let mut rows = vec!["Ashtakavarga of Rasi Chart:".to_string(), String::new(), format!("      {}", SIGNS.join("  "))];
    let names: Vec<&str> = std::iter::once("As").chain(PLANET_ABBR[..7].iter().copied()).collect();
    for (i, a) in names.iter().enumerate() {
        let own = av["signs"][i].as_i64();
        let cells: String = (0..12).map(|g| {
            let n = av["bav"][i][g].as_i64().unwrap_or(0);
            ljust(&format!("{n}{}", if own == Some(g as i64) { "*" } else { "" }), 4)
        }).collect();
        rows.push(format!("{}{cells}", ljust(a, 5)));
    }
    rows.push(String::new());
    rows.push("      Sodhya Pinda  Rasi Pinda  Graha Pinda".into());
    for (i, a) in names.iter().enumerate() {
        let p = |k: usize| av["pindas"][i][k].as_f64().map_or(0, |x| x as i64);
        rows.push(format!("{}          {:3}         {:3}          {:3}", ljust(a, 3), p(0), p(1), p(2)));
    }
    rows.push(String::new());
    rows
}

fn strengths_text(c: &Ctx) -> Result<Vec<String>> {
    let sb = strengths::shadbala_of(&strengths::shadbala(c)?);
    let f2 = |v: &Value| format!("{:.2}", v.as_f64().unwrap_or(0.0));
    let rows: Vec<Value> = sb["planets"].as_array().into_iter().flatten()
        .map(|p| json!([p["name"], f2(&p["total"]), f2(&p["rupas"]), f2(&p["percent"]), f2(&p["ishta"]), f2(&p["kashta"])])).collect();
    let mut out = table_text(&json!({"columns": ["Graha", "Shadbala", "In rupas", "% Bala", "IshtaPhala", "KashtaPhala"], "rows": rows}));
    let v = tables::vaiseshikamsa(c)?;
    let rows: Vec<Value> = v["rows"].as_array().into_iter().flatten().map(|r| json!(r.as_array().map(|a| a[..3.min(a.len())].to_vec()).unwrap_or_default())).collect();
    out.extend(table_text(&json!({"columns": ["Vaiseshikamsas", "Dasa Varga (10)", "Shodasa Varga (16)"], "rows": rows})));
    let vim = strengths::vimsopaka_of(c)?;
    let cell = |v: &Value| {
        let x = v.as_f64().unwrap_or(0.0);
        format!("{x:.2}  ({:.2}%)", x * 5.0)
    };
    let rows: Vec<Value> = vim.iter().map(|r| json!([r["name"], cell(&r["dasa"]), cell(&r["shodasa"]), cell(&r["sapta"]), cell(&r["shad"])])).collect();
    out.extend(table_text(&json!({"columns": ["Vimsopaka", "Dasa Varga (10)", "Shodasa Varga (16)", "Sapta Varga (7)", "Shad Varga (6)"], "rows": rows})));
    out.extend(table_text(&tables::avasthas(c, 1)?));
    let act = tables::sayanadi(c)?;
    let cols: Vec<Value> = act["columns"].as_array().map(|a| a[..2].to_vec()).unwrap_or_default();
    let rows: Vec<Value> = act["rows"].as_array().into_iter().flatten().map(|r| json!(r.as_array().map(|a| a[..2].to_vec()).unwrap_or_default())).collect();
    out.extend(table_text(&json!({"columns": cols, "rows": rows})));
    Ok(out)
}

const COMPLETE_CHARTS: [i64; 23] = [1, 9, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144];
/// one cycle of each
const COMPLETE_DASAS: [(&str, usize); 6] = [("vimsottari_dasa", 9), ("moola_dasa", 9), ("ashtottari_dasa", 8), ("kalachakra_dasa", 9),
                                           ("narayana_dasa_of_d_1_chart", 12), ("sudasa", 12)];

fn basic(c: &Ctx, name: &str, title: &str, place: &str) -> Result<String> {
    let mut lines = header(c, name, title, place)?;
    lines.extend(points(c)?);
    lines.extend(chart_box(c, 1)?);
    lines.extend(dasa_block(c, "vimsottari_dasa", None, None)?);
    Ok(lines.join("\n") + "\n")
}

fn complete(c: &Ctx, name: &str, title: &str, place: &str) -> Result<String> {
    let mut lines = header(c, name, title, place)?;
    lines.extend(points(c)?);
    lines.extend(table_text(&tables::karakas(c)));
    lines.extend(av_text(c));
    lines.extend(strengths_text(c)?);
    for d in COMPLETE_CHARTS {
        lines.extend(chart_box(c, d)?);
    }
    for (key, cycle) in COMPLETE_DASAS {
        let title = if key == "kalachakra_dasa" { Some(kalachakra_title(c)) } else { None };
        lines.extend(dasa_block(c, key, title, Some(cycle))?);
    }
    Ok(lines.join("\n") + "\n")
}

/// POST /api/report: the basic or complete calculations, `title` and `place` under the name (the chart's name, or
/// "Chart").
pub fn report(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let string = |k: &str, default: &str| -> Result<String> {
        match b.get(k) {
            None => Ok(default.to_string()),
            Some(v) => coerce::string(v).map(str::to_string).ok_or_else(|| Error::Invalid(format!("{k}: a string"))),
        }
    };
    let (title, place) = (string("title", "Natal Chart")?, string("place", "")?);
    let complete_ = match b.get("complete") {
        None => false,
        Some(v) => coerce::boolean(v).ok_or_else(|| Error::Invalid("complete: true or false".into()))?,
    };
    found((|| {
        let c = ctx::from_body(&b)?;
        let name = b.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or("Chart");
        let text = if complete_ { complete(&c, name, &title, &place)? } else { basic(&c, name, &title, &place)? };
        Ok(json!({"text": text}))
    })())
}
