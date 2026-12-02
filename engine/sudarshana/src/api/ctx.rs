//! A request's chart, as server/service.py `_raw` builds it: the birth and settings validated, the settings' process-wide
//! tables set for this request (`apply_process_wide`), the chart with its outer grahas and nakshatra correction, and the
//! configuration the engines search with (topocentric and refraction off: only the chart's positions use the place).

use serde_json::{Map, Value};

use crate::birth;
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
    if !bi.adjust.is_null() {
        return Err(Error::NotPorted("a mode's moved bodies (adjust)"));
    }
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
    Ok(Ctx { birth, s, cfg, ch, outer, nakshatra_correction })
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
