//! The desktop app's account: one local profile instead of a sign-in, its data in files in the app's data folder.
//!
//! It answers the UI's /api/auth/* requests as the web server answers them for a signed-in account (webos/server/auth.py),
//! so the UI runs unchanged: `kept.ts` keeps the screen in state.json through /api/auth/state, the Open chart dialog's
//! saved charts are .vs files in charts/, the Predictions tab's facts are in facts.json. What needs other people or the
//! internet (sharing, feedback, other accounts) says it needs the web app. `local: true` in /api/auth/me tells the UI
//! it is here.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

/// At most this many saved charts and fact sets, and this much kept state, as the web server allows an account.
const MOST: usize = 10_000;
const KEPT_MOST: usize = 8 * 1024 * 1024;

pub struct Local {
    dir: PathBuf,
    /// one writer at a time: the UI sends its requests in parallel
    lock: Mutex<()>,
}

pub type Answer = (u16, String);

fn ok(v: Value) -> Option<Answer> {
    Some((200, v.to_string()))
}

fn fail(status: u16, detail: &str) -> Option<Answer> {
    Some((status, json!({ "detail": detail }).to_string()))
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// A query string's value, decoded (`+` is a space, `%xx` a byte).
pub fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (decode(k) == key).then(|| decode(v))
    })
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(x) => {
                        out.push(x);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A chart's name as a file name: every character a file system could object to written as %xx.
fn file_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() || " -_.,()'&".contains(c) {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    // no hidden files: a leading dot is written %2E too
    if let Some(rest) = out.strip_prefix('.') {
        out = format!("%2E{rest}");
    }
    format!("{out}.vs")
}

fn chart_name(file: &str) -> Option<String> {
    // file_name writes every + as %2B, so a + here is never a space
    file.strip_suffix(".vs").filter(|s| !s.is_empty()).map(|stem| decode(&stem.replace('+', "%2B")))
}

/// Write a file whole or not at all: to a temporary name, then renamed over the old.
fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

fn read_json(path: &Path) -> Value {
    fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

/// What the Open chart list shows of a saved .vs file (auth.py `_summary`): the birth moment and place; nothing for a file
/// it can't read.
fn summary(content: &str) -> Map<String, Value> {
    let Ok(d) = serde_json::from_str::<Value>(content) else { return Map::new() };
    let (b, m) = (&d["birth"], &d["meta"]);
    if !(b["year"].is_number() && b["month"].is_number() && b["day"].is_number()) {
        return Map::new();
    }
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let notes = d["notes"].as_str().unwrap_or("").trim().to_string();
    let place = if !s(&m["city"]).is_empty() { s(&m["city"]) } else { s(&b["place"]) };
    let category = match &d["category"] {
        Value::Null => String::new(),
        Value::String(c) => c.clone(),
        other => other.to_string(),
    };
    let v = json!({
        "year": b["year"], "month": b["month"], "day": b["day"], "hour": b["hour_local"], "tz": b["tz_east_hours"],
        "place": place, "state": s(&m["state"]), "country": s(&m["country"]), "notes": !notes.is_empty(),
        "lat": b["latitude"], "lon": b["longitude_east"], "city": s(&m["city"]), "dst": m["dst"].as_bool().unwrap_or(false),
        "gender": if m["gender"].is_null() { json!(0) } else { m["gender"].clone() }, "noteText": notes, "category": category,
    });
    v.as_object().cloned().unwrap_or_default()
}

impl Local {
    /// The store in `dir` (made if missing).
    pub fn new(dir: PathBuf) -> Local {
        let _ = fs::create_dir_all(dir.join("charts"));
        Local { dir, lock: Mutex::new(()) }
    }

    fn profile(&self) -> Map<String, Value> {
        read_json(&self.dir.join("profile.json")).as_object().cloned().unwrap_or_default()
    }

    fn save_profile(&self, p: &Map<String, Value>) -> std::io::Result<()> {
        write_atomic(&self.dir.join("profile.json"), &Value::Object(p.clone()).to_string())
    }

    /// The local profile as the web server describes an account (auth.py `_account`).
    fn account(&self) -> Value {
        let p = self.profile();
        let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        // admin as the owner's web account is (the Windows layout, the Praajna colours) in a development build, which only
        // the owner runs, from the repo; a distributed release build is a regular account, as on the web
        json!({"name": s("name"), "email": "", "username": s("username"), "home": p.get("home").cloned().unwrap_or(Value::Null),
               "hasPassword": false, "termsAccepted": true, "admin": cfg!(debug_assertions),
               "avatar": p.get("avatar").cloned().unwrap_or(Value::Null),
               "themes": p.get("themes").cloned().unwrap_or_else(|| json!([])), "local": true})
    }

    fn set_profile(&self, key: &str, v: Value) -> Option<Answer> {
        let mut p = self.profile();
        p.insert(key.into(), v);
        match self.save_profile(&p) {
            Ok(()) => ok(self.account()),
            Err(e) => fail(500, &format!("Could not save: {e}")),
        }
    }

    fn charts_dir(&self) -> PathBuf {
        self.dir.join("charts")
    }

    fn chart_path(&self, name: &str) -> PathBuf {
        self.charts_dir().join(file_name(name))
    }

    fn list_charts(&self) -> Value {
        let mut rows: Vec<(i64, Value)> = Vec::new();
        for e in fs::read_dir(self.charts_dir()).into_iter().flatten().flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            let Some(name) = chart_name(&file) else { continue };
            let updated = e.metadata().and_then(|m| m.modified()).ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            let mut row = Map::new();
            row.insert("name".into(), json!(name));
            row.insert("updated".into(), json!(updated));
            row.extend(summary(&fs::read_to_string(e.path()).unwrap_or_default()));
            rows.push((updated, Value::Object(row)));
        }
        rows.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
        Value::Array(rows.into_iter().map(|r| r.1).collect())
    }

    /// Seed the charts folder once, as the web server gives a new account the sample charts.
    pub fn seed_charts(&self, charts: &[(String, String)]) {
        let marker = self.dir.join(".seeded");
        if marker.exists() {
            return;
        }
        for (name, content) in charts {
            let path = self.chart_path(name);
            if !path.exists() {
                let _ = write_atomic(&path, content);
            }
        }
        let _ = fs::write(marker, b"");
    }

    /// Answer an /api/auth/* request, or None for a path it doesn't know.
    pub fn handle(&self, method: &str, path: &str, query: &str, body: &[u8]) -> Option<Answer> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let body: Value = if body.is_empty() { Value::Null } else { serde_json::from_slice(body).unwrap_or(Value::Null) };
        let sub = path.strip_prefix("/api/auth")?;
        match (method, sub) {
            ("GET", "/me") => ok(self.account()),
            ("GET", "/owner-login") => ok(Value::Null),
            ("POST", "/logout") | ("POST", "/logout-all") => ok(json!({})),
            ("POST", "/login") | ("POST", "/signup") | ("PUT", "/password") | ("DELETE", "/account") => {
                fail(409, "The desktop app has one local profile and no sign-in.")
            }
            ("PUT", "/home") => {
                let home = body.get("home").cloned().unwrap_or(Value::Null);
                if home.to_string().len() > 4000 {
                    return fail(422, "That place has too much attached to it.");
                }
                let mut p = self.profile();
                p.insert("home".into(), home.clone());
                match self.save_profile(&p) {
                    Ok(()) => ok(json!({ "home": home })),
                    Err(e) => fail(500, &format!("Could not save: {e}")),
                }
            }
            ("PUT", "/avatar") => {
                let a = body.get("avatar").cloned().unwrap_or(Value::Null);
                let fine = match &a {
                    Value::Null => true,
                    Value::String(s) => {
                        s.len() <= 200_000
                            && ["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,"].iter().any(|p| {
                                s.strip_prefix(p).is_some_and(|b| !b.is_empty() && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)))
                            })
                    }
                    _ => false,
                };
                if !fine {
                    return fail(422, "Use a PNG, JPEG or WebP picture.");
                }
                self.set_profile("avatar", a)
            }
            ("PUT", "/themes") => {
                let themes = body.get("themes").cloned().unwrap_or_else(|| json!([]));
                if !themes.is_array() || themes.as_array().map_or(0, Vec::len) > 50 || themes.to_string().len() > 500_000 {
                    return fail(422, "Too much to keep in themes.");
                }
                self.set_profile("themes", themes)
            }
            ("PUT", "/account") => {
                let name = body["name"].as_str().unwrap_or("").trim().to_string();
                let username = body["username"].as_str().unwrap_or("").trim().to_string();
                if name.chars().count() > 80 || username.chars().count() > 30 {
                    return fail(422, "That name is too long.");
                }
                let mut p = self.profile();
                p.insert("name".into(), json!(name));
                p.insert("username".into(), json!(username));
                match self.save_profile(&p) {
                    Ok(()) => ok(self.account()),
                    Err(e) => fail(500, &format!("Could not save: {e}")),
                }
            }
            ("GET", "/state") => {
                let data = read_json(&self.dir.join("state.json"));
                ok(json!({"user": 1, "data": if data.is_object() { data } else { json!({}) }}))
            }
            ("PUT", "/state") => {
                let Some(changes) = body.get("changes").and_then(Value::as_object) else { return fail(422, "changes: an object") };
                if changes.keys().any(|k| k.is_empty() || k.len() > 200) {
                    return fail(422, "A key is empty or too long.");
                }
                let mut data = read_json(&self.dir.join("state.json")).as_object().cloned().unwrap_or_default();
                for (k, v) in changes {
                    match v {
                        Value::Null => {
                            data.remove(k);
                        }
                        Value::String(_) => {
                            data.insert(k.clone(), v.clone());
                        }
                        _ => return fail(422, "A value must be text."),
                    }
                }
                let size: usize = data.iter().map(|(k, v)| k.len() + v.as_str().map_or(0, str::len)).sum();
                if size > KEPT_MOST || data.len() > MOST {
                    return fail(422, "That is more than one account can keep.");
                }
                match write_atomic(&self.dir.join("state.json"), &Value::Object(data).to_string()) {
                    Ok(()) => ok(json!({})),
                    Err(e) => fail(500, &format!("Could not save: {e}")),
                }
            }
            ("GET", "/facts") => {
                let key = query_value(query, "key").unwrap_or_default();
                let all = read_json(&self.dir.join("facts.json"));
                ok(json!({ "data": all.get(&key).cloned().unwrap_or(Value::Null) }))
            }
            ("PUT", "/facts") => {
                let key = body["key"].as_str().unwrap_or("").to_string();
                let data = body.get("data").cloned().unwrap_or(Value::Null);
                if key.is_empty() || key.len() > 300 || !data.is_object() {
                    return fail(422, "facts: a key and an object");
                }
                if data.to_string().len() > 65_536 {
                    return fail(422, "Too much to keep for one chart.");
                }
                let mut all = read_json(&self.dir.join("facts.json")).as_object().cloned().unwrap_or_default();
                if !all.contains_key(&key) && all.len() >= MOST {
                    return fail(422, "That is more than one account can keep.");
                }
                all.insert(key, data.clone());
                match write_atomic(&self.dir.join("facts.json"), &Value::Object(all).to_string()) {
                    Ok(()) => ok(json!({ "data": data })),
                    Err(e) => fail(500, &format!("Could not save: {e}")),
                }
            }
            ("GET", "/charts") => ok(self.list_charts()),
            ("GET", "/chart") => {
                let name = query_value(query, "name").unwrap_or_default();
                match fs::read_to_string(self.chart_path(&name)) {
                    Ok(content) => ok(json!({"name": name, "content": content})),
                    Err(_) => fail(404, "No chart of that name is saved."),
                }
            }
            ("PUT", "/chart") => {
                let name = body["name"].as_str().unwrap_or("").to_string();
                let content = body["content"].as_str().unwrap_or("").to_string();
                if name.is_empty() || name.chars().count() > 200 || content.is_empty() || content.len() > 200_000 {
                    return fail(422, "A chart needs a name and its file.");
                }
                let path = self.chart_path(&name);
                if !path.exists() && fs::read_dir(self.charts_dir()).map_or(0, |d| d.count()) >= MOST {
                    return fail(422, "That is more than one account can keep.");
                }
                // a chart saved again from the app has no category in its file: it keeps the one it was saved under
                let content = match (fs::read_to_string(&path).ok().and_then(|o| serde_json::from_str::<Value>(&o).ok()),
                                     serde_json::from_str::<Value>(&content).ok()) {
                    (Some(old), Some(Value::Object(mut new))) if old["category"].is_string() && !new.contains_key("category") => {
                        new.insert("category".into(), old["category"].clone());
                        serde_json::to_string_pretty(&Value::Object(new)).unwrap_or(content) + "\n"
                    }
                    _ => content,
                };
                match write_atomic(&path, &content) {
                    Ok(()) => ok(json!({ "name": name })),
                    Err(e) => fail(500, &format!("Could not save: {e}")),
                }
            }
            ("POST", "/chart/rename") => {
                let (old, new) = (body["old"].as_str().unwrap_or(""), body["new"].as_str().unwrap_or(""));
                if old.is_empty() || new.is_empty() || new.chars().count() > 200 {
                    return fail(422, "A chart needs a name.");
                }
                let (from, to) = (self.chart_path(old), self.chart_path(new));
                let Ok(content) = fs::read_to_string(&from) else { return fail(404, "No chart of that name is saved.") };
                if new != old && to.exists() {
                    return fail(409, &format!("A chart called \"{new}\" is already saved."));
                }
                // the name inside the .vs file follows, so an export carries the new one
                let content = match serde_json::from_str::<Value>(&content) {
                    Ok(Value::Object(mut d)) => {
                        d.insert("name".into(), json!(new));
                        serde_json::to_string_pretty(&Value::Object(d)).unwrap_or(content)
                    }
                    _ => content,
                };
                if write_atomic(&to, &content).is_err() {
                    return fail(500, "Could not save.");
                }
                if from != to {
                    let _ = fs::remove_file(&from);
                }
                ok(json!({ "name": new }))
            }
            ("DELETE", "/chart") => {
                let name = query_value(query, "name").unwrap_or_default();
                let _ = fs::remove_file(self.chart_path(&name));
                ok(json!({ "name": name }))
            }
            // other people: on the web app only
            ("GET", "/shared") | ("GET", "/users") => ok(json!([])),
            ("POST", "/chart/share") => fail(409, "Sharing a chart needs the web app."),
            ("POST", "/feedback") => fail(409, "Sending feedback needs the web app."),
            ("GET", "/feedback") | ("GET", "/accounts") => ok(json!([])),
            _ if sub.starts_with("/shared/") || sub.starts_with("/feedback/") || sub.starts_with("/accounts/") => fail(404, "Not on the desktop app."),
            _ if sub.starts_with("/oauth/") => fail(404, "The desktop app has no sign-in."),
            _ => None,
        }
    }

    /// Every saved chart, fact set and the kept screen in one JSON document, for moving them to another computer.
    pub fn export_all(&self) -> Value {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut charts = BTreeMap::new();
        for e in fs::read_dir(self.charts_dir()).into_iter().flatten().flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            if let (Some(name), Ok(content)) = (chart_name(&file), fs::read_to_string(e.path())) {
                charts.insert(name, content);
            }
        }
        json!({"format": "sudarshana-desktop-export", "version": 1, "profile": Value::Object(self.profile()), "charts": charts,
               "facts": read_json(&self.dir.join("facts.json")), "state": read_json(&self.dir.join("state.json")), "exported": now()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Local {
        let dir = std::env::temp_dir().join(format!("sudarshana-local-test-{}-{}", std::process::id(), now()));
        let _ = fs::remove_dir_all(&dir);
        Local::new(dir)
    }

    fn call(l: &Local, method: &str, path: &str, query: &str, body: Value) -> (u16, Value) {
        let b = if body.is_null() { Vec::new() } else { body.to_string().into_bytes() };
        let (s, out) = l.handle(method, path, query, &b).expect("answered");
        (s, serde_json::from_str(&out).unwrap())
    }

    #[test]
    fn the_local_account() {
        let l = store();
        let (s, me) = call(&l, "GET", "/api/auth/me", "", Value::Null);
        assert_eq!(s, 200);
        assert_eq!(me["local"], json!(true));
        assert_eq!(me["admin"], json!(cfg!(debug_assertions)));
        call(&l, "PUT", "/api/auth/account", "", json!({"name": "Ravi", "username": "ravi"}));
        assert_eq!(call(&l, "GET", "/api/auth/me", "", Value::Null).1["name"], json!("Ravi"));
        assert_eq!(call(&l, "PUT", "/api/auth/avatar", "", json!({"avatar": "data:image/svg+xml;base64,PHN2Zz4="})).0, 422);
    }

    #[test]
    fn kept_state_round_trips() {
        let l = store();
        assert_eq!(call(&l, "GET", "/api/auth/state", "", Value::Null).1, json!({"user": 1, "data": {}}));
        call(&l, "PUT", "/api/auth/state", "", json!({"changes": {"a": "1", "b": "2"}, "user": 1}));
        call(&l, "PUT", "/api/auth/state", "", json!({"changes": {"a": null}, "user": 1}));
        assert_eq!(call(&l, "GET", "/api/auth/state", "", Value::Null).1["data"], json!({"b": "2"}));
    }

    #[test]
    fn charts_are_files() {
        let l = store();
        let vs = json!({"name": "A/B: x?", "birth": {"year": 1990, "month": 5, "day": 17, "hour_local": 14.5}, "category": "Family"}).to_string();
        assert_eq!(call(&l, "PUT", "/api/auth/chart", "", json!({"name": "A/B: x?", "content": vs})).0, 200);
        let list = call(&l, "GET", "/api/auth/charts", "", Value::Null).1;
        assert_eq!(list[0]["name"], json!("A/B: x?"));
        assert_eq!(list[0]["year"], json!(1990));
        // saved again without a category: it keeps its own
        let again = json!({"name": "A/B: x?", "birth": {"year": 1991, "month": 5, "day": 17}}).to_string();
        call(&l, "PUT", "/api/auth/chart", "", json!({"name": "A/B: x?", "content": again}));
        let got = call(&l, "GET", "/api/auth/chart", "name=A%2FB%3A+x%3F", Value::Null).1;
        assert!(got["content"].as_str().unwrap().contains("Family"));
        assert_eq!(call(&l, "POST", "/api/auth/chart/rename", "", json!({"old": "A/B: x?", "new": "C"})).0, 200);
        assert_eq!(call(&l, "GET", "/api/auth/chart", "name=A%2FB%3A+x%3F", Value::Null).0, 404);
        call(&l, "DELETE", "/api/auth/chart", "name=C", Value::Null);
        assert_eq!(call(&l, "GET", "/api/auth/charts", "", Value::Null).1, json!([]));
    }

    #[test]
    fn names_survive_the_file_system() {
        for n in ["Mahatma Gandhi", ".hidden", "a+b", "x/y\\z:*?\"<>|", "नमस्ते", "100%"] {
            assert_eq!(chart_name(&file_name(n)).as_deref(), Some(n), "{n}");
        }
    }
}
