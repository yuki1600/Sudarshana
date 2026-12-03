//! The Rodden library (server/rodden.py; databases/rodden.db, built by databases/build_rodden_db.py): GET /api/rodden,
//! every AA- and A-rated public chart as [id, name, rating, year, month, day, hour, place], made the first time Open chart
//! asks and kept; GET /api/rodden/{id}, one chart as a .vs file's text under its name. Empty until the database is built.

use std::path::Path;
use std::sync::OnceLock;

use rusqlite::types::Value as Sql;
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};

use super::Request;
use crate::error::{Error, Result};
use crate::places::{json_of, uri};

/// The rows of a query, or none when the database isn't there (rodden._query).
fn query(sql: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<Vec<Sql>>> {
    let path = Path::new(&crate::paths::get().databases).join("rodden.db");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let err = |e: rusqlite::Error| Error::Internal(format!("sqlite3: {e}"));
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let c = Connection::open_with_flags(format!("{}?immutable=1", uri(&path)), flags).map_err(err)?;
    let mut st = c.prepare(sql).map_err(err)?;
    let n = st.column_count();
    let rows = st.query_map(args, |r| (0..n).map(|i| r.get::<_, Sql>(i)).collect::<rusqlite::Result<Vec<Sql>>>()).map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

/// GET /api/rodden: every chart of the library, by id.
pub fn listing(_req: &Request) -> Result<Value> {
    static LIST: OnceLock<Value> = OnceLock::new();
    if let Some(v) = LIST.get() {
        return Ok(v.clone());
    }
    let rows = query("SELECT id, name, rating, year, month, day, hour, place FROM charts ORDER BY id", &[])?;
    let v = Value::Array(rows.into_iter().map(|r| Value::Array(r.into_iter().map(json_of).collect())).collect());
    Ok(LIST.get_or_init(|| v).clone())
}

/// GET /api/rodden/{id}: a chart of the library as a .vs file's text, under its name; an id written in a way of
/// pydantic's own is left to the Python.
pub fn chart(req: &Request) -> Result<Value> {
    let seg = req.path.rsplit('/').next().unwrap_or("");
    if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::NotPorted("an id written another way"));
    }
    // past SQLite's integers: a 422, not an overflow
    let id: i64 = seg.parse().map_err(|_| Error::Invalid("id: less than 2**63".into()))?;
    let rows = query("SELECT name, content FROM charts WHERE id = ?", &[&id])?;
    let Some(r) = rows.into_iter().next() else { return Err(Error::Http(404, "no such Rodden chart".into())) };
    let mut r = r.into_iter();
    Ok(json!({"name": json_of(r.next().unwrap_or(Sql::Null)), "content": json_of(r.next().unwrap_or(Sql::Null))}))
}
