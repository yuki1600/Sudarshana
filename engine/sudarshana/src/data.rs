//! The app's small data tables (webos/data), embedded: the string tables of the Key Info and Core Info texts, and the
//! points' names. One binary, nothing to edit beside it.

use std::sync::OnceLock;

use serde_json::Value;

const STRING_TABLES: &str = include_str!("../../../webos/data/string_tables.json");
const POINT_NAMES: &str = include_str!("../../../webos/data/point_names.csv");

/// data/string_tables.json, by table name.
pub fn string_tables() -> &'static Value {
    static T: OnceLock<Value> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(STRING_TABLES).expect("data/string_tables.json is JSON"))
}

/// One entry of a string table.
pub fn string(table: &str, i: usize) -> &'static str {
    string_tables()[table][i].as_str().unwrap_or("")
}

/// data/point_names.csv's "english_2" column (the points' two-letter names: As, Su ...).
pub fn point_abbr() -> &'static Vec<String> {
    static A: OnceLock<Vec<String>> = OnceLock::new();
    A.get_or_init(|| {
        let mut lines = POINT_NAMES.lines();
        let head: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
        let col = head.iter().position(|h| h.trim() == "english_2").unwrap_or(2);
        lines.map(|l| l.split(',').nth(col).unwrap_or("").to_string()).collect()
    })
}
