//! A chart pane's menu (server/charts.py; service.chart_ask): POST /api/chart/ask, the signs to highlight (argala and
//! virodhargala BPHS 31, rasi drishti BPHS 8.1-5, graha drishti BPHS 26.2-5, lordship, moolatrikona, exaltation and
//! debilitation), a graha's five-fold relationships (BPHS 3.55-58), when the lagna or a graha changes sign in the chart,
//! the grahas in marana karaka sthana, the Pachakadi relationships, and the chart as text (South, North or East Indian).

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANETS, PLANET_ABBR, SIGNS};
use super::panel::{self, parse_spec, panel_of, title_of, SignOf, Spec};
use super::{body, found, Request};
use crate::coerce;
use crate::error::{Error, Result};
use crate::shadbala::{compound_relationships, NATURAL_RELATIONS_9};
use crate::strength as SS;
use crate::yoga::{graha_drishti, rasi_drishti};

const BODIES: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
const ABBR: [&str; 10] = ["As", "Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
const ORDINAL: [&str; 12] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];
const KINDS: [&str; 16] = ["argala", "virodhargala", "rasi_drishti_of_rasi", "graha_drishti", "rasi_drishti", "owned", "moolatrikona", "exalted",
                           "debilitated", "permanent", "temporary", "compound", "south", "north", "east", "all"];

fn type_error() -> Error {
    Error::Internal("TypeError: unsupported operand type(s): 'NoneType'".into())
}

/// The signs of the lagna and Sun .. Ketu in the chart `spec`.
fn signs_of(c: &Ctx, so: &SignOf) -> Result<Vec<i64>> {
    c.nine().iter().map(|&x| so.sign(x)).collect()
}

/// charts.argala_signs: having argala on `rasi`, the 2nd, 4th, 11th and 5th from it; from Ketu's own sign they count back.
/// Virodhargala: the 12th, 10th, 3rd and 9th, the same way.
fn argala_signs(rasi: i64, ketu_sign: i64, virodha: bool) -> Vec<i64> {
    let (fwd, back) = ([1, 3, 10, 4], [11, 9, 2, 8]);
    let steps = if (rasi != ketu_sign) != virodha { fwd } else { back };
    let mut out: Vec<i64> = steps.iter().map(|k| (rasi + k).rem_euclid(12)).collect();
    out.sort();
    out
}

fn highlight(c: &Ctx, so: &SignOf, kind: Option<&str>, planet: Option<i64>, rasi: Option<i64>) -> Result<Vec<i64>> {
    let signs = signs_of(c, so)?;
    let p = || planet.ok_or_else(type_error);
    let r = || rasi.ok_or_else(type_error);
    Ok(match kind {
        Some("argala") => argala_signs(r()?, signs[9], false),
        Some("virodhargala") => argala_signs(r()?, signs[9], true),
        Some("rasi_drishti_of_rasi") => {
            let r = r()?;
            (0..12).filter(|&g| g != r && rasi_drishti(r, g)).collect()
        }
        Some("graha_drishti") => {
            let p = p()?;
            (0..12).filter(|&g| graha_drishti(p as usize, signs[p as usize], g)).collect()
        }
        Some("rasi_drishti") => {
            let s = signs[p()? as usize];
            (0..12).filter(|&g| g != s && rasi_drishti(s, g)).collect()
        }
        Some("owned") => match planet {
            Some(p) => (0..12).filter(|&g| SS::owns_sign(p as usize, g)).collect(),
            None => Vec::new(), // owns_sign(None, g) is never true
        },
        Some(k @ ("moolatrikona" | "exalted" | "debilitated")) => {
            let p = p()? as usize;
            let t = match k {
                "moolatrikona" => SS::moolatrikona(p),
                "exalted" => SS::exaltation(p),
                _ => SS::debilitation(p),
            };
            if t < 12 { vec![t] } else { Vec::new() }
        }
        _ => return Err(Error::Internal(format!("KeyError: {kind:?}"))),
    })
}

/// charts.relationships: the class (0 self, 1 great friend .. 5 great enemy) of each of Sun .. Ketu to `planet`; the
/// lagna (0) reads the row before Sun's, Ketu's, as the Python's index -1 does.
fn relationships(c: &Ctx, so: &SignOf, kind: Option<&str>, planet: Option<i64>) -> Result<Value> {
    let signs: Vec<i64> = PLANETS.iter().map(|p| so.sign(c.lon(p))).collect::<Result<_>>()?;
    let me = (planet.ok_or_else(type_error)? - 1).rem_euclid(9) as usize;
    let row: Vec<i64> = match kind {
        Some("permanent") => NATURAL_RELATIONS_9[me].to_vec(),
        Some("temporary") => (0..9).map(|j| {
            if j == me && planet != Some(0) {
                0
            } else if [1, 2, 3, 9, 10, 11].contains(&(signs[j] - signs[me]).rem_euclid(12)) {
                2
            } else {
                4
            }
        }).collect(),
        _ => compound_relationships(&signs)[me].clone(),
    };
    Ok(Value::Object(PLANET_ABBR.iter().zip(row).map(|(a, r)| (a.to_string(), json!(r))).collect::<Map<String, Value>>()))
}

/// charts._duration: "n days h:mm:ss", the days left out when none.
fn duration(days: f64) -> Result<String> {
    let x = days.abs() * 86400.0;
    if !x.is_finite() {
        return Err(Error::Value("cannot convert float to integer".into()));
    }
    let secs = x.round_ties_even() as i64;
    let (d, h, m, s) = (secs / 86400, secs % 86400 / 3600, secs % 3600 / 60, secs % 60);
    Ok(format!("{}{h}:{m:02}:{s:02}", if d != 0 { format!("{d} days ") } else { String::new() }))
}

/// charts.when_changes: how far the birth time would have to move for the body to change sign in the chart.
fn when_changes(c: &Ctx, spec: &Spec, body: usize) -> Result<String> {
    panel::check(spec)?;
    let parts = if spec.kind == "varga" { spec.d } else { 1 };
    let (since, until) = crate::search::varga_window(c.birth.jd_ut(), body, parts as f64, &c.cfg, Some(&c.birth))?;
    Ok(format!("{} changes sign in {} chart, if the birthtime is\n{} earlier, or\n{} later.", BODIES[body], title_of(spec, c), duration(since)?, duration(until)?))
}

/// charts.marana: the grahas in marana karaka sthana, by house from the lagna (Ketu has none).
fn marana(c: &Ctx, so: &SignOf, spec: &Spec) -> Result<String> {
    let signs = signs_of(c, so)?;
    const HOUSES: [i64; 8] = [12, 8, 7, 7, 3, 6, 1, 9];
    let lines: Vec<String> = (0..8).filter(|&p| (signs[p + 1] - signs[0]).rem_euclid(12) + 1 == HOUSES[p])
        .map(|p| format!("{} is in the {} from lagna.", PLANETS[p], ORDINAL[(HOUSES[p] - 1) as usize])).collect();
    Ok(if lines.is_empty() { format!("No graha is in marana karaka sthana in {}.", title_of(spec, c)) } else { lines.join("\n") })
}

/// key_info.PACHAKADI_HOUSES: the house from a graha (1 Sun .. 7 Saturn) holding its Pachaka, Bodhaka, Karaka and Vedhaka
const PACHAKADI_NAMES: [&str; 4] = ["Pachaka", "Bodhaka", "Karaka", "Vedhaka"];
const PACHAKADI_HOUSES: [[i64; 4]; 7] = [[6, 7, 9, 11], [7, 9, 11, 3], [2, 6, 11, 12], [2, 4, 5, 3], [6, 5, 7, 12], [2, 6, 12, 4], [3, 11, 6, 7]];

/// key_info.pachakadi_signs: the sign of each relationship of `planet` (1 Sun .. 7 Saturn), `signs` by point index.
fn pachakadi_signs(planet: usize, signs: &[i64]) -> Result<[i64; 4]> {
    let houses = PACHAKADI_HOUSES.get(planet.wrapping_sub(1)).filter(|_| planet >= 1).ok_or_else(|| Error::Internal(format!("KeyError: {planet}")))?;
    Ok(houses.map(|h| (h + signs[planet] - 1).rem_euclid(12)))
}

/// charts.pachakadi: a graha's Pachakadi signs, or which grahas have `rasi` as each relationship.
fn pachakadi(c: &Ctx, so: &SignOf, planet: Option<i64>, rasi: Option<i64>) -> Result<String> {
    let signs = signs_of(c, so)?;
    if let Some(p) = planet {
        let got = pachakadi_signs(p as usize, &signs)?;
        return Ok(PACHAKADI_NAMES.iter().zip(got).map(|(k, v)| format!("{k}: {}", SIGNS[v as usize])).collect::<Vec<_>>().join("\n"));
    }
    let mut got: Vec<Vec<usize>> = vec![Vec::new(); 4];
    for p in 1..8 {
        for (i, s) in pachakadi_signs(p, &signs)?.iter().enumerate() {
            if Some(*s) == rasi {
                got[i].push(p);
            }
        }
    }
    Ok(PACHAKADI_NAMES.iter().zip(got).map(|(k, v)| {
        let names: Vec<&str> = v.iter().map(|&p| PLANETS[p - 1]).collect();
        format!("{k}: {}", if names.is_empty() { "-".to_string() } else { names.join(", ") })
    }).collect::<Vec<_>>().join("\n"))
}

// ---------------------------------------------------------------------------------------------------------------------
// "Copy chart as text"
// ---------------------------------------------------------------------------------------------------------------------

/// TEXT_ORDER: the bodies a text chart prints, in this order
const TEXT_ORDER: [&str; 15] = ["As", "Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke", "HL", "GL", "Md", "Gk", "AL"];
/// (row, column) -> the sign in that cell of the South Indian chart
const GRID: [((usize, usize), usize); 12] = [((0, 1), 0), ((0, 2), 1), ((0, 3), 2), ((1, 3), 3), ((2, 3), 4), ((3, 3), 5), ((3, 2), 6), ((3, 1), 7), ((3, 0), 8),
                                             ((2, 0), 9), ((1, 0), 10), ((0, 0), 11)];

fn grid(r: usize, c: usize) -> usize {
    GRID.iter().find(|(k, _)| *k == (r, c)).map_or(0, |x| x.1)
}

/// charts._text_bodies: the bodies of a box a text chart prints, in TEXT_ORDER.
fn text_bodies(boxes: &[Vec<String>], g: usize) -> Vec<String> {
    let base = |a: &str| a.trim_end_matches('R').to_string();
    let mut v: Vec<String> = boxes[g].iter().filter(|a| TEXT_ORDER.contains(&base(a).as_str())).cloned().collect();
    v.sort_by_key(|a| TEXT_ORDER.iter().position(|t| *t == base(a)).unwrap_or(0));
    v
}

fn len(s: &str) -> i64 {
    s.chars().count() as i64
}

fn ljust(s: &str, n: usize) -> String {
    let k = s.chars().count();
    if k >= n { s.to_string() } else { format!("{s}{}", " ".repeat(n - k)) }
}

/// `" " * ((width - len(t)) // 2) + t`, padded to `width`.
fn centre(t: &str, width: i64) -> String {
    let pad = (width - len(t)).div_euclid(2).max(0) as usize;
    ljust(&format!("{}{t}", " ".repeat(pad)), width as usize)
}

/// The words of a panel's title on either side of " D-".
fn title_words(title: &str) -> Vec<String> {
    title.split(" D-").map(str::to_string).collect()
}

/// charts.text_south: 5 lines a cell, two bodies a line; a retrograde graha as "Sa(R)".
pub(super) fn text_south(boxes: &[Vec<String>], title: &str) -> String {
    let lines = |g: usize| -> Vec<String> {
        let names: Vec<String> = text_bodies(boxes, g).into_iter().map(|x| {
            match x.strip_suffix('R') {
                Some(b) if ABBR.contains(&b) => format!("{b}(R)"),
                _ => x,
            }
        }).collect();
        (0..10).step_by(2).map(|i| ljust(&names.iter().skip(i).take(2).cloned().collect::<Vec<_>>().join(" "), 11)).collect()
    };
    let cell: Vec<Vec<String>> = (0..12).map(lines).collect();
    let empty = " ".repeat(23);
    let words = title_words(title);
    let (head, foot) = if words.len() > 1 { (words[0].clone(), format!("D-{}", words[1])) } else { (String::new(), String::new()) };
    let mut out = vec![format!("+{}+", "-".repeat(47))];
    for r in 0..4 {
        for i in 0..5 {
            if r == 1 || r == 2 {
                let mid = if (r, i) == (1, 4) { centre(&head, 23) } else if (r, i) == (2, 0) { centre(&foot, 23) } else { empty.clone() };
                out.push(format!("|{}|{}|{}|", cell[grid(r, 0)][i], mid, cell[grid(r, 3)][i]));
            } else {
                out.push(format!("|{}|", (0..4).map(|c| cell[grid(r, c)][i].clone()).collect::<Vec<_>>().join("|")));
            }
        }
        if r < 3 {
            // a title of one line sits on the middle rule
            let t = if r == 1 && words.len() == 1 { centre(&words[0], 23) } else { empty.clone() };
            out.push(format!("|-----------{}-----------|", if r == 1 { format!("|{t}|") } else { format!("+{}+", "-".repeat(23)) }));
        }
    }
    out.push(format!("+{}+", "-".repeat(47)));
    out.join("\n")
}

/// `buf[at:at + len(text)] = text`, as a Python list's slice assignment (a negative index from the end, clamped).
fn write(buf: &mut Vec<char>, at: i64, text: &str) {
    let n = buf.len() as i64;
    let norm = |i: i64| -> usize {
        let i = if i < 0 { i + n } else { i };
        i.clamp(0, n) as usize
    };
    let start = norm(at);
    let end = norm(at + len(text)).max(start);
    buf.splice(start..end, text.chars());
}

/// charts._boxed: the template as one buffer of 51 characters a line, each cell's bodies written over it.
fn boxed(template: &[&str], place: &dyn Fn(usize) -> Vec<(i64, String)>) -> Vec<char> {
    let mut buf: Vec<char> = format!("{}\r\n", template.join("\r\n")).chars().collect();
    for i in 0..12 {
        for (slot, name) in place(i) {
            write(&mut buf, slot, &ljust(&name, 3));
        }
    }
    buf
}

fn finish(buf: Vec<char>) -> String {
    buf.into_iter().collect::<String>().replace("\r\n", "\n").trim_end_matches('\n').to_string()
}

const NORTH_DIAMONDS: [&str; 11] = [
    "| \\                   /   \\                   / |", "|   \\               /       \\               /   |", "|     \\           /           \\           /     |",
    "|       \\       /               \\       /       |", "|         \\   /                   \\   /         |", "|           x                       x           |",
    "|         /   \\                   /   \\         |", "|       /       \\               /       \\       |", "|     /           \\           /           \\     |",
    "|   /               \\       /               \\   |", "| /                   \\   /                   \\ |",
];
const NORTH_CELLS: [(i64, i64); 12] = [(0, 1), (0, 0), (0, 0), (1, 0), (2, 0), (2, 0), (2, 1), (2, 2), (2, 2), (1, 2), (0, 2), (0, 2)];
const NORTH_USES: [usize; 12] = [0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 1];
const NORTH_SLOTS: [[(i64, i64); 10]; 5] = [
    [(5, 11), (3, 11), (7, 11), (5, 5), (5, 17), (4, 11), (6, 11), (2, 11), (4, 6), (4, 16)],
    [(1, 11), (0, 8), (0, 13), (2, 8), (2, 13), (1, 6), (1, 16), (3, 11), (0, 18), (0, 3)],
    [(5, 1), (5, 6), (4, 1), (6, 1), (3, 3), (7, 3), (2, 1), (8, 1), (4, 6), (4, 6)],
    [(9, 11), (10, 8), (10, 13), (8, 8), (8, 13), (9, 6), (9, 16), (7, 11), (10, 18), (10, 3)],
    [(5, 20), (5, 15), (4, 20), (6, 20), (3, 19), (7, 19), (2, 20), (8, 20), (4, 16), (4, 16)],
];

/// charts.text_north: the houses from the lagna, the lagna's sign number in the first, the varga's name (and D-n) on top.
fn text_north(boxes: &[Vec<String>], title: &str, lagna: i64) -> String {
    let rule = format!("+{}+", "-".repeat(47));
    let blank = " ".repeat(49);
    let mut template: Vec<&str> = vec![&blank, &rule];
    template.extend(NORTH_DIAMONDS);
    template.push("|                       x                       |");
    template.extend(NORTH_DIAMONDS);
    template.push(&rule);
    let place = |h: usize| -> Vec<(i64, String)> {
        let (row, col) = NORTH_CELLS[h];
        let g = (lagna + h as i64).rem_euclid(12) as usize;
        NORTH_SLOTS[NORTH_USES[h]].iter().zip(text_bodies(boxes, g)).map(|(&(line, at), name)| (51 + col * 12 + row * 306 + (line + 1) * 51 + at, name)).collect()
    };
    let mut buf = boxed(&template, &place);
    write(&mut buf, 0x249, &(lagna + 1).to_string());
    let words = title_words(title);
    if words.len() > 1 {
        write(&mut buf, 0, &words[0]);
        write(&mut buf, 49 - len(&words[1]) - 2, &format!("D-{}", words[1]));
    } else {
        write(&mut buf, (49 - len(&words[0])).div_euclid(2), &words[0]);
    }
    finish(buf)
}

const EAST_CELLS: [(i64, i64); 12] = [(0, 1), (0, 0), (0, 0), (1, 0), (2, 0), (2, 0), (2, 1), (2, 2), (2, 2), (1, 2), (0, 2), (0, 2)];
const EAST_USES: [usize; 12] = [0, 1, 2, 0, 3, 4, 0, 2, 1, 0, 4, 3];
const EAST_SLOTS: [[(i64, i64); 10]; 5] = [
    [(1, 3), (1, 10), (2, 3), (2, 10), (3, 3), (3, 10), (4, 3), (4, 10), (5, 3), (5, 10)],
    [(3, 11), (1, 11), (1, 6), (0, 8), (2, 12), (2, 7), (4, 12), (0, 3), (0, 12), (5, 13)],
    [(3, 2), (5, 2), (5, 7), (6, 6), (4, 1), (4, 6), (2, 2), (6, 1), (6, 10), (1, 1)],
    [(3, 2), (1, 2), (1, 7), (0, 6), (2, 1), (2, 6), (4, 2), (0, 1), (0, 10), (5, 1)],
    [(3, 11), (5, 11), (5, 6), (6, 8), (4, 12), (4, 7), (2, 12), (6, 3), (6, 12), (1, 13)],
];

fn east_template(frame: bool) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if frame {
        v.push("+-----------------------------------------------+".into());
        for s in ["| \\             |               |             / |", "|   \\           |               |           /   |", "|     \\         |               |         /     |",
                  "|       \\       |               |       /       |", "|         \\     |               |     /         |", "|           \\   |               |   /           |",
                  "|             \\ |               | /             |", "|---------------+---------------+---------------|"] {
            v.push(s.into());
        }
        for _ in 0..7 {
            v.push("|               |               |               |".into());
        }
        for s in ["|---------------+---------------+---------------|", "|             / |               | \\             |", "|           /   |               |   \\           |",
                  "|         /     |               |     \\         |", "|       /       |               |       \\       |", "|     /         |               |         \\     |",
                  "|   /           |               |           \\   |", "| /             |               |             \\ |", "+---------------+---------------+---------------+"] {
            v.push(s.into());
        }
    } else {
        for s in ["\\               |               |               /", "  \\             |               |             /  ", "    \\           |               |           /    ",
                  "      \\         |               |         /      ", "        \\       |               |       /        ", "          \\     |               |     /          ",
                  "            \\   |               |   /            ", "              \\ |               | /              ", "----------------+---------------+----------------"] {
            v.push(s.into());
        }
        for _ in 0..7 {
            v.push("                |               |                ".into());
        }
        for s in ["----------------+---------------+----------------", "              / |               | \\              ", "            /   |               |   \\            ",
                  "          /     |               |     \\          ", "        /       |               |       \\        ", "      /         |               |         \\      ",
                  "    /           |               |           \\    ", "  /             |               |             \\  ", "/               |               |               \\"] {
            v.push(s.into());
        }
    }
    v
}

/// charts.text_east: the signs in their fixed places, the varga's name (and D-n) in the middle cell; `frame` for the
/// style with one.
fn text_east(boxes: &[Vec<String>], title: &str, frame: bool) -> String {
    let template = east_template(frame);
    let t: Vec<&str> = template.iter().map(String::as_str).collect();
    let place = |g: usize| -> Vec<(i64, String)> {
        let (row, col) = EAST_CELLS[g];
        EAST_SLOTS[EAST_USES[g]].iter().zip(text_bodies(boxes, g)).map(|(&(line, at), name)| (col * 16 + row * 408 + (line + 1) * 51 + at, name)).collect()
    };
    let mut buf = boxed(&t, &place);
    let words = title_words(title);
    write(&mut buf, (if words.len() > 1 { 0x23e } else { 0x271 }) + (23 - len(&words[0])).div_euclid(2), &words[0]);
    if words.len() > 1 {
        write(&mut buf, 0x2a4 + (23 - len(&words[1]) - 2).div_euclid(2), &format!("D-{}", words[1]));
    }
    finish(buf)
}

/// charts.text_chart: a chart as text, and the south-north-east copy, which frames its East chart.
fn text_chart(p: &Map<String, Value>, kind: &str) -> Result<String> {
    let boxes: Vec<Vec<String>> = (0..12).map(|g| {
        p["boxes"][g.to_string()].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
    }).collect();
    let title = p["title"].as_str().unwrap_or("");
    let lagna = p["lagna"].as_i64().unwrap_or(0);
    Ok(match kind {
        "all" => [text_south(&boxes, title), text_north(&boxes, title, lagna), text_east(&boxes, title, true)].join("\n\n"),
        "south" => text_south(&boxes, title),
        "north" => text_north(&boxes, title, lagna),
        "east" => text_east(&boxes, title, false),
        k => return Err(Error::Internal(format!("KeyError: '{k}'"))),
    })
}

/// POST /api/chart/ask
pub fn chart_ask(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let spec = parse_spec(b.get("spec"))?;
    let question = b.get("question").and_then(Value::as_str)
        .filter(|q| ["highlight", "relationships", "when", "marana", "pachakadi", "text"].contains(q))
        .ok_or_else(|| Error::Invalid("question: highlight, relationships, when, marana, pachakadi or text".into()))?.to_string();
    let kind = match b.get("kind") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().filter(|k| KINDS.contains(k)).ok_or_else(|| Error::Invalid("kind: not one of the kinds".into()))?.to_string()),
    };
    let int = |k: &str, hi: i64| -> Result<Option<i64>> {
        match b.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => coerce::int(v).filter(|x| (0..=hi).contains(x)).map(Some).ok_or_else(|| Error::Invalid(format!("{k}: 0 to {hi}"))),
        }
    };
    let (planet, rasi) = (int("planet", 9)?, int("rasi", 11)?);
    found((|| {
        let c = ctx::from_body(&b)?;
        let kind = kind.as_deref();
        // the chart's signs (and a bhava chart's houses, which the Python works out for every question)
        let so = SignOf::new(&c, &spec)?;
        Ok(match question.as_str() {
            "when" => json!({"text": when_changes(&c, &spec, planet.unwrap_or(0) as usize)?}),
            "highlight" => json!({"signs": highlight(&c, &so, kind, planet, rasi)?}),
            "relationships" => json!({"classes": relationships(&c, &so, kind, planet)?, "names": super::aspect_table::CLASS_NAMES}),
            "marana" => json!({"text": marana(&c, &so, &spec)?}),
            "pachakadi" => json!({"text": pachakadi(&c, &so, planet, rasi)?}),
            _ => {
                let p = panel_of(&c, &spec, "standard", &Map::new(), &[], &[], Some(&so), true)?;
                json!({"text": text_chart(&p, kind.unwrap_or("south"))?})
            }
        })
    })())
}
