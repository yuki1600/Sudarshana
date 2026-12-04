//! A request's settings: Preferences > Related to Calculations, validated against the one table both engines read,
//! data/settings_schema.json (server/settings.py writes it from its OPTIONS; server/tests/test_engine.py checks it is
//! current). An option left out takes its default; one the table doesn't name is ignored, as the Python's model does.

use std::sync::{OnceLock, RwLock};

use serde_json::{Map, Value};

use crate::ephemeris::{Config, Engine, Nodes};
use crate::error::{Error, Result};

/// The Settings screen's groups and options, as /api/settings/schema serves them (embedded: one binary, no file to edit).
pub const SCHEMA_JSON: &str = include_str!("../../../webos/data/settings_schema.json");

#[derive(Debug)]
enum Type {
    Bool,
    Number,
    Text,
    Choice(Vec<Value>),
}

#[derive(Debug)]
struct Opt {
    key: String,
    ty: Type,
    default: Value,
    ge: Option<f64>,
    gt: Option<f64>,
    le: Option<f64>,
    lt: Option<f64>,
    max_length: Option<usize>,
    word_pattern: bool,
}

fn options() -> &'static Vec<Opt> {
    static OPTS: OnceLock<Vec<Opt>> = OnceLock::new();
    OPTS.get_or_init(|| {
        let groups: Value = serde_json::from_str(SCHEMA_JSON).expect("data/settings_schema.json is JSON");
        let mut out = Vec::new();
        for g in groups.as_array().into_iter().flatten() {
            for o in g["options"].as_array().into_iter().flatten() {
                let ty = match o["kind"].as_str() {
                    Some("choice") => Type::Choice(o["choices"].as_array().into_iter().flatten().map(|c| c["value"].clone()).collect()),
                    Some("bool") => Type::Bool,
                    Some("number") => Type::Number,
                    _ => Type::Text,
                };
                out.push(Opt {
                    key: o["key"].as_str().unwrap_or_default().to_string(),
                    ty,
                    default: o["default"].clone(),
                    ge: o["ge"].as_f64(),
                    gt: o["gt"].as_f64(),
                    le: o["le"].as_f64(),
                    lt: o["lt"].as_f64(),
                    max_length: o["max_length"].as_u64().map(|n| n as usize),
                    word_pattern: o["pattern"].as_str() == Some("^[,\\w ]+$"),
                });
            }
        }
        out
    })
}

/// Defaults that replace the table's, for a server whose own defaults differ (the web server's tests pin theirs:
/// server/tests/__init__.py); none in the app.
static DEFAULTS: RwLock<Option<Map<String, Value>>> = RwLock::new(None);

/// Take these options' defaults instead of the table's (the web server passes its own at start-up: server/engine.py).
pub fn set_defaults(given: &Map<String, Value>) -> Result<()> {
    let mut checked = Map::new();
    for o in options() {
        if let Some(v) = given.get(&o.key) {
            if *v != o.default {
                checked.insert(o.key.clone(), check(o, v)?);
            }
        }
    }
    *DEFAULTS.write().unwrap_or_else(|e| e.into_inner()) = if checked.is_empty() { None } else { Some(checked) };
    Ok(())
}

/// An option's choices (None for one without: a switch, a number or a text) and its default in force, by its key.
pub fn option_of(key: &str) -> Option<(Option<Vec<Value>>, Value)> {
    let o = options().iter().find(|o| o.key == key)?;
    let choices = match &o.ty {
        Type::Choice(c) => Some(c.clone()),
        _ => None,
    };
    Some((choices, default_of(o)))
}

fn default_of(o: &Opt) -> Value {
    let d = DEFAULTS.read().unwrap_or_else(|e| e.into_inner());
    d.as_ref().and_then(|m| m.get(&o.key)).cloned().unwrap_or_else(|| o.default.clone())
}

/// The schema as /api/settings/schema serves it: the table, with the defaults in force.
pub fn schema() -> Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    let base = SCHEMA.get_or_init(|| serde_json::from_str(SCHEMA_JSON).expect("data/settings_schema.json is JSON"));
    let d = DEFAULTS.read().unwrap_or_else(|e| e.into_inner());
    let Some(over) = d.as_ref() else { return base.clone() };
    let mut out = base.clone();
    for g in out.as_array_mut().into_iter().flatten() {
        for o in g["options"].as_array_mut().into_iter().flatten() {
            if let Some(v) = o["key"].as_str().and_then(|k| over.get(k)) {
                o["default"] = v.clone();
            }
        }
    }
    out
}

fn invalid(key: &str, why: &str) -> Error {
    Error::Invalid(format!("settings.{key}: {why}"))
}

/// A choice as pydantic matches a Literal: a string exactly; a number or a bool by value (3.0 is 3, True is 1); never
/// a string for a number. The choice's own value is kept, so the options' types are the table's.
fn pick_choice(v: &Value, choices: &[Value]) -> Option<Value> {
    let num = |x: &Value| match x {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    };
    choices.iter().find(|c| match (c, v) {
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Bool(_), Value::Number(_)) | (Value::Number(_), Value::Bool(_)) | (Value::Number(_), Value::Number(_)) => {
            num(c) == num(v)
        }
        _ => false,
    }).cloned()
}

fn check(o: &Opt, v: &Value) -> Result<Value> {
    match &o.ty {
        Type::Choice(choices) => pick_choice(v, choices).ok_or_else(|| invalid(&o.key, "not one of its choices")),
        Type::Bool => crate::coerce::boolean(v).map(Value::Bool).ok_or_else(|| invalid(&o.key, "a boolean")),
        Type::Number => {
            let x = crate::coerce::float(v).ok_or_else(|| invalid(&o.key, "a number"))?;
            let bad = o.ge.is_some_and(|l| x < l) || o.gt.is_some_and(|l| x <= l) || o.le.is_some_and(|l| x > l)
                || o.lt.is_some_and(|l| x >= l);
            if bad {
                return Err(invalid(&o.key, "out of its range"));
            }
            Ok(serde_json::json!(x))
        }
        Type::Text => {
            let s = v.as_str().ok_or_else(|| invalid(&o.key, "a string"))?;
            if o.max_length.is_some_and(|n| s.chars().count() > n) {
                return Err(invalid(&o.key, "too long"));
            }
            // ^[,\w ]+$
            if o.word_pattern && (s.is_empty() || !s.chars().all(|c| c == ',' || c == ' ' || c == '_' || c.is_alphanumeric())) {
                return Err(invalid(&o.key, "letters, digits, commas and spaces only"));
            }
            Ok(v.clone())
        }
    }
}

/// Every option's value (validated, defaults filled in) and the dasas' own (`per_dasa`).
#[derive(Debug, Clone)]
pub struct Settings {
    values: Map<String, Value>,
    pub per_dasa: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { values: options().iter().map(|o| (o.key.clone(), default_of(o))).collect(), per_dasa: Map::new() }
    }
}

impl Settings {
    /// The request's `settings` (absent or null: the defaults).
    pub fn from_request(v: Option<&Value>) -> Result<Settings> {
        let mut s = Settings::default();
        let given = match v {
            None | Some(Value::Null) => return Ok(s),
            Some(Value::Object(m)) => m,
            Some(_) => return Err(Error::Invalid("settings: an object".into())),
        };
        for o in options() {
            if let Some(v) = given.get(&o.key) {
                s.values.insert(o.key.clone(), check(o, v)?);
            }
        }
        if let Some(p) = given.get("per_dasa") {
            let m = p.as_object().ok_or_else(|| invalid("per_dasa", "an object"))?;
            if m.values().any(|d| !d.is_object()) {
                return Err(invalid("per_dasa", "an object of objects"));
            }
            s.per_dasa = m.clone();
        }
        Ok(s)
    }

    /// The settings as one string, every option with its value (the given or the default) and the per-dasa options: a
    /// key for what a request's results are kept under, as the Python keys them by the settings' model_dump_json.
    pub fn canonical(&self) -> String {
        serde_json::json!([self.values, self.per_dasa]).to_string()
    }

    /// A setting with some options changed, as the Python's `SettingsIn(ayanamsa=..., ...)`.
    pub fn with(mut self, changes: &[(&str, Value)]) -> Result<Settings> {
        for (k, v) in changes {
            let o = options().iter().find(|o| o.key == *k).ok_or_else(|| invalid(k, "no such option"))?;
            self.values.insert(o.key.clone(), check(o, v)?);
        }
        Ok(self)
    }

    pub fn get(&self, key: &str) -> &Value {
        self.values.get(key).unwrap_or(&Value::Null)
    }

    pub fn bool(&self, key: &str) -> bool {
        self.get(key).as_bool().unwrap_or(false)
    }

    pub fn int(&self, key: &str) -> i64 {
        let v = self.get(key);
        v.as_i64().or_else(|| v.as_f64().map(|x| x as i64)).or_else(|| v.as_bool().map(i64::from)).unwrap_or(0)
    }

    pub fn float(&self, key: &str) -> f64 {
        self.get(key).as_f64().unwrap_or(0.0)
    }

    pub fn str(&self, key: &str) -> &str {
        self.get(key).as_str().unwrap_or("")
    }

    /// The options that change the chart itself (server/settings.py `config`). Surya Siddhanta keeps the chosen ayanamsa.
    pub fn config(&self) -> Config {
        let star = if self.str("ayanamsa") == "CUSTOM_STAR" { Some(self.str("custom_star").to_string()) } else { None };
        let kaala = self.int("kaala_rise");
        Config {
            ayanamsa: self.str("ayanamsa").to_string(),
            ayanamsa_offset_deg: self.float("ayanamsa_offset_deg"),
            custom_star: star,
            custom_star_longitude: self.float("custom_star_longitude"),
            custom_star_fixed_plane: self.bool("custom_star_fixed_plane"),
            nodes: if self.str("nodes") == "mean" { Nodes::Mean } else { Nodes::True },
            topocentric: self.bool("topocentric"),
            true_positions: self.bool("true_positions"),
            apparent_refraction: self.bool("apparent_refraction"),
            no_aberration: self.bool("no_aberration"),
            no_gravitational_deflection: self.bool("no_gravitational_deflection"),
            no_nutation: self.bool("no_nutation"),
            sunrise_definition: self.int("sunrise_definition"),
            upagraha_rise: [kaala, kaala, kaala, kaala, self.int("mandi_rise"), self.int("gulika_rise")],
            mandi_in_saturn_portion: self.bool("mandi_in_saturn_portion"),
            gulika_in_saturn_portion: self.bool("gulika_in_saturn_portion"),
            upagraha_day_definition: self.int("upagraha_day_definition"),
            vyatipata_method: self.int("vyatipata_method"),
            continuous_special_lagnas: self.bool("continuous_special_lagnas"),
            swisseph_202: self.bool("swisseph_202"),
            siddhanta: self.int("siddhanta"),
            sss_discs: self.int("sss_discs"),
            ephemeris: if self.str("ephemeris") == "xalen" { Engine::Xalen } else { Engine::Swiss },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_are_the_tables() {
        let s = Settings::default();
        assert_eq!(s.str("ayanamsa"), "PUSHYA_PAKSHA");
        assert_eq!(s.int("house_type"), 3);
        assert!(s.bool("swisseph_202"));
        let c = s.config();
        assert_eq!(c.nodes, Nodes::True);
        assert_eq!(c.custom_star, None);
    }

    #[test]
    fn coerces_as_pydantic() {
        let s = Settings::from_request(Some(&json!({"house_type": 3.0, "topocentric": 1, "ayanamsa_offset_deg": "1.5", "unknown": 5}))).unwrap();
        assert_eq!(s.get("house_type"), &json!(3));
        assert_eq!(s.get("topocentric"), &json!(true));
        assert_eq!(s.float("ayanamsa_offset_deg"), 1.5);
        for bad in [json!({"house_type": "3"}), json!({"topocentric": 2}), json!({"ayanamsa_offset_deg": 31}), json!({"custom_star": "ab-c"}),
                    json!({"nodes": "MEAN"}), json!({"per_dasa": []}), json!({"per_dasa": {"a": 1}}), json!({"house_type": null})] {
            assert!(Settings::from_request(Some(&bad)).is_err(), "{bad}");
        }
    }
}
