//! POST /api/panel: a chart pane, which chart it shows and the bodies each view draws (server/charts.py `panel`, and
//! service.py `panel` around it). The signs come from vargas.rs; the bhava chart of D-1 in a system other than the equal
//! ones from the house cusps.

use serde_json::{json, Map, Value};

use super::ctx::{self, Ctx, PLANETS, PLANET_ABBR};
use super::{body, found, Request};
use crate::coerce;
use crate::ephemeris::house_cusps;
use crate::error::{Error, Result};
use crate::houses::{bhava_spans, house_of, Span};
use crate::strength as SS;
use crate::vargas::{self as V, VargaOptions};

pub const ABBR: [&str; 10] = ["As", "Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
const ARUDHA: [&str; 12] = ["AL", "A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9", "A10", "A11", "UL"];
const OPTIONAL: [(&str, &[&str]); 11] = [
    ("nodes", &["Rahu", "Ketu"]), ("outer", &["Uranus", "Neptune", "Pluto"]), ("al", &["AL"]),
    ("arudhas", &["A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9", "A10", "A11", "UL"]), ("hl", &["Hora Lagna"]), ("gl", &["Ghati Lagna"]),
    ("sl", &["Sree Lagna"]), ("bb", &["Bhrigu Bindu"]), ("pp", &["Pranapada Lagna"]), ("md", &["Maandi"]), ("gk", &["Gulika"]),
];
const UPAGRAHAS: [&str; 11] =
    ["Dhooma", "Vyatipata", "Parivesha", "Indra Chapa", "Upaketu", "Kaala", "Mrityu", "Artha Prahara", "Yama Ghantaka", "Maandi", "Gulika"];
const DUAL: [(&str, usize, i64); 10] = [("Ma1", 3, 0), ("Me3", 4, 2), ("Ju9", 5, 8), ("Ve2", 6, 1), ("Sa10", 7, 9), ("Ma8", 3, 7), ("Me6", 4, 5),
                                       ("Ju12", 5, 11), ("Ve7", 6, 6), ("Sa11", 7, 10)];
pub const VIEWS: [&str; 10] = ["standard", "with_graha_arudhas", "upagraha", "graha_arudha", "dual_graha_arudha", "chandra_arudha",
                               "surya_arudha", "varnada", "chara_karaka", "special_lagna"];
const REF_NAME: [&str; 10] = ["Asc", "Sun", "Moon", "Mars", "Merc", "Jup", "Ven", "Sat", "Rah", "Ket"];
pub const REFS: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];

/// The short labels the charts draw (charts.py SHORT).
pub fn short(name: &str) -> Option<&str> {
    Some(match name {
        "Hora Lagna" => "HL", "Ghati Lagna" => "GL", "Bhava Lagna" => "BL", "Vighati Lagna" => "VG", "Pranapada Lagna" => "PP",
        "Sree Lagna" => "SL", "Indu Lagna" => "IL", "Bhrigu Bindu" => "BB", "Kunda" => "Ku", "Dhooma" => "Dh", "Vyatipata" => "Vy",
        "Parivesha" => "PV", "Indra Chapa" => "IC", "Upaketu" => "UK", "Kaala" => "Kl", "Mrityu" => "Mri", "Artha Prahara" => "AP",
        "Yama Ghantaka" => "YG", "Maandi" => "Md", "Gulika" => "Gk", "Uranus" => "Ur", "Neptune" => "Ne", "Pluto" => "Pl",
        "Varnada Lagna" => "VL", "Sun" => "Su", "Moon" => "Mo", "Mars" => "Ma", "Mercury" => "Me", "Jupiter" => "Ju", "Venus" => "Ve",
        "Saturn" => "Sa", "Rahu" => "Ra", "Ketu" => "Ke",
        n if n.len() >= 2 && n.starts_with('V') && n[1..].parse::<u32>().is_ok_and(|k| (2..=12).contains(&k)) => n,
        _ => return None,
    })
}

/// The varga names of the titles (basics.py VARGA_NAMES).
pub fn varga_name(n: i64) -> &'static str {
    match n {
        1 => "Rasi", 9 => "Navamsa", 30 => "Trimsamsa", 3 => "Drekkana", 10 => "Dasamsa", 60 => "Shashtyamsa", 7 => "Saptamsa",
        12 => "Dwadasamsa", 20 => "Vimsamsa", 24 => "Siddhamsa", 16 => "Shodasamsa", 2 => "Hora", 4 => "Chaturthamsa", 5 => "Panchamsa",
        6 => "Shashthamsa", 8 => "Ashtamsa", 11 => "Rudramsa", 27 => "Nakshatramsa", 40 => "Khavedamsa", 45 => "Akshavedamsa",
        81 => "Navanavamsa", 108 => "Ashtottaramsa", 144 => "Dwadasa-Dwadasamsa", _ => "",
    }
}

/// The scheme tag of each division's title, by scheme (charts.py TAGS).
fn tag(n: i64, scheme: i64) -> &'static str {
    let tags: &[&str] = match n {
        2 => &["CnL", "Jn", "Pv", "SN", "Md", "KN", "US", "Lm", "Rm", "RmM", "Ni", "NiM"],
        3 => &["Trd", "Pv", "Sn", "Jn", "US"],
        4 | 5 => &["", "Pv"],
        7 => &["Trd", "", ""],
        8 | 11 => &["", "Ra"],
        9 => &["", "K", "KM", "UKM"],
        10 => &["Trd", "Pv", "", "", ""],
        12 | 16 | 20 | 27 => &["Trd", "Rev"],
        24 => &["Rev", "Trd", "Rev2"],
        30 => &["", "Pv", "Sh"],
        60 => &["Trd", "Rev", "RvAr", "Ar"],
        81 => &["", "K"],
        _ => &[],
    };
    tags.get(scheme as usize).copied().unwrap_or("")
}

/// Which chart a panel shows (charts.py ChartSpec).
#[derive(Clone, Debug)]
pub struct Spec {
    pub kind: String,
    pub d: i64,
    pub m: i64,
    pub n: i64,
    pub cyclic: bool,
    pub from_sign: bool,
    pub reverse_even: bool,
    pub start: i64,
}

impl Default for Spec {
    fn default() -> Self {
        Spec { kind: "varga".into(), d: 1, m: 9, n: 1, cyclic: false, from_sign: false, reverse_even: false, start: 0 }
    }
}

pub fn parse_spec(v: Option<&Value>) -> Result<Spec> {
    let mut sp = Spec::default();
    let Some(v) = v else { return Ok(sp) };
    // a ChartSpec, not an optional one: null is refused as any other non-object
    let o = v.as_object().ok_or_else(|| Error::Invalid("spec: an object".into()))?;
    let bad = |k: &str| Error::Invalid(format!("spec.{k}: not a valid value"));
    if let Some(k) = o.get("kind") {
        let k = k.as_str().filter(|k| ["varga", "bhava", "custom", "sub"].contains(k)).ok_or_else(|| bad("kind"))?;
        sp.kind = k.to_string();
    }
    for (key, slot) in [("d", &mut sp.d), ("m", &mut sp.m), ("n", &mut sp.n), ("start", &mut sp.start)] {
        if let Some(x) = o.get(key) {
            *slot = coerce::int(x).ok_or_else(|| bad(key))?;
        }
    }
    for (key, slot) in [("cyclic", &mut sp.cyclic), ("from_sign", &mut sp.from_sign), ("reverse_even", &mut sp.reverse_even)] {
        if let Some(x) = o.get(key) {
            *slot = coerce::boolean(x).ok_or_else(|| bad(key))?;
        }
    }
    if sp.d < 1 {
        return Err(bad("d"));
    }
    if !(0..=9).contains(&sp.start) {
        return Err(bad("start"));
    }
    Ok(sp)
}

pub(super) fn check(spec: &Spec) -> Result<()> {
    let known = |d: i64| V::DIVISIONS.contains(&d);
    if (spec.kind == "varga" || spec.kind == "bhava") && !known(spec.d) {
        return Err(Error::Value(format!("no such division: D-{}", spec.d)));
    }
    if spec.kind == "sub" && (!known(spec.m) || !known(spec.n)) {
        return Err(Error::Value("no such division".into()));
    }
    if spec.kind == "custom" && spec.d > 3600 {
        return Err(Error::Value("enter at most 3600 parts".into()));
    }
    Ok(())
}

/// houses.py `house_type`: the lagna's is the House system option, a graha's its own.
pub fn house_type(c: &Ctx, reference: usize) -> i64 {
    if reference != 0 { c.s.int("house_type_graha") } else { c.s.int("house_type") }
}

pub const SYSTEMS: [&str; 8] = ["PORPHYRY", "PLACIDUS", "KOCH", "REGIOMONTANUS", "CAMPANUS", "AXIAL_ROTATION", "POLICH_PAGE", "ALCABITUS"];

/// houses.py `_bhavas`: (start, middle, end) of the houses in the chosen system, from the lagna or Sun .. Ketu.
pub fn bhavas(c: &Ctx, reference: usize) -> Result<Vec<Span>> {
    bhavas_in(c, reference, house_type(c, reference))
}

/// [`bhavas`] in house system `t` (a Houses tab system) whatever the setting.
pub fn bhavas_in(c: &Ctx, reference: usize, t: i64) -> Result<Vec<Span>> {
    let point = if reference == 0 { c.ch.lagna_lon } else { c.lon(REFS[reference]) };
    let middle = c.s.bool("house_cusp_in_middle");
    if t < 3 {
        if c.s.bool("bhava_nodes_reversed") && (reference == 8 || reference == 9) {
            // counted backward: the houses of the mirrored point, mirrored back (start above end)
            let neg = |x: f64| crate::py::rem(-x, 360.0);
            let cusps: Vec<f64> = (0..12).map(|i| crate::py::rem(30.0 * i as f64 - point, 360.0)).collect();
            return Ok(bhava_spans(neg(point), t, &cusps, middle).into_iter().map(|(a, b, e)| (neg(a), neg(b), neg(e))).collect());
        }
        let cusps: Vec<f64> = (0..12).map(|i| point + 30.0 * i as f64).collect();
        return Ok(bhava_spans(point, t, &cusps, middle));
    }
    let system = *SYSTEMS.get((t - 3) as usize).ok_or_else(|| Error::Internal(format!("KeyError: {t}")))?;
    let hc = if reference != 0 {
        // the houses of the moment the lagna reaches the reference's longitude
        crate::search::cusps_by_reference(&c.birth, point, system, &c.cfg)?
    } else {
        house_cusps(&mut swisseph::lock(), c.birth.jd_ut(), c.birth.latitude, c.birth.longitude_east, system, &c.cfg)?
    };
    Ok(bhava_spans(hc.ascendant, t, &hc.cusps, middle))
}

/// Whether the bhava chart of D-1 follows the house system of its reference (one other than the equal ones).
pub fn needs_houses(c: &Ctx, spec: &Spec) -> bool {
    spec.kind == "bhava" && spec.d == 1 && house_type(c, c.s.int("bhava_ref") as usize) >= 3
}

/// A longitude's sign in the chart `spec` (charts.py `sign_of`); `houses` for the bhava chart of D-1 in another system.
pub struct SignOf {
    spec: Spec,
    opt: VargaOptions,
    houses: Option<(i64, Vec<Span>)>,
    reference: f64,
    ref_is_node: bool,
    middle: bool,
    nodes_reversed: bool,
}

impl SignOf {
    pub fn new(c: &Ctx, spec: &Spec) -> Result<SignOf> {
        check(spec)?;
        let bref = c.s.int("bhava_ref") as usize;
        let nine = c.nine();
        let houses = if needs_houses(c, spec) {
            let first = if bref != 0 { crate::py::index(nine[bref], 30.0) } else { crate::lagnas::sign_of(c.ch.lagna_lon) };
            Some((first, bhavas(c, bref)?))
        } else {
            None
        };
        Ok(SignOf {
            spec: spec.clone(), opt: c.varga_options(), houses, reference: nine[bref.min(9)], ref_is_node: bref >= 8,
            middle: c.s.bool("house_cusp_in_middle"), nodes_reversed: c.s.bool("bhava_nodes_reversed"),
        })
    }

    pub fn sign(&self, x: f64) -> Result<i64> {
        let sp = &self.spec;
        Ok(match sp.kind.as_str() {
            "custom" => V::custom_varga(x, sp.d, sp.cyclic, sp.from_sign, sp.reverse_even, sp.start),
            "sub" => V::sub_varga(x, sp.m, sp.n, &self.opt)?,
            "varga" => V::varga_sign(x, sp.d, &self.opt)?,
            _ => match &self.houses {
                Some((first, bh)) => (first + house_of(x, bh) as i64).rem_euclid(12),
                None => V::bhava_chart_sign(V::varga_longitude(x, sp.d, &self.opt)?, V::varga_longitude(self.reference, sp.d, &self.opt)?,
                                            self.ref_is_node, self.middle, self.nodes_reversed),
            },
        })
    }
}

fn tagged(n: i64, opt: &VargaOptions) -> String {
    let t = tag(n, opt.scheme(n));
    if t.is_empty() { format!("D-{n}") } else { format!("D-{n} ({t})") }
}

pub fn title_of(spec: &Spec, c: &Ctx) -> String {
    let opt = c.varga_options();
    match spec.kind.as_str() {
        "custom" => format!("Custom D-{}", spec.d),
        "sub" if spec.n != 1 => format!("Sub D-{} x D-{}", spec.m, spec.n),
        "sub" => format!("Sub {}", tagged(spec.m, &opt)),
        "bhava" => format!("Bhava/Chalit D-{} ({})", spec.d, REF_NAME[c.s.int("bhava_ref") as usize]),
        _ if spec.d == 1 => "Rasi".into(),
        _ => format!("{} {}", varga_name(spec.d), tagged(spec.d, &opt)),
    }
}

/// The 12 house arudhas of this chart (charts.py `_arudhas`).
fn arudhas(c: &Ctx, spec: &Spec, signs: &[i64], so: &SignOf) -> Result<Vec<i64>> {
    let rasi = c.nine();
    let s = &c.s;
    if !s.bool("arudha_longitude") {
        return Ok(SS::bhava_arudhas(signs, &rasi, s.bool("arudha_exceptions_bhava"), s.bool("arudha_nodes")));
    }
    let base = s.int("arudha_base");
    let nodes_base = base == 8 || base == 9;
    let bhava_lagna = c.ch.special.as_ref().map_or(0.0, |sp| sp.special_lagnas.iter().find(|x| x.0 == "Bhava_Lagna").map_or(0.0, |x| x.1));
    let base_of = |lons: &[f64]| if base == 10 { bhava_lagna } else { lons[base as usize] };
    let exc = s.bool("arudha_exceptions_bhava");
    if s.bool("arudha_div_longs") && spec.kind == "varga" {
        let opt = c.varga_options();
        let vl: Vec<f64> = rasi.iter().map(|&x| V::varga_longitude(x, spec.d, &opt)).collect::<Result<_>>()?;
        let vs: Vec<i64> = vl.iter().map(|&x| crate::py::index(x, 30.0)).collect();
        let lord = |g: i64| vl[SS::sign_lord(g, &vs, &rasi)];
        return Ok(SS::longitude_bhava_arudhas(base_of(&vl), &lord, exc, nodes_base).iter().map(|&x| crate::py::index(x, 30.0)).collect());
    }
    let rs: Vec<i64> = rasi.iter().map(|&x| crate::py::index(x, 30.0)).collect();
    let lord = |g: i64| rasi[SS::sign_lord(g, &rs, &rasi)];
    SS::longitude_bhava_arudhas(base_of(&rasi), &lord, exc, nodes_base).iter().map(|&x| so.sign(x)).collect()
}

/// Every body a view can draw, by label (charts.py `placements`), and the arudhas the views read.
struct Placements {
    by_label: Vec<(String, i64)>,
    arudhas: Vec<i64>,
    graha: Vec<(&'static str, i64)>,
    dual: Vec<(&'static str, i64)>,
}

impl Placements {
    fn get(&self, label: &str) -> Option<i64> {
        self.by_label.iter().find(|(l, _)| l == label).map(|x| x.1)
    }

    fn set(&mut self, label: &str, g: i64) {
        match self.by_label.iter_mut().find(|(l, _)| l == label) {
            Some(slot) => slot.1 = g,
            None => self.by_label.push((label.to_string(), g)),
        }
    }
}

fn placements(c: &Ctx, spec: &Spec, so: &SignOf) -> Result<Placements> {
    let nine = c.nine();
    let signs: Vec<i64> = nine.iter().map(|&x| so.sign(x)).collect::<Result<_>>()?;
    let mut p = Placements { by_label: Vec::new(), arudhas: Vec::new(), graha: Vec::new(), dual: Vec::new() };
    let mut pts = c.points();
    pts.extend(c.outer.iter().map(|(n, x)| (n.to_string(), *x)));
    for (n, x) in &pts {
        if PLANETS.contains(&n.as_str()) {
            continue;
        }
        if let Some(l) = short(n) {
            p.set(l, so.sign(*x)?);
        }
    }
    for (a, g) in ABBR.iter().zip(&signs) {
        p.set(a, *g);
    }
    let hora = c.ch.special.as_ref().map_or(0.0, |sp| sp.special_lagnas.iter().find(|x| x.0 == "Hora_Lagna").map_or(0.0, |x| x.1));
    let vl = crate::lagnas::varnada_lagnas(signs[0] as f64 * 30.0, so.sign(hora)? as f64 * 30.0); // per varga
    for (i, x) in vl.iter().enumerate() {
        let label = if i == 0 { "VL".to_string() } else { format!("V{}", i + 1) };
        p.set(&label, crate::py::index(*x, 30.0));
    }
    let ar = arudhas(c, spec, &signs, so)?;
    for (a, g) in ARUDHA.iter().zip(&ar) {
        p.set(a, *g);
    }
    p.arudhas = ar;
    let exc = c.s.bool("arudha_exceptions_graha");
    p.graha = (1..10).map(|k| (PLANET_ABBR[k - 1], SS::graha_arudha(k, &signs, &nine, exc))).collect();
    p.dual = DUAL.iter().map(|&(label, k, own)| {
        // the same rule from one own sign (BPHS 29.6-7, counted from that sign)
        let a = (own * 2 + 144 - signs[k]).rem_euclid(12);
        (label, if exc && (a - signs[k]).rem_euclid(6) == 0 { (a + 141).rem_euclid(12) } else { a })
    }).collect();
    Ok(p)
}

/// [(label, sign)] of the bodies of a view (charts.py `bodies`).
fn bodies(c: &Ctx, spec: &Spec, view: &str, optional: &Map<String, Value>, so: &SignOf) -> Result<Vec<(String, i64)>> {
    let on = |k: &str| match optional.get(k) {
        Some(v) => v.as_bool().unwrap_or(false),
        None => k != "outer",
    };
    let p = placements(c, spec, so)?;
    let pick = |labels: &[&str]| -> Vec<(String, i64)> { labels.iter().filter_map(|a| p.get(a).map(|g| (a.to_string(), g))).collect() };
    let lagna = pick(&["As", "HL", "GL"]);
    let al = pick(&["AL"]);
    let mut standard = pick(&ABBR[..8]);
    for (key, names) in OPTIONAL {
        if on(key) {
            let labels: Vec<&str> = names.iter().map(|n| short(n).unwrap_or(n)).collect();
            standard.extend(pick(&labels));
        }
    }
    let cat = |parts: Vec<Vec<(String, i64)>>| parts.concat();
    Ok(match view {
        "standard" | "with_graha_arudhas" => standard,
        "upagraha" => cat(vec![lagna, al, pick(&UPAGRAHAS.iter().map(|n| short(n).unwrap_or(n)).collect::<Vec<_>>())]),
        "graha_arudha" => cat(vec![lagna, p.graha.iter().map(|(a, g)| (a.to_string(), *g)).collect()]),
        "dual_graha_arudha" => {
            let g = |a: &str| p.graha.iter().find(|x| x.0 == a).map_or(0, |x| x.1);
            cat(vec![lagna, ["Su", "Mo", "Ra", "Ke"].iter().map(|a| (a.to_string(), g(a))).collect(),
                     p.dual.iter().map(|(a, g)| (a.to_string(), *g)).collect()])
        }
        "chandra_arudha" | "surya_arudha" => {
            let reference = p.get(if view == "chandra_arudha" { "Mo" } else { "Su" }).unwrap_or(0);
            let turn = (reference - p.get("As").unwrap_or(0)).rem_euclid(12);
            let mut out: Vec<(String, i64)> = standard.into_iter().filter(|(a, _)| !ARUDHA.contains(&a.as_str())).collect();
            for (i, a) in ARUDHA.iter().enumerate() {
                if on("arudhas") || i == 0 {
                    out.push((a.to_string(), p.arudhas[(i + turn as usize) % 12]));
                }
            }
            out
        }
        "varnada" => {
            let v: Vec<String> = std::iter::once("VL".to_string()).chain((2..13).map(|i| format!("V{i}"))).collect();
            cat(vec![lagna, al, pick(&ABBR[1..]), pick(&v.iter().map(String::as_str).collect::<Vec<_>>())])
        }
        "chara_karaka" => cat(vec![lagna, pick(&ABBR[1..]), pick(&ARUDHA)]),
        _ => cat(vec![lagna, al, pick(&["VG", "PP", "SL", "IL", "BB", "VL"])]), // the special lagna view
    })
}

/// A chart panel (charts.py `panel`): its title, the lagna's sign, each sign's bodies, and the varga's degrees.
#[allow(clippy::too_many_arguments)]
pub fn panel_of(c: &Ctx, spec: &Spec, view: &str, optional: &Map<String, Value>, karakas: &[(String, String)], users: &[(String, f64)],
                sign: Option<&SignOf>, retro_all: bool) -> Result<Map<String, Value>> {
    let own;
    let so = match sign {
        Some(s) => s,
        None => {
            own = SignOf::new(c, spec)?;
            &own
        }
    };
    let mut boxes: Vec<Vec<String>> = vec![Vec::new(); 12];
    for (label, g) in bodies(c, spec, view, optional, so)? {
        let mut label = label;
        if let Some((_, k)) = karakas.iter().find(|(a, _)| *a == label) {
            label = k.clone();
        } else if (retro_all || spec.kind == "varga" && spec.d == 1) && view != "graha_arudha" {
            if let Some(i) = PLANET_ABBR.iter().position(|a| *a == label) {
                if c.retrograde(PLANETS[i]) {
                    label.push('R');
                }
            }
        }
        boxes[g as usize].push(label);
    }
    for (label, lon) in users {
        boxes[so.sign(*lon)? as usize].push(label.clone());
    }
    let adj = c.adjusted.as_ref();
    if let Some(pl) = adj.and_then(|a| a.prasna_lagna) {
        boxes[so.sign(pl)? as usize].push("PLag".into());
    }
    // a varga takes the Muntha's own sign there (MunthaPreference), not the varga of its longitude
    let muntha = match adj.and_then(|a| a.muntha) {
        None => None,
        Some(m) => {
            let signs = adj.and_then(|a| a.muntha_signs.as_ref()).filter(|v| !v.is_empty());
            let k = V::DIVISIONS.iter().position(|&d| d == spec.d);
            let g = match (spec.kind == "varga", k, signs) {
                (true, Some(k), Some(v)) => *crate::dasa::py_index(v, k as i64).ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?,
                _ => so.sign(m)?,
            };
            if !(0..12).contains(&g) {
                return Err(Error::Internal(format!("KeyError: {g}")));
            }
            boxes[g as usize].push("Mu".into());
            Some((m, g))
        }
    };
    let mut out = Map::new();
    out.insert("title".into(), json!(title_of(spec, c)));
    out.insert("lagna".into(), json!(so.sign(c.ch.lagna_lon)?));
    out.insert("boxes".into(), Value::Object((0..12).map(|g| (g.to_string(), json!(boxes[g]))).collect()));
    out.insert("arudha_view".into(), json!(view == "graha_arudha" || view == "dual_graha_arudha"));
    if let Some((_, g)) = muntha {
        out.insert("muntha".into(), json!(g));
    }
    if spec.kind == "varga" || spec.kind == "bhava" {
        let opt = c.varga_options();
        let nine = c.nine();
        let mut degrees = Map::new();
        for (a, x) in ABBR.iter().zip(nine) {
            degrees.insert(a.to_string(), json!(crate::py::rem(V::varga_longitude(x, spec.d, &opt)?, 30.0)));
        }
        let pts = c.points();
        let mut more: Vec<(String, f64)> = Vec::new();
        for (n, x) in pts.iter().map(|(n, x)| (n.as_str(), *x)).chain(c.outer.iter().map(|(n, x)| (*n, *x))) {
            if ["Uranus", "Neptune", "Pluto", "Maandi", "Gulika"].contains(&n) {
                more.push((short(n).unwrap_or(n).to_string(), x));
            }
        }
        let mut longitudes = Map::new();
        for (a, x) in ABBR.iter().map(|a| a.to_string()).zip(nine).chain(more.iter().map(|(a, x)| (a.clone(), *x))) {
            longitudes.insert(a, json!(V::varga_longitude(x, spec.d, &opt)?));
        }
        for a in ["Ur", "Ne", "Pl"] {
            if let Some(x) = longitudes.get(a).and_then(Value::as_f64) {
                degrees.insert(a.into(), json!(crate::py::rem(x, 30.0)));
            }
        }
        if let Some((m, _)) = muntha {
            let x = V::varga_longitude(m, spec.d, &opt)?;
            degrees.insert("Mu".into(), json!(crate::py::rem(x, 30.0)));
            if spec.kind == "bhava" {
                // its longitude too, so a bhava chart names the rasi it moved from, as the grahas'
                longitudes.insert("Mu".into(), json!(x));
            }
        }
        out.insert("degrees".into(), Value::Object(degrees));
        out.insert("longitudes".into(), Value::Object(longitudes));
    }
    let retro: Vec<&str> = PLANET_ABBR.iter().zip(PLANETS).filter(|(_, p)| c.retrograde(p)).map(|(a, _)| *a).collect();
    out.insert("retro".into(), json!(retro));
    Ok(out)
}

/// service.py `panel`: the chart's panel; with `natal` a transit's bhava chart placed in the natal chart's houses.
pub fn panel(req: &Request) -> Result<Value> {
    let b = body(req)?;
    found((|| {
        let c = ctx::from_body(&b)?;
        let s = &c.s;
        let spec = parse_spec(b.get("spec"))?;
        let view = match b.get("view") {
            None | Some(Value::Null) => "standard".to_string(),
            Some(v) => v.as_str().filter(|v| VIEWS.contains(v)).ok_or_else(|| Error::Invalid("view: not one of the views".into()))?.to_string(),
        };
        let optional = match b.get("optional") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(m)) => {
                let mut o = Map::new();
                for (k, v) in m {
                    o.insert(k.clone(), json!(coerce::boolean(v).ok_or_else(|| Error::Invalid(format!("optional.{k}: a boolean")))?));
                }
                o
            }
            Some(_) => return Err(Error::Invalid("optional: an object".into())),
        };
        let natal_sign = match b.get("natal") {
            Some(n) if !n.is_null() && spec.kind == "bhava" => {
                let nc = ctx::raw(n, b.get("settings"))?;
                Some(SignOf::new(&nc, &spec)?)
            }
            Some(n) if !n.is_null() => {
                crate::birth::parse(n)?; // validated, as the Python's model does, though unused
                None
            }
            _ => None,
        };
        let users = super::keyinfo::user_points(&c)?;
        let mut karakas: Vec<(String, String)> = Vec::new();
        if view == "chara_karaka" {
            let nine = c.nine();
            let signs: Vec<i64> = nine.iter().map(|&x| crate::py::index(x, 30.0)).collect();
            let slots = crate::natal::chara_karaka_slots(&nine, &signs, s.int("chara_karakas"));
            for (i, k) in slots.iter().zip(crate::natal::KARAKA_SLOTS) {
                if *i == 0 {
                    continue;
                }
                // a graha in two slots (PK merged with MK) is labelled by the later, as the Python's dict keeps it
                let a = PLANET_ABBR[i - 1].to_string();
                match karakas.iter_mut().find(|(x, _)| *x == a) {
                    Some(slot) => slot.1 = k.to_string(),
                    None => karakas.push((a, k.to_string())),
                }
            }
        }
        Ok(Value::Object(panel_of(&c, &spec, &view, &optional, &karakas, &users, natal_sign.as_ref(), false)?))
    })())
}
