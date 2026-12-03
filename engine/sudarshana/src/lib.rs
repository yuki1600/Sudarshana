//! Sudarshana's engine: every calculation, and the `/api` the UI calls, in one library.
//!
//! The web server (webos/server, through engine/python) and the desktop app (desktop/, linked in) both answer the UI's
//! requests with [`api::handle`], so a feature is written once and every platform has it (PLATFORM_PLAN.md section 3).
//! While the port from webos/core_logic goes on, a request the engine can't answer yet comes back `None` and the web
//! server's Python answers it.

pub mod api;
pub mod ashtakavarga;
pub mod aspects;
pub mod ayurdaya;
pub mod avasthas;
pub mod birth;
pub mod chinese_calendar;
pub mod coerce;
pub mod compat;
pub mod dasa;
pub mod data;
pub mod deltat;
pub mod ephemeris;
pub mod error;
pub mod houses;
pub mod jchart;
pub mod jhd;
pub mod lagnas;
pub mod natal;
pub mod panchanga;
pub mod paths;
pub mod places;
pub mod progression;
pub mod py;
pub mod pydt;
pub mod pyrandom;
pub mod sahams;
pub mod surya_siddhanta;
pub mod search;
pub mod settings;
pub mod shadbala;
pub mod strength;
pub mod tajika;
pub mod time;
pub mod vargas;
mod vargas_tables;
pub mod yoga;
pub mod yoga_tables;
pub mod zones;

pub use error::{Error, Result};
pub use paths::{init, Paths};

/// The engine's version: one number for the web server's module and the desktop app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
