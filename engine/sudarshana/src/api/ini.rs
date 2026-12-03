//! Preferences .ini files (server/ini.py): POST /api/ini/parse, the options a preferences .ini sets (only those that
//! differ from the defaults and that the option allows; what the app has no use for is left out); POST /api/ini/export,
//! the default ini (data/default_settings.ini) with the current options written over it, in its own layout.

use serde_json::{json, Map, Value};

use super::{body, Request};
use crate::error::{Error, Result};
use crate::py;
use crate::settings::{option_of, Settings};

/// How an ini value maps to the option's, and back.
#[derive(Clone, Copy, PartialEq)]
enum K {
    /// "0" (or "0.000000") false, else true; written 0 or 1
    Bool,
    /// the other way round
    Not,
    /// int(); written as it is
    Int,
    /// float(); written "%f"
    Float,
    /// the text as it is
    Str,
    /// TrueNodes: "0" mean, else true
    Nodes,
    /// AspectValueMax: int(float()); written "%f"
    Aspect,
}

/// ini key -> (option key, how the ini's value maps to the option's and back) (ini.KEYS)
const KEYS: [(&str, &str, K); 123] = [
    ("HoraPreference", "d2", K::Int),
    ("D3Preference", "d3", K::Int),
    ("D4Preference", "d4", K::Int),
    ("D5Preference", "d5", K::Int),
    ("D7Preference", "d7", K::Int),
    ("D8Preference", "d8", K::Int),
    ("D9Preference", "d9", K::Int),
    ("D10Preference", "d10", K::Int),
    ("D11Preference", "d11", K::Int),
    ("D12Preference", "d12", K::Int),
    ("D16Preference", "d16", K::Int),
    ("D20Preference", "d20", K::Int),
    ("D24Preference", "d24", K::Int),
    ("D27Preference", "d27", K::Int),
    ("D30Preference", "d30", K::Int),
    ("D60Preference", "d60", K::Int),
    ("D108Preference", "d108", K::Int),
    ("D150Preference", "d150", K::Int),
    ("D150NamePreference", "d150_names", K::Int),
    ("VyatipataMethod", "vyatipata_method", K::Int),
    ("MandiInSaturnPortion", "mandi_in_saturn_portion", K::Bool),
    ("GulikaInSaturnPortion", "gulika_in_saturn_portion", K::Bool),
    ("TopocentricPositions", "topocentric", K::Bool),
    ("TruePositions", "true_positions", K::Bool),
    ("NoNutation", "no_nutation", K::Bool),
    ("NoAberration", "no_aberration", K::Bool),
    ("NoGravDeflection", "no_gravitational_deflection", K::Bool),
    ("ApparentRefraction", "apparent_refraction", K::Bool),
    ("TrueNodes", "nodes", K::Nodes),
    ("LagnaUsedInMoolaDasa", "moola_lagna", K::Bool),
    ("MoonUsedInMoolaDasa", "moola_moon", K::Bool),
    ("SunUsedInMoolaDasa", "moola_sun", K::Bool),
    ("MoolaDasaNoCorrectionInMoolaTrikona", "moola_no_correction", K::Bool),
    ("DeltaFromUserSelectedAyanamsa", "ayanamsa_offset_deg", K::Float),
    ("HouseTypeWanted", "house_type", K::Int),
    ("HouseCuspsInMiddle", "house_cusp_in_middle", K::Bool),
    ("BhavaChartRef", "bhava_ref", K::Int),
    ("HousesFromNodesReversed", "bhava_nodes_reversed", K::Bool),
    ("SpecialYearForTajaka", "special_year_tajaka", K::Bool),
    ("SpecialYearForTP", "special_year_tp", K::Bool),
    ("DasaSeshamInMundaneCharts", "dasa_sesham_mundane", K::Bool),
    ("UseCompundRelationshipInAvasthas", "avastha_compound", K::Bool),
    ("CompoundRelationshipsFromRasi", "vimsopaka_from_rasi", K::Bool),
    ("LifeCycleYears", "lifecycle_years", K::Float),
    ("SunriseDefinition", "sunrise_definition", K::Int),
    ("WeekdayDefinition", "weekday_definition", K::Int),
    ("WeekdayDefinitionKaala", "mahakala_definition", K::Int),
    ("MBTablePreference", "mrityu_second_table", K::Bool),
    ("MBLocationPreference", "mrityu_location", K::Int),
    ("UpagrahaDayDefinition", "upagraha_day_definition", K::Int),
    ("TrueTajaka", "tajaka_true_year", K::Bool),
    ("TropicalTajaka", "tajaka_tropical", K::Bool),
    ("MunthaPreference", "muntha_method", K::Int),
    ("ShoolaDasaAntardasaStart", "shoola_ad", K::Int),
    ("CharaKarakaDefinition", "chara_karakas", K::Int),
    ("NaisargikaDasaNoADForMDLord", "naisargika_no_lord", K::Bool),
    ("NaisargikaDasa3rd10thNoAD", "naisargika_3_10", K::Bool),
    ("NaisargikaDasaOthersNoAD", "naisargika_others", K::Bool),
    ("SwarudhaInAmsaBala", "swarudha", K::Int),
    ("CombustionBadInAmsaBala", "amsa_combustion", K::Bool),
    ("DispositorCombustionBadInAmsaBala", "amsa_dispositor_combustion", K::Bool),
    ("DefeatBadInAmsaBala", "amsa_defeat", K::Bool),
    ("DispositorDefeatBadInAmsaBala", "amsa_dispositor_defeat", K::Bool),
    ("NeechaBadInAmsaBala", "amsa_neecha", K::Bool),
    ("DispositorNeechaBadInAmsaBala", "amsa_dispositor_neecha", K::Bool),
    ("DispositorNeechaRasiBadInAmsaBala", "amsa_dispositor_neecha_rasi", K::Bool),
    ("PoorVimsopakaBadInAmsaBala", "amsa_poor_vimsopaka", K::Bool),
    ("DispositorPoorVimsopakaBadInAmsaBala", "amsa_dispositor_poor_vimsopaka", K::Bool),
    ("SayanadiBadInAmsaBala", "amsa_sayanadi", K::Bool),
    ("DispositorSayanadiBadInAmsaBala", "amsa_dispositor_sayanadi", K::Bool),
    ("CombustionSpecialRuleVenusMercury", "combustion_by_motion", K::Bool),
    ("SudasaADOption", "sudasa_ad", K::Int),
    ("AshtakaVargaDefinition", "av_definition", K::Int),
    ("BhavaDrivenSarvaAshtakaVarga", "av_bhava_driven_sav", K::Bool),
    ("SudarsanaChakraDasaAD", "sudarsana_ad_lord", K::Bool),
    ("KalachakraDasaCalculation", "kalachakra_method", K::Int),
    ("KCDRohini4NavamsaInLeo", "kalachakra_rohini_leo", K::Bool),
    ("NodesInArudhas", "arudha_nodes", K::Bool),
    ("ExceptionsInBhavaArudhas", "arudha_exceptions_bhava", K::Bool),
    ("ExceptionsInGrahaArudhas", "arudha_exceptions_graha", K::Bool),
    ("ArudhaBasePlanet", "arudha_base", K::Int),
    ("LongitudeBasedBhavaArudhas", "arudha_longitude", K::Bool),
    ("DivLongsInBhavaArudhas", "arudha_div_longs", K::Bool),
    ("DrigdasaOfParasara", "drig_parasara", K::Bool),
    ("SolarMonthUsedInTP", "tp_solar_month", K::Bool),
    ("LunarYrSign", "lunar_year_sign", K::Int),
    ("SolarYrSign", "solar_year_sign", K::Int),
    ("SolarYrTrop", "solar_tropical", K::Bool),
    ("SiderealNaksharasInTropical", "sidereal_nakshatras_in_tropical", K::Bool),
    ("Siddhanta", "siddhanta", K::Int),
    ("Use1DegInD30ForDivLong", "equal_d30_longitudes", K::Bool),
    ("AspectValueMax", "aspect_full", K::Aspect),
    ("AspectEvalAsPerParasara", "aspect_parasara", K::Bool),
    ("FixedPlaneInCustomStarAyanamsa", "custom_star_fixed_plane", K::Bool),
    ("CustomStarLongitude", "custom_star_longitude", K::Float),
    ("CustomStarCode", "custom_star", K::Str),
    ("TaraDasaParasara", "tara_parasara", K::Bool),
    ("TaraDasaDirectionFromStar", "tara_direction_from_star", K::Bool),
    ("NodalExaltationParasara", "nodal_parasara", K::Bool),
    ("PushkaraBhagaJP", "pushkara_patel", K::Not),
    ("KaalaInDayNightSeparate", "kaala_day_night_separate", K::Bool),
    ("DivLongFromEndToo", "mirror_reversed_longitudes", K::Bool),
    ("ContinuousSpecialLagnas", "continuous_special_lagnas", K::Bool),
    ("CharaDasaExaltationException", "chara_exaltation", K::Bool),
    ("NarayanaDasaChart", "narayana_varga", K::Int),
    ("LagnamsakaDasaChart", "lagnamsaka_varga", K::Int),
    ("PadanathamsaDasaChart", "padanathamsa_varga", K::Int),
    ("ParyaayaDasaChart", "paryaya_varga", K::Int),
    ("SCDasaVarga", "sudarsana_varga", K::Int),
    ("BuddhiGatiDasaVarga", "buddhi_varga", K::Int),
    ("SpecialLagnaOn", "special_lagna_on", K::Bool),
    ("SpecialLagnaPlanet", "special_lagna_planet", K::Int),
    ("SpecialLagnaSpeedFactor", "special_lagna_speed", K::Int),
    ("SpecialLagnaNodesReverse", "special_lagna_nodes_reverse", K::Bool),
    ("SpecialPointOn", "special_point_on", K::Bool),
    ("SpecialPointBehindAfter", "special_point_after", K::Bool),
    ("SpecialPointPlanetIndex", "special_point_planet", K::Int),
    ("SpecialPointSahamIndex", "special_point_saham", K::Int),
    ("SpecialPointSignIndex", "special_point_sign", K::Int),
    ("SpecialPointPlanetIndex1", "special_point_planet", K::Int),
    ("SpecialPointPlanetIndex2", "special_point_planet2", K::Int),
    ("SpecialPointName", "special_point_name", K::Str),
    ("SpecialPointSymbol", "special_point_symbol", K::Str),
];
/// keys with one value per dasa ("YearDefinition=<dasa> <value>"): the first dasa's is read, every line written (ini.PER_DASA)
const PER_DASA: [(&str, &str, K); 6] = [
    ("YearDefinition", "year_definition", K::Int),
    ("YearLength", "year_length", K::Float),
    ("NakshatraDasaStartPoint", "dasa_seed", K::Int),
    ("NaksDasaADMethodPreference", "dasa_ad_method", K::Int),
    ("NakshatraDasaShift", "dasa_shift", K::Int),
    ("AntiZodiacalDasa", "dasa_reverse", K::Bool),
];
const AYANAMSA_CODES: [i64; 22] = [17, 0, 21, 2, 4, 19, 1, 20, 18, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

/// LINE: `^([A-Za-z_.0-9]+)=(.*)$`, the key and the value.
fn line_parts(ln: &str) -> Option<(&str, &str)> {
    let eq = ln.find('=')?;
    let key = &ln[..eq];
    if key.is_empty() || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.') {
        return None;
    }
    Some((key, &ln[eq + 1..]))
}

/// Python's == between an ini value and an option's: numbers (and bools, as 0 and 1) by value, text by text.
fn py_eq(a: &Value, b: &Value) -> bool {
    let num = |v: &Value| match v {
        Value::Number(n) => n.as_f64(),
        Value::Bool(x) => Some(f64::from(u8::from(*x))),
        _ => None,
    };
    match (a, b) {
        (Value::String(x), Value::String(y)) => x == y,
        _ => match (num(a), num(b)) {
            (Some(x), Some(y)) => x == y,
            _ => a == b,
        },
    }
}

/// An ini value read as its option's (None where the Python's reading raises a ValueError or IndexError and the line is
/// skipped).
fn read(k: K, v: &str) -> Result<Option<Value>> {
    Ok(match k {
        K::Bool => Some(json!(v != "0" && v != "0.000000")),
        K::Not => Some(json!(v == "0" || v == "0.000000")),
        K::Str => Some(json!(v)),
        K::Nodes => Some(json!(if v != "0" { "true" } else { "mean" })),
        K::Int => {
            if !v.is_ascii() {
                return Err(Error::NotPorted("an ini number written with other digits"));
            }
            match py::parse_int(v) {
                None => None,
                Some(Some(n)) => Some(json!(n)),
                // an int no option takes
                Some(None) => Some(json!(f64::INFINITY)),
            }
        }
        K::Float | K::Aspect => {
            if !v.is_ascii() {
                return Err(Error::NotPorted("an ini number written with other digits"));
            }
            match py::parse_float(v) {
                None => None,
                Some(x) if k == K::Float => Some(json!(x)),
                Some(x) if x.is_nan() => None,
                Some(x) if x.is_infinite() => return Err(Error::Internal("OverflowError: cannot convert float infinity to integer".into())),
                Some(x) => Some(json!(x.trunc() as i64)),
            }
        }
    })
}

/// POST /api/ini/parse
pub fn parse(req: &Request) -> Result<Value> {
    let b = body(req)?;
    let text = b.get("content").and_then(Value::as_str).ok_or_else(|| Error::Invalid("content: a string".into()))?;
    let mut out = Map::new();
    // options holding a float that isn't finite (float("nan"), "inf"): JSON can't carry them, the Python's answer fails
    let mut unwritable: Vec<String> = Vec::new();
    let ayanamsa_default = option_of("ayanamsa").map_or(Value::Null, |(_, d)| d);
    for ln in py::splitlines(text) {
        let Some((k, v)) = line_parts(py::strip(ln)) else { continue };
        let v = py::strip(v);
        if k == "UserSelectedAyanamsa" {
            if !v.is_empty() && v.chars().all(|c| c.is_numeric()) {
                if !v.is_ascii() {
                    return Err(Error::NotPorted("an ayanamsa code written with other digits"));
                }
                if let Some(i) = v.parse::<i64>().ok().and_then(|n| AYANAMSA_CODES.iter().position(|c| *c == n)) {
                    let key = crate::ephemeris::AYANAMSAS[i].key;
                    if ayanamsa_default != json!(key) {
                        out.insert("ayanamsa".into(), json!(key));
                    }
                }
            }
            continue;
        }
        let (opt, kind, value) = if let Some(&(_, opt, kind)) = PER_DASA.iter().find(|x| x.0 == k) {
            if !v.starts_with("0 ") {
                continue;
            }
            let Some(second) = py::split(v).nth(1) else { continue };
            (opt, kind, second)
        } else if let Some(&(_, opt, kind)) = KEYS.iter().find(|x| x.0 == k) {
            (opt, kind, v)
        } else {
            continue;
        };
        if kind == K::Float && py::parse_float(value).is_some_and(|x| !x.is_finite()) {
            // never one of the choices (a float option has none) and never its default
            unwritable.retain(|k| k != opt);
            unwritable.push(opt.to_string());
            out.insert(opt.into(), Value::Null);
            continue;
        }
        let Some(value) = read(kind, value)? else { continue };
        let (choices, default) = option_of(opt).ok_or_else(|| Error::Internal(format!("KeyError: '{opt}'")))?;
        if let Some(c) = choices.filter(|c| !c.is_empty()) {
            if !c.iter().any(|x| py_eq(&value, x)) {
                continue;
            }
        }
        if !py_eq(&value, &default) {
            unwritable.retain(|k| k != opt);
            out.insert(opt.into(), value);
        }
    }
    if !unwritable.is_empty() {
        return Err(Error::Internal("ValueError: Out of range float values are not JSON compliant".into()));
    }
    Ok(Value::Object(out))
}

/// How an option's value is written in the ini.
fn show(k: K, v: &Value) -> String {
    let truthy = match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Null => false,
        _ => true,
    };
    match k {
        K::Bool => i64::from(truthy).to_string(),
        K::Not => i64::from(!truthy).to_string(),
        K::Int => match v {
            Value::Number(n) if n.is_i64() => n.to_string(),
            Value::Bool(b) => (if *b { "True" } else { "False" }).into(),
            Value::String(s) => s.clone(),
            v => v.to_string(),
        },
        K::Float | K::Aspect => format!("{:.6}", v.as_f64().unwrap_or(0.0)),
        K::Str => v.as_str().map_or_else(|| v.to_string(), str::to_string),
        K::Nodes => i64::from(v == "true").to_string(),
    }
}

/// POST /api/ini/export
pub fn export(req: &Request) -> Result<Value> {
    let b = body(req)?;
    if !b.is_object() {
        return Err(Error::Invalid("the body: an object".into()));
    }
    let s = Settings::from_request(b.get("settings"))?;
    let path = std::path::Path::new(&crate::paths::get().data).join("default_settings.ini");
    let bytes = std::fs::read(&path).map_err(|e| Error::Internal(format!("{}: {e}", path.display())))?;
    // read as latin-1: each byte one character
    let text: String = bytes.iter().map(|&c| c as char).collect();
    let mut out: Vec<String> = Vec::new();
    for ln in py::splitlines(&text) {
        let parts = line_parts(ln);
        let line = match parts {
            Some((k, _)) if KEYS.iter().any(|x| x.0 == k) => {
                let &(_, opt, kind) = KEYS.iter().find(|x| x.0 == k).expect("a key");
                format!("{k}={}", show(kind, s.get(opt)))
            }
            Some((k, v)) if PER_DASA.iter().any(|x| x.0 == k) => {
                let &(_, opt, kind) = PER_DASA.iter().find(|x| x.0 == k).expect("a key");
                let first = py::split(v).next().ok_or_else(|| Error::Internal("IndexError: list index out of range".into()))?;
                format!("{k}={first} {}", show(kind, s.get(opt)))
            }
            Some(("UserSelectedAyanamsa", _)) => {
                let key = s.str("ayanamsa");
                let i = crate::ephemeris::AYANAMSAS.iter().position(|a| a.key == key).ok_or_else(|| Error::Internal("ValueError: not in list".into()))?;
                format!("UserSelectedAyanamsa={}", AYANAMSA_CODES[i])
            }
            _ => ln.to_string(),
        };
        out.push(line);
    }
    Ok(json!({"content": out.join("\n") + "\n"}))
}
