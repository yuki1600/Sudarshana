//! One call for a chart: everything the engines read about a moment and place (core_logic/ephemeris/build.py
//! `build_chart`, and points.py `special_points` and `kalavela_longitudes`). docs/SOURCES.md section 1 cites each part.

use serde_json::{json, Map, Value};
use swisseph::Swe;

use super::{ayanamsa_value, day_night_span, house_cusps, julian_day_ut, planet_positions_with, sunrise_sunset, Birth, Config, Houses,
            Nodes, Positions, Engine};
use crate::error::Result;
use crate::lagnas as L;
use crate::py;

/// The special lagnas, upagrahas and sphutas of a chart.
#[derive(Debug, Clone, PartialEq)]
pub struct SpecialPoints {
    pub sphutas: [(&'static str, f64); 14],
    pub varnada_lagnas: [f64; 12],
    /// Indu, Kunda, Hora, Ghati, Bhava, Vighati, Pranapada, Sree, Bhrigu Bindu (longitudes)
    pub special_lagnas: [(&'static str, f64); 9],
    pub indu_lagna_sign: i64,
    pub varnada_lagna_sign: i64,
    /// the five shadow points, then the six kalavelas
    pub upagrahas: Vec<(&'static str, f64)>,
    pub is_night: bool,
    pub vedic_weekday: i64,
}

/// What build_chart gives (see its docstring for each part's use).
#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub jd_ut: f64,
    pub ayanamsa: f64,
    pub positions: Positions,
    pub lagna_lon: f64,
    pub houses: Houses,
    pub sunrise_hours: f64,
    pub sunset_hours: f64,
    pub birth_time_hours: f64,
    pub local_sidereal_time_hours: f64,
    pub config: Config,
    pub special: Option<SpecialPoints>,
}

impl Chart {
    pub fn lon(&self, name: &str) -> f64 {
        self.positions.iter().find(|(n, _)| *n == name).map_or(0.0, |(_, p)| p.lon)
    }
}

fn local_jd(birth: &Birth, hour_local: f64) -> f64 {
    julian_day_ut(birth.year, birth.month, birth.day, hour_local - birth.tz_east_hours, birth.gregorian)
}

/// Kaala, Mrityu, Artha Prahara, Yama Ghantaka, Gulika and Maandi: the lagna rising at their moments (BPHS 3.66-70).
pub fn kalavela_longitudes(s: &mut Swe, birth: &Birth, cfg: &Config, lmt_6am: bool) -> Result<Vec<(&'static str, f64)>> {
    let mut span = day_night_span(s, birth, cfg, lmt_6am || cfg.upagraha_day_definition != 0)?;
    if cfg.upagraha_day_definition != 0 && !lmt_6am {
        span.weekday = day_night_span(s, birth, cfg, false)?.weekday; // the weekday stays the one that began at sunrise
    }
    // UpagrahaRiseMethod: Kaala, Mrityu, Artha Prahara, Yama Ghantaka, Mandi, Gulika
    let rise = |body: &str| match body {
        "Kaala" => cfg.upagraha_rise[0],
        "Mrityu" => cfg.upagraha_rise[1],
        "Artha_Prahara" => cfg.upagraha_rise[2],
        "Yama_Ghantaka" => cfg.upagraha_rise[3],
        "Mandi" => cfg.upagraha_rise[4],
        _ => cfg.upagraha_rise[5],
    };
    let mut out = Vec::with_capacity(6);
    for (body, lord) in L::KALAVELA_LORDS {
        let eighth = match body {
            "Mandi" => !cfg.mandi_in_saturn_portion,
            "Gulika" => !cfg.gulika_in_saturn_portion,
            _ => false,
        };
        let frac = L::kalavela_offset_fraction(span.weekday, span.is_night, lord, rise(body), eighth);
        let hour = span.start_hours + frac * (span.end_hours - span.start_hours);
        out.push((body, super::lagna_at(s, local_jd(birth, hour), birth, cfg)?));
    }
    Ok(out)
}

/// The special lagnas and upagrahas of a chart (points.py `special_points`).
fn special_points(s: &mut Swe, birth: &Birth, c: &Chart, cfg: &Config) -> Result<SpecialPoints> {
    let (lagna, moon, sun) = (c.lagna_lon, c.lon("Moon"), c.lon("Sun"));
    let span = day_night_span(s, birth, cfg, false)?;
    let rise = span.vedic_sunrise_hours;
    let sun_at_rise = if cfg.continuous_special_lagnas {
        sun
    } else {
        planet_positions_with(s, local_jd(birth, rise), cfg, Some(birth), false)?.iter().find(|p| p.0 == "Sun").map_or(0.0, |p| p.1.lon)
    };
    let t = birth.hour_local;
    let hora = L::hora_lagna(rise, t, sun_at_rise);
    let kal = kalavela_longitudes(s, birth, cfg, false)?;
    let gulika = kal.iter().find(|k| k.0 == "Gulika").map_or(0.0, |k| k.1);
    let mut upagrahas: Vec<(&'static str, f64)> = L::aprakash_grahas(sun, cfg.vyatipata_method).to_vec();
    upagrahas.extend(kal);
    Ok(SpecialPoints {
        sphutas: L::prashna_sphutas(lagna, moon, sun, gulika, c.lon("Rahu"), c.lon("Mars"), c.lon("Venus"), c.lon("Jupiter")),
        varnada_lagnas: L::varnada_lagnas(lagna, hora),
        special_lagnas: [
            ("Indu_Lagna", L::indu_lagna_longitude(lagna, moon)),
            ("Kunda", L::kunda(lagna)),
            ("Hora_Lagna", hora),
            ("Ghati_Lagna", L::ghati_lagna(rise, t, sun_at_rise)),
            ("Bhava_Lagna", L::bhava_lagna(rise, t, sun_at_rise)),
            ("Vighati_Lagna", L::vighati_lagna(sun_at_rise, rise, t)),
            ("Pranapada", L::pranapada(sun, rise, t)),
            ("Sree_Lagna", L::sree_lagna(lagna, moon)),
            ("Bhrigu_Bindu", L::bhrigu_bindu(moon, c.lon("Rahu"))),
        ],
        indu_lagna_sign: L::indu_lagna(lagna, moon).0,
        varnada_lagna_sign: L::varnada_lagna(lagna, hora),
        upagrahas,
        is_night: span.is_night,
        vedic_weekday: span.weekday,
    })
}

/// Everything the engines need from a birth (build.py `build_chart`).
pub fn build_chart(s: &mut Swe, birth: &Birth, cfg: &Config, house_system: &str, with_special_points: bool) -> Result<Chart> {
    let jd = birth.jd_ut();
    let positions = planet_positions_with(s, jd, cfg, Some(birth), false)?;
    let houses = house_cusps(s, jd, birth.latitude, birth.longitude_east, house_system, cfg)?;
    let sun = sunrise_sunset(s, birth, cfg)?;
    let (ayanamsa, lst) = if cfg.siddhanta == 1 {
        // the model's own ayanamsa and the sidereal time it shows
        (super::sss_chart(s, jd, cfg, Some(birth.longitude_east), Some(birth.latitude))?.ayanamsa, houses.armc / 15.0)
    } else {
        (ayanamsa_value(s, jd, cfg, Some(birth.longitude_east))?, py::rem(s.sidtime(jd) + birth.longitude_east / 15.0, 24.0))
    };
    let mut c = Chart {
        jd_ut: jd, ayanamsa, positions, lagna_lon: houses.ascendant, houses, sunrise_hours: sun.sunrise_hours,
        sunset_hours: sun.sunset_hours, birth_time_hours: birth.hour_local, local_sidereal_time_hours: lst, config: cfg.clone(),
        special: None,
    };
    if with_special_points {
        c.special = Some(special_points(s, birth, &c, cfg)?);
    }
    Ok(c)
}

/// EphemerisConfig as the Python's to_jsonable gives it (its fields in their order).
pub fn config_json(c: &Config) -> Value {
    json!({
        "ayanamsa": c.ayanamsa, "ayanamsa_offset_deg": c.ayanamsa_offset_deg, "custom_star": c.custom_star,
        "custom_star_longitude": c.custom_star_longitude, "custom_star_fixed_plane": c.custom_star_fixed_plane,
        "nodes": if c.nodes == Nodes::Mean { "mean" } else { "true" }, "topocentric": c.topocentric, "true_positions": c.true_positions,
        "apparent_refraction": c.apparent_refraction, "no_aberration": c.no_aberration,
        "no_gravitational_deflection": c.no_gravitational_deflection, "no_nutation": c.no_nutation,
        "sunrise_definition": c.sunrise_definition, "upagraha_rise": c.upagraha_rise,
        "mandi_in_saturn_portion": c.mandi_in_saturn_portion, "gulika_in_saturn_portion": c.gulika_in_saturn_portion,
        "upagraha_day_definition": c.upagraha_day_definition, "vyatipata_method": c.vyatipata_method,
        "continuous_special_lagnas": c.continuous_special_lagnas, "ephe_path": null, "swisseph_202": c.swisseph_202,
        "siddhanta": c.siddhanta, "sss_discs": c.sss_discs, "ephemeris": if c.ephemeris == Engine::Xalen { "xalen" } else { "swiss" },
    })
}

/// A place as the Python's dict of it.
pub fn place_json(p: &super::Place) -> Value {
    json!({"lon": p.lon, "lat": p.lat, "speed": p.speed, "retrograde": p.retrograde, "sign_index": p.sign_index,
           "deg_in_sign": p.deg_in_sign, "dist": p.dist, "lat_speed": p.lat_speed, "dist_speed": p.dist_speed})
}

pub fn houses_json(h: &Houses) -> Value {
    json!({"system": h.system, "cusps": h.cusps, "ascendant": h.ascendant, "mc": h.mc, "armc": h.armc, "vertex": h.vertex})
}

fn pairs<T: serde::Serialize>(items: &[(&str, T)]) -> Value {
    Value::Object(items.iter().map(|(k, v)| (k.to_string(), json!(v))).collect())
}

impl Chart {
    /// The chart dict as the Python's to_jsonable gives it, its keys in the same order.
    pub fn to_json(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("jd_ut".into(), json!(self.jd_ut));
        m.insert("ayanamsa".into(), json!(self.ayanamsa));
        m.insert("positions".into(), Value::Object(self.positions.iter().map(|(n, p)| (n.to_string(), place_json(p))).collect()));
        m.insert("planet_longitudes".into(), Value::Object(self.positions.iter().map(|(n, p)| (n.to_string(), json!(p.lon))).collect()));
        m.insert("planet_signs".into(), Value::Object(self.positions.iter().map(|(n, p)| (n.to_string(), json!(L::sign_of(p.lon)))).collect()));
        m.insert("retrograde".into(), Value::Object(self.positions.iter().map(|(n, p)| (n.to_string(), json!(p.retrograde))).collect()));
        m.insert("lagna_lon".into(), json!(self.lagna_lon));
        m.insert("lagna_sign".into(), json!(L::sign_of(self.lagna_lon)));
        m.insert("houses".into(), houses_json(&self.houses));
        m.insert("sunrise_hours".into(), json!(self.sunrise_hours));
        m.insert("sunset_hours".into(), json!(self.sunset_hours));
        m.insert("birth_time_hours".into(), json!(self.birth_time_hours));
        m.insert("local_sidereal_time_hours".into(), json!(self.local_sidereal_time_hours));
        m.insert("config".into(), config_json(&self.config));
        if let Some(sp) = &self.special {
            m.insert("sphutas".into(), pairs(&sp.sphutas));
            m.insert("varnada_lagnas".into(), json!(sp.varnada_lagnas));
            let mut sl = match pairs(&sp.special_lagnas) {
                Value::Object(o) => o,
                _ => Map::new(),
            };
            sl.insert("Indu_Lagna_sign".into(), json!(sp.indu_lagna_sign));
            sl.insert("Varnada_Lagna_sign".into(), json!(sp.varnada_lagna_sign));
            m.insert("special_lagnas".into(), Value::Object(sl));
            m.insert("upagrahas".into(), pairs(&sp.upagrahas));
            m.insert("is_night".into(), json!(sp.is_night));
            m.insert("vedic_weekday".into(), json!(sp.vedic_weekday));
        }
        m
    }
}
