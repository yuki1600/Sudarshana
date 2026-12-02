//! The app's one origin, `sudarshana://localhost` (`http://sudarshana.localhost` on Windows, where WebView2 maps custom
//! schemes so): the UI's files (the web app's own build, webos/web/dist, embedded) and its /api requests, answered in
//! this process. The UI fetches "/api/..." as on the web and can't tell the difference; nothing goes over a network.
//!
//! An /api request goes to the local store (accounts: local.rs), then to the engine (engine/sudarshana, the same code
//! the web server answers with), then, in development builds only, to the web app's Python (bridge.rs).

use std::path::PathBuf;

use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, Runtime, UriSchemeResponder};

use crate::local::Local;

/// The page's Content-Security-Policy: the web server's (webos/server/app/main.py CSP) less Google Fonts, which the build
/// now carries itself. server/tests/test_engine.py checks the two stay in step.
pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; \
img-src 'self' data: blob:; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

/// Answer a request on the app's origin, off the main thread (the engine's searches can take seconds).
pub fn request<R: Runtime>(app: AppHandle<R>, req: Request<Vec<u8>>, responder: UriSchemeResponder) {
    tauri::async_runtime::spawn_blocking(move || responder.respond(answer(&app, &req)));
}

/// A URL's path as an ASGI server hands it to the web app: %xx decoded (a + stays a +).
fn decode_path(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn answer<R: Runtime>(app: &AppHandle<R>, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = decode_path(req.uri().path());
    if path.starts_with("/api/") {
        let (status, body) = api(app, req.method().as_str(), &path, req.uri().query().unwrap_or(""), req.body());
        return respond(status, "application/json", body.into_bytes(), false);
    }
    asset(app, &path)
}

fn respond(status: u16, mime: &str, body: Vec<u8>, immutable: bool) -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR))
        .header(header::CONTENT_TYPE, mime)
        .header("Content-Security-Policy", CSP)
        .header("X-Content-Type-Options", "nosniff")
        .header("Referrer-Policy", "same-origin")
        .header(header::CACHE_CONTROL, if immutable { "public, max-age=31536000, immutable" } else { "no-store" })
        .body(body)
        .expect("a valid response")
}

fn detail(status: u16, message: &str) -> (u16, String) {
    (status, serde_json::json!({ "detail": message }).to_string())
}

/// The answer to an /api request.
fn api<R: Runtime>(app: &AppHandle<R>, method: &str, path: &str, query: &str, body: &[u8]) -> (u16, String) {
    if path.starts_with("/api/auth/") {
        let local = app.state::<Local>();
        return local.handle(method, path, query, body).unwrap_or_else(|| detail(404, "Not on the desktop app."));
    }
    if path == "/api/desktop/export" && method == "GET" {
        return (200, app.state::<Local>().export_all().to_string());
    }
    let req = sudarshana::api::Request { method, path, query, body };
    if let Some(r) = sudarshana::api::handle(&req) {
        return (r.status, r.body);
    }
    #[cfg(debug_assertions)]
    if let Some(answer) = crate::bridge::ask(method, path, query, body) {
        return answer;
    }
    detail(501, "This part of Sudarshana isn't in the desktop app yet: use the web app for it.")
}

/// A file of the UI's build; any other path is the app itself (index.html), as a single-page app's server answers.
fn asset<R: Runtime>(app: &AppHandle<R>, path: &str) -> Response<Vec<u8>> {
    let immutable = path.starts_with("/assets/"); // named by their content, so never changed
    if let Some(a) = app.asset_resolver().get(path.to_string()) {
        return respond(200, &a.mime_type, a.bytes, immutable);
    }
    #[cfg(debug_assertions)]
    if let Some((bytes, mime)) = dist_file(path) {
        return respond(200, mime, bytes, immutable);
    }
    respond(404, "text/plain", b"Not found".to_vec(), false)
}

/// Development builds: the UI's build read from disk when it isn't embedded.
#[cfg(debug_assertions)]
fn dist_file(path: &str) -> Option<(Vec<u8>, &'static str)> {
    let dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../webos/web/dist");
    let rel = path.trim_start_matches('/');
    let file = if rel.is_empty() || rel.contains("..") { dist.join("index.html") } else { dist.join(rel) };
    let file = if file.is_file() { file } else { dist.join("index.html") };
    let mime = match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "json" => "application/json",
        _ => "application/octet-stream",
    };
    Some((std::fs::read(file).ok()?, mime))
}

/// Where the engine's files are: the app's bundled resources, or in a development build the web app's own folders, so a
/// change to webos/data is seen without a rebuild.
pub fn engine_paths<R: Runtime>(app: &AppHandle<R>) -> sudarshana::Paths {
    let root: PathBuf = if cfg!(debug_assertions) {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../webos")
    } else {
        app.path().resource_dir().unwrap_or_default()
    };
    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    sudarshana::Paths {
        ephe: s(root.join("ephemeris").join("data")),
        jpl: s(root.join("ephemeris").join("jpl")),
        kernel: s(root.join("ephemeris").join("jpl").join("de442.bsp")),
        data: s(root.join("data")),
        databases: s(root.join("databases")),
        zoneinfo: vec![s(root.join("data").join("zoneinfo"))],
    }
}

/// Only the app's own pages load in its window; a link elsewhere (a source, a reference) opens in the browser.
pub fn own_origin(url: &tauri::Url) -> bool {
    match url.scheme() {
        "sudarshana" => true,
        "http" | "https" => url.host_str() == Some("sudarshana.localhost"),
        "blob" | "about" => true, // downloads the page makes, and the empty page before the first load
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn paths_decode_as_asgi() {
        assert_eq!(super::decode_path("/api/samples/Mahatma%20Gandhi"), "/api/samples/Mahatma Gandhi");
        assert_eq!(super::decode_path("/a+b/%E0%A4%A8"), "/a+b/न");
        assert_eq!(super::decode_path("/100%"), "/100%");
    }
}
