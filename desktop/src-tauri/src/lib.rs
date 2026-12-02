//! Sudarshana for macOS and Windows: one window on the web app's own UI, its /api answered in this process by the engine
//! every platform shares (PLATFORM_PLAN.md section 3). serve.rs is the app's origin; local.rs its local profile and saved
//! charts; bridge.rs, in development builds only, the web app's Python for what the engine doesn't answer yet.
//!
//! The page gets no Tauri API: no commands, no plugins reachable from JavaScript. It talks to its own origin with fetch,
//! as on the web, which keeps what a script in the page could reach to what the web app's page can.

mod local;
mod serve;

#[cfg(debug_assertions)]
mod bridge;

use tauri::webview::{DownloadEvent, NewWindowResponse};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

/// The app's own address (serve.rs): WebView2 serves a custom scheme as http://<scheme>.localhost.
fn app_url() -> WebviewUrl {
    if cfg!(windows) {
        WebviewUrl::External("http://sudarshana.localhost/".parse().expect("a URL"))
    } else {
        WebviewUrl::CustomProtocol("sudarshana://localhost/".parse().expect("a URL"))
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .register_asynchronous_uri_scheme_protocol("sudarshana", |ctx, req, responder| {
            serve::request(ctx.app_handle().clone(), req, responder)
        })
        .setup(|app| {
            let handle = app.handle().clone();
            sudarshana::init(serve::engine_paths(&handle));
            let data = app.path().app_data_dir()?;
            let store = local::Local::new(data);
            store.seed_charts(&sudarshana::api::sample_charts()); // the first run only, as a new web account gets them
            app.manage(store);

            let (nav, popup) = (handle.clone(), handle.clone());
            WebviewWindowBuilder::new(app, "main", app_url())
                .title("Sudarshana")
                .inner_size(1440.0, 900.0)
                .min_inner_size(1024.0, 680.0)
                .center()
                .background_color(tauri::window::Color(0, 0, 0, 255)) // black before the first paint, as the web page's #boot
                .on_navigation(move |url| {
                    if serve::own_origin(url) {
                        return true;
                    }
                    if matches!(url.scheme(), "http" | "https" | "mailto") {
                        let _ = nav.opener().open_url(url.as_str(), None::<&str>);
                    }
                    false
                })
                .on_new_window(move |url, _features| {
                    // target="_blank" links: the browser, never a second app window
                    if matches!(url.scheme(), "http" | "https" | "mailto") {
                        let _ = popup.opener().open_url(url.as_str(), None::<&str>);
                    }
                    NewWindowResponse::Deny
                })
                .on_download(|_webview, event| {
                    // a chart, an image or a settings file the page saves: to the Downloads folder, as a browser would
                    if let DownloadEvent::Requested { destination, .. } = event {
                        if !destination.is_absolute() {
                            if let Some(dir) = dirs_downloads() {
                                *destination = dir.join(destination.file_name().unwrap_or_default());
                            }
                        }
                    }
                    true
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Sudarshana could not start");
}

/// The user's Downloads folder.
fn dirs_downloads() -> Option<std::path::PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(std::path::PathBuf::from(home).join("Downloads"))
}
