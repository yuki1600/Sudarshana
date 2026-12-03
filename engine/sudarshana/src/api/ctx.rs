//! A request's chart, as server/service.py `_raw` builds it: the birth and settings validated, the settings' process-wide
//! tables set for this request (`apply_process_wide`), the chart with its outer grahas and nakshatra correction, and the
//! configuration the engines search with (topocentric and refraction off: only the chart's positions use the place).

use serde_json::{json, Map, Value};

use crate::birth;
use crate::coerce;
use crate::py;
use crate::ephemeris::{ayanamsa_value, build_chart, planet_positions_with, Birth, Chart, Config};
use crate::error::{Error, Result};
use crate::settings::Settings;
use crate::vargas::VargaOptions;

pub const PLANETS: [&str; 9] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
pub const PLANET_ABBR: [&str; 9] = ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
pub const SIGNS: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];

pub struct Ctx {
    pub birth: Birth,
    pub s: Settings,
    /// the engines' configuration (topocentric and refraction off)
    pub cfg: Config,
    pub ch: Chart,
    pub outer: Vec<(&'static str, f64)>,
    pub nakshatra_correction: f64,
    /// the birth's `adjust`, when it has one: the chart's bodies moved (a mode's chart that is not a moment)
    pub adjusted: Option<Adjusted>,
}

/// What a birth's `adjust` added to its chart beyond moving its bodies (basics.adjusted).
#[derive(Debug, Clone, Default)]
pub struct Adjusted {
    pub prasna_lagna: Option<f64>,
    pub muntha: Option<f64>,
    pub muntha_signs: Option<Vec<i64>>,
    /// Indu and Varnada lagna's signs, which an arc moves as it moves the special lagnas' longitudes
    pub moved_signs: Option<(f64, f64)>,
}

/// service.AdjustIn, as pydantic reads it.
pub(crate) struct AdjustIn {
    base: Option<Value>,
    arc: f64,
    lons: Vec<(String, f64)>,
    lagna: Option<f64>,
    prasna_lagna: Option<f64>,
    muntha: Option<f64>,
    muntha_signs: Option<Vec<i64>>,
}

impl AdjustIn {
    /// As pydantic's model_dump gives it: every field, the defaults filled in, `base` the object as it came.
    pub(crate) fn dump(&self) -> Value {
        let lons: Map<String, Value> = self.lons.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        json!({"base": self.base, "arc": self.arc, "lons": lons, "lagna": self.lagna, "prasna_lagna": self.prasna_lagna,
               "muntha": self.muntha, "muntha_signs": self.muntha_signs})
    }
}

/// A birth's `adjust` as service.AdjustIn validates it (a 422 for a field of the wrong kind).
pub(crate) fn adjust_in(v: &Value) -> Result<AdjustIn> {
    let o = v.as_object().ok_or_else(|| Error::Invalid("birth.adjust: an object".into()))?;
    let bad = |k: &str| Error::Invalid(format!("birth.adjust.{k}: a number"));
    let opt = |k: &str| -> Result<Option<f64>> {
        match o.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(x) => coerce::float(x).map(Some).ok_or_else(|| bad(k)),
        }
    };
    let base = match o.get("base") {
        None | Some(Value::Null) => None,
        Some(b @ Value::Object(_)) => Some(b.clone()),
        Some(_) => return Err(Error::Invalid("birth.adjust.base: an object".into())),
    };
    let lons = match o.get("lons") {
        None => Vec::new(),
        Some(Value::Object(m)) => m.iter().map(|(k, x)| coerce::float(x).map(|f| (k.clone(), f)).ok_or_else(|| bad("lons"))).collect::<Result<_>>()?,
        Some(_) => return Err(Error::Invalid("birth.adjust.lons: an object".into())),
    };
    let muntha_signs = match o.get("muntha_signs") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(a.iter().map(|x| coerce::int(x).ok_or_else(|| bad("muntha_signs"))).collect::<Result<_>>()?),
        Some(_) => return Err(Error::Invalid("birth.adjust.muntha_signs: a list".into())),
    };
    Ok(AdjustIn { base, arc: opt("arc")?.unwrap_or(0.0), lons, lagna: opt("lagna")?, prasna_lagna: opt("prasna_lagna")?, muntha: opt("muntha")?,
                  muntha_signs })
}

/// basics.adjusted: the chart with its bodies moved: `base`'s longitudes taken (a chart whose longitudes this one
/// takes), `arc` added to every point, `lons` in place of some grahas, `lagna` for the lagna. A position keeps its other
/// fields (its degrees in the sign too, as the Python's dict update leaves them).
fn adjusted(ch: &mut Chart, adj: &AdjustIn, base: Option<&Chart>) -> Result<Adjusted> {
    let mut out = Adjusted { prasna_lagna: adj.prasna_lagna, muntha: adj.muntha, muntha_signs: adj.muntha_signs.clone(), moved_signs: None };
    if let Some(b) = base {
        ch.lagna_lon = b.lagna_lon;
        for (n, p) in ch.positions.iter_mut() {
            p.lon = b.lon(n);
        }
        if let (Some(sp), Some(bsp)) = (ch.special.as_mut(), b.special.as_ref()) {
            sp.sphutas = bsp.sphutas;
            sp.varnada_lagnas = bsp.varnada_lagnas;
            sp.special_lagnas = bsp.special_lagnas;
            sp.indu_lagna_sign = bsp.indu_lagna_sign;
            sp.varnada_lagna_sign = bsp.varnada_lagna_sign;
            sp.upagrahas = bsp.upagrahas.clone();
        }
    }
    if adj.arc != 0.0 {
        let mv = |x: f64| py::rem(x + adj.arc, 360.0);
        ch.lagna_lon = mv(ch.lagna_lon);
        for (_, p) in ch.positions.iter_mut() {
            p.lon = mv(p.lon);
        }
        if let Some(sp) = ch.special.as_mut() {
            sp.varnada_lagnas = sp.varnada_lagnas.map(mv);
            for x in sp.special_lagnas.iter_mut() {
                x.1 = mv(x.1);
            }
            for x in sp.upagrahas.iter_mut() {
                x.1 = mv(x.1);
            }
            for x in sp.sphutas.iter_mut() {
                x.1 = mv(x.1);
            }
            out.moved_signs = Some((mv(sp.indu_lagna_sign as f64), mv(sp.varnada_lagna_sign as f64)));
        }
    }
    for (n, x) in &adj.lons {
        // a name not among the grahas is the Python's KeyError
        let p = ch.positions.iter_mut().find(|(m, _)| m == n).ok_or(Error::NotPorted("a moved body that isn't a graha"))?;
        p.1.lon = *x;
    }
    if let Some(l) = adj.lagna {
        ch.lagna_lon = l;
    }
    let inside = |x: f64| (0.0..360.0).contains(&x);
    if !inside(ch.lagna_lon) || ch.positions.iter().any(|(_, p)| !inside(p.lon)) {
        return Err(Error::NotPorted("a moved body outside 0 to 360 degrees"));
    }
    for (_, p) in ch.positions.iter_mut() {
        p.sign_index = py::floordiv(p.lon, 30.0) as i64;
    }
    Ok(out)
}

/// The settings' process-wide tables, for this request (server/settings.py `apply_process_wide`).
pub fn apply_process_wide(s: &Settings) {
    crate::strength::set_nodal_exaltation(s.bool("nodal_parasara"));
    crate::shadbala::set_moolatrikona_bphs(s.bool("moolatrikona_bphs"));
}

/// The varga schemes of the settings (server/settings.py `varga_options`).
pub fn varga_options(s: &Settings) -> VargaOptions {
    let d = |n: i64| s.int(&format!("d{n}"));
    VargaOptions {
        d2: d(2), d3: d(3), d4: d(4), d5: d(5), d7: d(7), d8: d(8), d9: d(9), d10: d(10), d11: d(11), d12: d(12), d16: d(16),
        d20: d(20), d24: d(24), d27: d(27), d30: d(30), d60: d(60), d81: d(81), d108: d(108), d150: d(150),
        mirror_reversed_longitudes: s.bool("mirror_reversed_longitudes"), equal_d30_longitudes: s.bool("equal_d30_longitudes"),
        ..VargaOptions::default()
    }
}

/// The chart of a `birth` (JSON) under `settings` (JSON or absent).
pub fn raw(birth_v: &Value, settings_v: Option<&Value>) -> Result<Ctx> {
    let bi = birth::parse(birth_v)?;
    let adj = if bi.adjust.is_null() { None } else { Some(adjust_in(&bi.adjust)?) };
    let s = Settings::from_request(settings_v)?;
    apply_process_wide(&s);
    let cfg0 = s.config();
    let birth = bi.birth;
    let mut sw = swisseph::lock();
    let ch = build_chart(&mut sw, &birth, &cfg0, "PORPHYRY", true)?;
    let all = planet_positions_with(&mut sw, birth.jd_ut(), &cfg0, Some(&birth), true)?;
    let outer = all.iter().filter(|(n, _)| ["Uranus", "Neptune", "Pluto"].contains(n)).map(|(n, p)| (*n, p.lon)).collect();
    let nakshatra_correction = if s.bool("sidereal_nakshatras_in_tropical") && s.str("ayanamsa") == "TROPICAL" {
        let spica = Config { ayanamsa: "CUSTOM_STAR".into(), custom_star: Some(",alVir".into()), custom_star_longitude: 180.0,
                             custom_star_fixed_plane: false, ..cfg0.clone() };
        -ayanamsa_value(&mut sw, birth.jd_ut(), &spica, None)?
    } else {
        0.0
    };
    let cfg = Config { topocentric: false, apparent_refraction: false, ..cfg0 };
    drop(sw);
    let mut ch = ch;
    let adjusted = match adj {
        None => None,
        Some(a) => {
            // the base chart under the same settings; one the Python can't read is its to answer (a 500 there)
            let base = match &a.base {
                Some(bv) => Some(raw(bv, settings_v).map_err(|_| Error::NotPorted("an adjust whose base isn't a chart"))?.ch),
                None => None,
            };
            apply_process_wide(&s);
            Some(adjusted(&mut ch, &a, base.as_ref())?)
        }
    };
    Ok(Ctx { birth, s, cfg, ch, outer, nakshatra_correction, adjusted })
}

/// The request's chart: its body's `birth` and `settings`.
/// A ChartReq's chart (server/app/chart_routes.py: birth, settings and a name, a string).
pub fn from_body(b: &Value) -> Result<Ctx> {
    if b.get("name").is_some_and(|n| !n.is_string()) {
        return Err(Error::Invalid("name: a string".into()));
    }
    raw(b.get("birth").ok_or_else(|| Error::Invalid("birth: required".into()))?, b.get("settings"))
}

impl Ctx {
    pub fn lon(&self, name: &str) -> f64 {
        self.ch.lon(name)
    }

    /// The lagna and Sun .. Ketu.
    pub fn nine(&self) -> [f64; 10] {
        let mut out = [self.ch.lagna_lon; 10];
        for (i, p) in PLANETS.iter().enumerate() {
            out[i + 1] = self.lon(p);
        }
        out
    }

    pub fn retrograde(&self, name: &str) -> bool {
        self.ch.positions.iter().find(|(n, _)| *n == name).is_some_and(|(_, p)| p.retrograde)
    }

    pub fn varga_options(&self) -> VargaOptions {
        varga_options(&self.s)
    }

    /// The chart dict's JSON (the /api/chart answer).
    pub fn chart_json(&self) -> Map<String, Value> {
        let mut out = self.ch.to_json();
        out.insert("outer".into(), Value::Object(self.outer.iter().map(|(n, x)| (n.to_string(), serde_json::json!(x))).collect()));
        out.insert("nakshatra_correction".into(), serde_json::json!(self.nakshatra_correction));
        if let Some(a) = &self.adjusted {
            out.insert("prasna_lagna".into(), serde_json::json!(a.prasna_lagna));
            out.insert("muntha".into(), serde_json::json!(a.muntha));
            out.insert("muntha_signs".into(), serde_json::json!(a.muntha_signs));
            if let (Some((indu, varnada)), Some(Value::Object(sl))) = (a.moved_signs, out.get_mut("special_lagnas")) {
                sl.insert("Indu_Lagna_sign".into(), serde_json::json!(indu));
                sl.insert("Varnada_Lagna_sign".into(), serde_json::json!(varnada));
            }
        }
        out
    }

    /// server/basics.py `_points`: every point of the Key Info list by name, in its order.
    pub fn points(&self) -> Vec<(String, f64)> {
        let sp = self.ch.special.as_ref().expect("a chart with its special points");
        let sl = |k: &str| sp.special_lagnas.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
        let up = |k: &str| sp.upagrahas.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
        let sph = |k: &str| sp.sphutas.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
        let mut m: Vec<(String, f64)> = vec![
            ("Lagna".into(), self.ch.lagna_lon), ("Maandi".into(), up("Mandi")), ("Gulika".into(), up("Gulika")),
            ("Bhava Lagna".into(), sl("Bhava_Lagna")), ("Hora Lagna".into(), sl("Hora_Lagna")), ("Ghati Lagna".into(), sl("Ghati_Lagna")),
            ("Vighati Lagna".into(), sl("Vighati_Lagna")), ("Varnada Lagna".into(), sp.varnada_lagnas[0]), ("Sree Lagna".into(), sl("Sree_Lagna")),
            ("Pranapada Lagna".into(), sl("Pranapada")), ("Indu Lagna".into(), sl("Indu_Lagna")), ("Bhrigu Bindu".into(), sl("Bhrigu_Bindu")),
            ("Dhooma".into(), up("Dhuma")), ("Vyatipata".into(), up("Vyatipata")), ("Parivesha".into(), up("Parivesha")),
            ("Indra Chapa".into(), up("Indra Chapa")), ("Upaketu".into(), up("Upaketu")), ("Kaala".into(), up("Kaala")),
            ("Mrityu".into(), up("Mrityu")), ("Artha Prahara".into(), up("Artha_Prahara")), ("Yama Ghantaka".into(), up("Yama_Ghantaka")),
            ("Prana Sphuta".into(), sph("prana_sphuta")), ("Deha Sphuta".into(), sph("deha_sphuta")), ("Mrityu Sphuta".into(), sph("mrityu_sphuta")),
            ("Sookshma TriSphuta".into(), sph("sookshma_trisphuta")), ("Tithi Sphuta".into(), sph("tithi_sphuta")),
            ("Yoga Sphuta (Sun-Moon)".into(), sph("yoga_sphuta")), ("Rahu Tithi Sphuta".into(), sph("rahu_tithi_sphuta")),
            ("Kshetra Sphuta".into(), sph("kshetra_sphuta")), ("Beeja Sphuta".into(), sph("beeja_sphuta")), ("TriSphuta".into(), sph("trisphuta")),
            ("ChatusSphuta".into(), sph("chatusphuta")), ("PanchaSphuta".into(), sph("panchasphuta")), ("Kunda".into(), sl("Kunda")),
            ("Yoga Sphuta".into(), sph("yogi_sphuta")), ("Avayoga Sphuta".into(), sph("avayogi_sphuta")),
        ];
        for i in 0..12 {
            m.push((format!("V{}", i + 1), sp.varnada_lagnas[i]));
        }
        for p in PLANETS {
            m.push((p.to_string(), self.lon(p)));
        }
        m
    }
}
