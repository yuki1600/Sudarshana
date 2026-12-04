//! The `/api` the UI calls, answered by the engine: the same routes, bodies and answers as the web server's Python
//! (webos/server/app), so the UI can't tell which answered. The web server sends every request for a route here first
//! (server/app/engine_routes.py) and the desktop app sends all of them (desktop/src-tauri).
//!
//! [`handle`] gives `None` for a route the engine doesn't serve yet, or a request it can't answer yet (a setting whose
//! calculation isn't ported): the web server's Python answers those, and the desktop app says they need the web app.

use std::panic::{catch_unwind, AssertUnwindSafe};

use serde_json::{json, Value};

use crate::error::{Error, Result};

mod aspect_table;
mod ask;
mod astrocarto;
pub mod av;
mod basics;
mod chakras;
mod compare;
mod chart;
mod dasa;
mod domains;
pub mod ctx;
mod festivals;
mod finance;
mod files;
mod houses;
mod ini;
mod insights;
mod jamakkol;
pub mod keyinfo;
mod laghu;
mod longevity;
mod lore;
mod modes;
mod mundane;
mod muhurta;
mod mundane_data;
mod panchanga;
mod pinda;
pub mod panel;
mod places;
mod reading;
mod remedies;
mod report;
mod rodden;
mod sky;
mod strengths;
mod tables;
mod tajaka;
mod transit;
pub mod timeline;
mod traditions;
mod windows;

pub use files::sample_charts;

/// A request as the UI sent it.
pub struct Request<'a> {
    pub method: &'a str,
    /// "/api/sky", percent-decoded (as an ASGI server gives it)
    pub path: &'a str,
    /// the query string, without its "?"
    pub query: &'a str,
    pub body: &'a [u8],
}

/// The answer: a status and a JSON body.
pub struct Response {
    pub status: u16,
    pub body: String,
}

type Handler = fn(&Request) -> Result<Value>;

struct Route {
    method: &'static str,
    path: &'static str,
    handler: Handler,
}

/// Every route the engine serves. A route is added here when its whole calculation is in the engine; the Python
/// route stays as the reference until the port's parity check passes (PLATFORM_PLAN.md section 8).
/// A path's `{}` stands for one segment, as FastAPI's `{name}`.
const ROUTES: &[Route] = &[
    Route { method: "GET", path: "/api/sky", handler: sky::sky },
    Route { method: "GET", path: "/api/settings/schema", handler: settings_schema },
    Route { method: "POST", path: "/api/jhd/parse", handler: files::parse },
    Route { method: "POST", path: "/api/jhd/export", handler: files::export },
    Route { method: "GET", path: "/api/samples", handler: files::samples },
    Route { method: "GET", path: "/api/samples/{}", handler: files::sample },
    Route { method: "POST", path: "/api/chart", handler: chart::chart },
    Route { method: "POST", path: "/api/panel", handler: panel::panel },
    Route { method: "POST", path: "/api/key_info", handler: keyinfo::key_info },
    Route { method: "POST", path: "/api/basics", handler: basics::basics },
    Route { method: "POST", path: "/api/amsa", handler: basics::amsa },
    Route { method: "POST", path: "/api/vargas", handler: basics::vargas },
    Route { method: "POST", path: "/api/houses", handler: houses::houses },
    Route { method: "POST", path: "/api/kp", handler: houses::kp },
    Route { method: "POST", path: "/api/table", handler: tables::table_view },
    Route { method: "GET", path: "/api/tables", handler: tables::listing },
    Route { method: "POST", path: "/api/jamakkol", handler: jamakkol::jamakkol },
    Route { method: "POST", path: "/api/chakras", handler: chakras::chakras },
    Route { method: "POST", path: "/api/chakras/special_point", handler: chakras::special_point },
    Route { method: "POST", path: "/api/seeds", handler: windows::seeds },
    Route { method: "POST", path: "/api/matching", handler: windows::matching },
    Route { method: "GET", path: "/api/matching/matrix", handler: windows::matching_matrix },
    Route { method: "POST", path: "/api/matching/detail", handler: windows::matching_detail },
    Route { method: "POST", path: "/api/matching/compare", handler: compare::matching_compare },
    Route { method: "POST", path: "/api/graha_insights", handler: insights::graha_insights },
    Route { method: "GET", path: "/api/lore/nakshatra/{}", handler: lore::nakshatra },
    Route { method: "GET", path: "/api/lore/graha/{}", handler: lore::graha },
    Route { method: "GET", path: "/api/lore/rashi/{}", handler: lore::rashi },
    Route { method: "GET", path: "/api/lore/bhava/{}", handler: lore::bhava },
    Route { method: "POST", path: "/api/lore/bhava_reading", handler: reading::bhava_reading_route },
    Route { method: "GET", path: "/api/remedies/topics", handler: remedies::topics },
    Route { method: "POST", path: "/api/remedies/chart", handler: remedies::chart_flags },
    Route { method: "GET", path: "/api/calculations/topics", handler: remedies::calculation_topics },
    Route { method: "GET", path: "/api/colors", handler: remedies::colors },
    Route { method: "GET", path: "/api/rodden", handler: rodden::listing },
    Route { method: "GET", path: "/api/rodden/{}", handler: rodden::chart },
    Route { method: "POST", path: "/api/ini/parse", handler: ini::parse },
    Route { method: "POST", path: "/api/ini/export", handler: ini::export },
    Route { method: "GET", path: "/api/mundane/summary", handler: mundane_data::summary },
    Route { method: "POST", path: "/api/mundane/patterns", handler: mundane_data::patterns },
    Route { method: "POST", path: "/api/traditions", handler: traditions::traditions },
    Route { method: "POST", path: "/api/ashtakavarga", handler: av::ashtakavarga },
    Route { method: "GET", path: "/api/countries", handler: places::countries },
    Route { method: "GET", path: "/api/states", handler: places::states },
    Route { method: "GET", path: "/api/places", handler: places::search },
    Route { method: "POST", path: "/api/zone", handler: places::zone },
    Route { method: "POST", path: "/api/timezone", handler: places::timezone },
    Route { method: "POST", path: "/api/step", handler: places::step },
    Route { method: "POST", path: "/api/strengths", handler: strengths::strengths },
    Route { method: "POST", path: "/api/bars", handler: strengths::bars },
    Route { method: "POST", path: "/api/aspect_table", handler: aspect_table::aspect_table },
    Route { method: "POST", path: "/api/yogas", handler: strengths::yogas },
    Route { method: "GET", path: "/api/yogas/list", handler: strengths::yoga_list },
    Route { method: "GET", path: "/api/dasas", handler: dasa::dasas },
    Route { method: "POST", path: "/api/dasa", handler: dasa::dasa },
    Route { method: "POST", path: "/api/dasa/best", handler: dasa::best },
    Route { method: "POST", path: "/api/dasa/locate", handler: dasa::locate },
    Route { method: "POST", path: "/api/dasa/entry_chart", handler: dasa::entry_chart },
    Route { method: "POST", path: "/api/dasa/transit_correlation", handler: dasa::transit_correlation },
    Route { method: "POST", path: "/api/dasa/sum_of_longitudes", handler: dasa::sum_of_longitudes },
    Route { method: "POST", path: "/api/modes/progression", handler: modes::progression },
    Route { method: "POST", path: "/api/modes/mundane", handler: mundane::mundane },
    Route { method: "POST", path: "/api/modes/angular_return", handler: mundane::angular_return },
    Route { method: "POST", path: "/api/modes/special_search", handler: mundane::special_search },
    Route { method: "GET", path: "/api/sahams", handler: mundane::sahams_list },
    Route { method: "POST", path: "/api/modes/transit", handler: mundane::transit },
    Route { method: "POST", path: "/api/modes/prasna", handler: mundane::prasna },
    Route { method: "POST", path: "/api/modes/nisheka", handler: mundane::nisheka },
    Route { method: "POST", path: "/api/modes/lifecycle", handler: mundane::lifecycle },
    Route { method: "POST", path: "/api/chart/move_lagna", handler: mundane::move_lagna },
    Route { method: "POST", path: "/api/chart/ask", handler: ask::chart_ask },
    Route { method: "POST", path: "/api/report", handler: report::report },
    Route { method: "POST", path: "/api/astrocartography", handler: astrocarto::astrocartography },
    Route { method: "POST", path: "/api/modes/tajaka", handler: tajaka::tajaka },
    Route { method: "POST", path: "/api/modes/tithi_pravesha", handler: tajaka::tithi_pravesha },
    Route { method: "POST", path: "/api/modes/tithi_pravesha/months", handler: tajaka::tithi_pravesha_months },
    Route { method: "POST", path: "/api/modes/pravesha", handler: tajaka::pravesha },
    Route { method: "POST", path: "/api/transit", handler: transit::transit },
    Route { method: "POST", path: "/api/transit/calendar", handler: transit::transit_calendar },
    Route { method: "POST", path: "/api/transit/correlation", handler: transit::correlation },
    Route { method: "POST", path: "/api/transit/domains", handler: domains::domains },
    Route { method: "POST", path: "/api/transit/domain", handler: domains::domain_table },
    Route { method: "POST", path: "/api/transit/ahead", handler: domains::domain_ahead },
    Route { method: "POST", path: "/api/laghu_parasari", handler: laghu::laghu_parasari },
    Route { method: "POST", path: "/api/pinda-transits", handler: pinda::pinda_transits },
    Route { method: "POST", path: "/api/finance/events", handler: finance::finance_events },
    Route { method: "POST", path: "/api/longevity", handler: longevity::longevity },
    Route { method: "POST", path: "/api/timeline", handler: timeline::timeline },
    Route { method: "GET", path: "/api/muhurta/events", handler: muhurta::events },
    Route { method: "POST", path: "/api/muhurta/day", handler: muhurta::muhurta_day },
    Route { method: "POST", path: "/api/muhurta/find", handler: muhurta::muhurta_find },
    Route { method: "POST", path: "/api/panchanga", handler: panchanga::panchanga },
    Route { method: "POST", path: "/api/panchanga/text", handler: panchanga::panchanga_text },
    Route { method: "GET", path: "/api/festivals/calendars", handler: festivals::calendars },
    Route { method: "POST", path: "/api/festivals", handler: festivals::festivals },
];

fn matches(pattern: &str, path: &str) -> bool {
    let (mut p, mut q) = (pattern.split('/'), path.split('/'));
    loop {
        match (p.next(), q.next()) {
            (None, None) => return true,
            (Some("{}"), Some(seg)) if !seg.is_empty() => {}
            (Some(a), Some(b)) if a == b => {}
            _ => return false,
        }
    }
}

/// A route whose answer the engine keeps whole as its JSON text: one made once and megabytes long, which a JSON value
/// would hold several times over and serialise again for every request.
struct TextRoute {
    method: &'static str,
    path: &'static str,
    handler: fn(&Request) -> Result<String>,
}

const TEXT_ROUTES: &[TextRoute] = &[TextRoute { method: "GET", path: "/api/mundane/data/{}", handler: mundane_data::data }];

fn find(method: &str, path: &str) -> Option<&'static Route> {
    ROUTES.iter().find(|r| r.method == method && matches(r.path, path))
}

fn find_text(method: &str, path: &str) -> Option<&'static TextRoute> {
    TEXT_ROUTES.iter().find(|r| r.method == method && matches(r.path, path))
}

/// Whether the engine serves this route at all (it may still decline a request to it).
pub fn serves(method: &str, path: &str) -> bool {
    find(method, path).is_some() || find_text(method, path).is_some()
}

/// The routes the engine serves, (method, path).
pub fn routes() -> Vec<(&'static str, &'static str)> {
    ROUTES.iter().map(|r| (r.method, r.path)).chain(TEXT_ROUTES.iter().map(|r| (r.method, r.path))).collect()
}

fn detail(status: u16, message: &str) -> Response {
    Response { status, body: json!({ "detail": message }).to_string() }
}

/// The day pages whose answer is the request's alone (no clock, no file that changes), kept whole for the next same
/// request, as many as the Python's lru_cache keeps (server/service.py `_timeline`, `_muhurta_day`, `_muhurta_find`,
/// `_panchanga`): a repeat visit is an answer at once, as it was from the Python.
const KEPT_ROUTES: &[(&str, usize)] = &[("/api/timeline", 32), ("/api/muhurta/day", 256), ("/api/muhurta/find", 64), ("/api/panchanga", 256)];

/// `make`'s answer, kept by the request's path, body and settings with their defaults (the key the Python's `_key`
/// gives), when it is a 200.
fn kept(req: &Request, keep: usize, make: impl FnOnce() -> Option<Response>) -> Option<Response> {
    let settings = serde_json::from_slice::<Value>(req.body).ok().and_then(|b| crate::settings::Settings::from_request(b.get("settings")).ok());
    let Some(settings) = settings else { return make() }; // a body that isn't valid is the handler's to answer
    let id = format!("{}\n{}\n{:?}", req.path, String::from_utf8_lossy(req.body), settings);
    type Kept = Vec<(String, std::sync::Arc<String>)>;
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Kept>> = std::sync::OnceLock::new();
    let all = KEPT.get_or_init(Default::default);
    let hit = {
        let mut k = all.lock().unwrap_or_else(|e| e.into_inner());
        k.iter().position(|(x, _)| *x == id).map(|i| {
            let e = k.remove(i);
            let body = e.1.clone();
            k.push(e);
            body
        })
    };
    if let Some(body) = hit {
        return Some(Response { status: 200, body: (*body).clone() });
    }
    let r = make()?;
    if r.status == 200 {
        let mut k = all.lock().unwrap_or_else(|e| e.into_inner());
        k.push((id, std::sync::Arc::new(r.body.clone())));
        // each route keeps its own count: past it, its least recently asked goes
        let route = format!("{}\n", req.path);
        if k.iter().filter(|(x, _)| x.starts_with(&route)).count() > keep {
            if let Some(i) = k.iter().position(|(x, _)| x.starts_with(&route)) {
                k.remove(i);
            }
        }
    }
    Some(r)
}

/// Answer a request, or `None` when the engine doesn't (yet). Errors come back as the Python's exception handlers
/// give them: 422 for a wrong request or a Swiss Ephemeris error, 503 for missing data, 500 for anything else; a
/// panic is caught and answered 500, never taking the server or the app down.
pub fn handle(req: &Request) -> Option<Response> {
    if let Some(route) = find(req.method, req.path) {
        let make = || answer(|| (route.handler)(req).map(|v| serde_json::to_string(&v).unwrap_or_else(|_| "null".into())));
        return match KEPT_ROUTES.iter().find(|(p, _)| *p == req.path) {
            Some(&(_, keep)) => kept(req, keep, make),
            None => make(),
        };
    }
    let route = find_text(req.method, req.path)?;
    answer(|| (route.handler)(req))
}

fn answer(make: impl FnOnce() -> Result<String>) -> Option<Response> {
    match catch_unwind(AssertUnwindSafe(make)) {
        Ok(Ok(body)) => Some(Response { status: 200, body }),
        Ok(Err(Error::NotPorted(_))) => None,
        Ok(Err(Error::Invalid(m))) => Some(detail(422, &m)),
        Ok(Err(e @ Error::Swe(_))) => Some(detail(422, &e.to_string())),
        Ok(Err(Error::Unavailable(m))) => Some(detail(503, &m)),
        Ok(Err(Error::Http(status, m))) => Some(detail(status, &m)),
        Ok(Err(Error::Value(_) | Error::Internal(_))) | Err(_) => Some(detail(500, "Internal Server Error")),
    }
}

/// Percent-decoding as urllib.parse.unquote does it: each ASCII run's %XX bytes read as UTF-8 (a bad sequence becomes
/// U+FFFD), other characters kept.
fn unquote(s: &str) -> String {
    let mut out = String::new();
    let mut run: Vec<u8> = Vec::new();
    let flush = |run: &mut Vec<u8>, out: &mut String| {
        let mut bytes = Vec::with_capacity(run.len());
        let mut i = 0;
        while i < run.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if run[i] == b'%' {
                if let (Some(Some(a)), Some(Some(b))) = (run.get(i + 1).map(|&c| hex(c)), run.get(i + 2).map(|&c| hex(c))) {
                    bytes.push((a * 16 + b) as u8);
                    i += 3;
                    continue;
                }
            }
            bytes.push(run[i]);
            i += 1;
        }
        out.push_str(&String::from_utf8_lossy(&bytes));
        run.clear();
    };
    for c in s.chars() {
        if c.is_ascii() {
            run.push(c as u8);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// A query parameter as Starlette reads the query string (urllib.parse.parse_qsl, blank values kept): '+' is a space,
/// a name given twice keeps its last value; `None` when it isn't there.
pub(crate) fn query(req: &Request, key: &str) -> Option<String> {
    let mut found = None;
    for pair in req.query.split('&').filter(|p| !p.is_empty()) {
        let (n, v) = pair.split_once('=').unwrap_or((pair, ""));
        if unquote(&n.replace('+', " ")) == key {
            found = Some(unquote(&v.replace('+', " ")));
        }
    }
    found
}

/// The request's JSON body.
pub(crate) fn body(req: &Request) -> Result<Value> {
    serde_json::from_slice(req.body).map_err(|e| Error::Invalid(format!("the body is not JSON: {e}")))
}

/// What `_found` does for a route: a ValueError (a search or a date out of range) is the form's to show, 422.
pub(crate) fn found<T>(r: Result<T>) -> Result<T> {
    r.map_err(|e| match e {
        Error::Value(m) => Error::Invalid(m),
        e => e,
    })
}

/// GET /api/settings/schema: the Settings screen's groups and options.
fn settings_schema(_req: &Request) -> Result<Value> {
    Ok(crate::settings::schema())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_routes_are_declined() {
        let r = Request { method: "POST", path: "/api/nothing", query: "", body: b"" };
        assert!(handle(&r).is_none());
        assert!(!serves("GET", "/api/nothing"));
        assert!(serves("GET", "/api/sky"));
        assert!(serves("GET", "/api/samples/Mahatma Gandhi"));
        assert!(!serves("GET", "/api/samples/a/b"));
        assert!(!serves("GET", "/api/samples/"));
    }

    #[test]
    fn schema_is_served() {
        let r = handle(&Request { method: "GET", path: "/api/settings/schema", query: "", body: b"" }).unwrap();
        assert_eq!(r.status, 200);
        assert!(r.body.starts_with("[{\"name\":\"Model and ayanamsa\""));
    }
}
