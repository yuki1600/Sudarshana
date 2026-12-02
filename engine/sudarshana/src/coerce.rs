//! A request's values as pydantic takes them in lax mode (what FastAPI validates with), so the engine accepts and refuses
//! the same bodies as the Python routes: an int may come as 1990.0, true or "1990"; a float as a numeric string or a
//! bool; a bool as 0, 1 or a word ("true", "off" ...); a string only as a string.

use serde_json::Value;

/// A whole number: an int, an integral float, a bool (true is 1), or a string of one.
pub fn int(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|x| x.fract() == 0.0 && x.abs() < 9.0e18).map(|x| x as i64)),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::String(s) => {
            let t = s.trim();
            t.parse::<i64>().ok().or_else(|| t.parse::<f64>().ok().filter(|x| x.fract() == 0.0 && x.abs() < 9.0e18).map(|x| x as i64))
        }
        _ => None,
    }
}

/// A finite number: a number, a bool, or a numeric string.
pub fn float(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}

/// A bool: a bool, 0 or 1, or one of pydantic's words.
pub fn boolean(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => match n.as_f64() {
            Some(x) if x == 0.0 => Some(false),
            Some(x) if x == 1.0 => Some(true),
            _ => None,
        },
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "f" | "false" | "n" | "no" => Some(false),
            "1" | "on" | "t" | "true" | "y" | "yes" => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// A string, never anything else turned into one.
pub fn string(v: &Value) -> Option<&str> {
    v.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_pydantic() {
        assert_eq!(int(&json!(1990.0)), Some(1990));
        assert_eq!(int(&json!(true)), Some(1));
        assert_eq!(int(&json!("1990")), Some(1990));
        assert_eq!(int(&json!(1990.5)), None);
        assert_eq!(float(&json!("14.5")), Some(14.5));
        assert_eq!(float(&json!(true)), Some(1.0));
        assert_eq!(boolean(&json!(1)), Some(true));
        assert_eq!(boolean(&json!("true")), Some(true));
        assert_eq!(boolean(&json!(2)), None);
        assert_eq!(string(&json!(5)), None);
        assert_eq!(float(&Value::Null), None);
    }
}
