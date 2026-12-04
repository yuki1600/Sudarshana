//! `sudarshana_engine`: the web server's one native module, over the engine (engine/sudarshana).
//!
//! - `handle(method, path, query, body)`: the engine's answer to an /api request, or None when the Python answers it
//!   (server/app/engine_routes.py); `routes()` and `serves()` say which routes it may answer.
//! - `jpl_kernel` and `traditions`: what core_logic/ephemeris/jpl.py and server/traditions.py call.
//! - `planet_positions` and `ayanamsa_value`: the ported ephemeris, for the parity checks against core_logic
//!   (server/tests/test_engine.py, webos/tools/parity.py).

use pyo3::create_exception;
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use serde_json::{json, Map, Value};

use sudarshana::ephemeris::{self as eph, Birth, Config, Engine, Nodes};

mod calls;

/// A ported function by name, for the parity tests: `args` and the answer as JSON (calls.rs).
#[pyfunction]
fn call(py: Python<'_>, name: &str, args: &str) -> PyResult<String> {
    let a: Value = serde_json::from_str(args).map_err(|e| PyValueError::new_err(e.to_string()))?;
    py.detach(|| calls::call(name, &a)).map(|v| v.to_string()).map_err(PyValueError::new_err)
}

fn engine_err(e: sudarshana::Error) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// Tell the engine where its files are (once a process).
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn init(ephe: String, jpl: String, kernel: String, data: String, databases: String, zoneinfo: Vec<String>) {
    sudarshana::init(sudarshana::Paths { ephe, jpl, kernel, data, databases, zoneinfo });
}

/// The server's own settings defaults ({key: value}, JSON), where they differ from data/settings_schema.json's.
#[pyfunction]
fn set_defaults(defaults: &str) -> PyResult<()> {
    let v = parse(defaults)?;
    let m = v.as_object().ok_or_else(|| PyValueError::new_err("defaults: an object"))?;
    sudarshana::settings::set_defaults(m).map_err(engine_err)
}

#[pyfunction]
fn version() -> &'static str {
    sudarshana::VERSION
}

#[pyfunction]
fn swisseph_version() -> String {
    swisseph::version()
}

/// The sample charts as a new account gets them: [(name, .vs file)] (server/auth.py sample_charts).
#[pyfunction]
fn sample_charts() -> Vec<(String, String)> {
    sudarshana::api::sample_charts()
}

/// Pin the engine's clock to a moment (unix seconds), or None for the computer's: the parity checks of answers that
/// depend on "now".
#[pyfunction]
#[pyo3(signature = (at=None))]
fn pin_clock(at: Option<i64>) {
    sudarshana::pydt::pin_clock(at);
}

/// The routes the engine serves: [(method, path)].
#[pyfunction]
fn routes() -> Vec<(&'static str, &'static str)> {
    sudarshana::api::routes()
}

#[pyfunction]
fn serves(method: &str, path: &str) -> bool {
    sudarshana::api::serves(method, path)
}

/// (status, JSON body) for an /api request, or None when the engine doesn't answer it. The engine works without the
/// interpreter's lock, so other requests go on meanwhile.
#[pyfunction]
fn handle(py: Python<'_>, method: String, path: String, query: String, body: Vec<u8>) -> Option<(u16, Py<PyBytes>)> {
    let out = py.detach(|| {
        sudarshana::api::handle(&sudarshana::api::Request { method: &method, path: &path, query: &query, body: &body })
    })?;
    Some((out.status, PyBytes::new(py, out.body.as_bytes()).unbind()))
}

// ---------------------------------------------------------------------------------------------------------------------
// The ported ephemeris, for the parity checks: EphemerisConfig and BirthData as dataclasses.asdict gives them, as JSON
// ---------------------------------------------------------------------------------------------------------------------

fn parse(s: &str) -> PyResult<Value> {
    serde_json::from_str(s).map_err(|e| PyValueError::new_err(e.to_string()))
}

pub(crate) fn config_of(v: &Value) -> Config {
    let d = Config::default();
    let f = |k: &str, x: f64| v[k].as_f64().unwrap_or(x);
    let b = |k: &str, x: bool| v[k].as_bool().unwrap_or(x);
    let i = |k: &str, x: i64| v[k].as_i64().unwrap_or(x);
    let rise: Vec<i64> = v["upagraha_rise"].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
    Config {
        ayanamsa: v["ayanamsa"].as_str().unwrap_or(&d.ayanamsa).to_string(),
        ayanamsa_offset_deg: f("ayanamsa_offset_deg", d.ayanamsa_offset_deg),
        custom_star: v["custom_star"].as_str().map(str::to_string),
        custom_star_longitude: f("custom_star_longitude", d.custom_star_longitude),
        custom_star_fixed_plane: b("custom_star_fixed_plane", d.custom_star_fixed_plane),
        nodes: if v["nodes"].as_str() == Some("true") { Nodes::True } else { Nodes::Mean },
        topocentric: b("topocentric", d.topocentric),
        true_positions: b("true_positions", d.true_positions),
        apparent_refraction: b("apparent_refraction", d.apparent_refraction),
        no_aberration: b("no_aberration", d.no_aberration),
        no_gravitational_deflection: b("no_gravitational_deflection", d.no_gravitational_deflection),
        no_nutation: b("no_nutation", d.no_nutation),
        sunrise_definition: i("sunrise_definition", d.sunrise_definition),
        upagraha_rise: if rise.len() == 6 { [rise[0], rise[1], rise[2], rise[3], rise[4], rise[5]] } else { d.upagraha_rise },
        mandi_in_saturn_portion: b("mandi_in_saturn_portion", d.mandi_in_saturn_portion),
        gulika_in_saturn_portion: b("gulika_in_saturn_portion", d.gulika_in_saturn_portion),
        upagraha_day_definition: i("upagraha_day_definition", d.upagraha_day_definition),
        vyatipata_method: i("vyatipata_method", d.vyatipata_method),
        continuous_special_lagnas: b("continuous_special_lagnas", d.continuous_special_lagnas),
        swisseph_202: b("swisseph_202", d.swisseph_202),
        siddhanta: i("siddhanta", d.siddhanta),
        sss_discs: i("sss_discs", d.sss_discs),
        ephemeris: if v["ephemeris"].as_str() == Some("xalen") { Engine::Xalen } else { Engine::Swiss },
    }
}

pub(crate) fn birth_of(v: &Value) -> Option<Birth> {
    if v.is_null() {
        return None;
    }
    Some(Birth {
        year: v["year"].as_i64().unwrap_or(2000) as i32,
        month: v["month"].as_i64().unwrap_or(1) as i32,
        day: v["day"].as_i64().unwrap_or(1) as i32,
        hour_local: v["hour_local"].as_f64().unwrap_or(0.0),
        tz_east_hours: v["tz_east_hours"].as_f64().unwrap_or(0.0),
        longitude_east: v["longitude_east"].as_f64().unwrap_or(0.0),
        latitude: v["latitude"].as_f64().unwrap_or(0.0),
        altitude_m: v["altitude_m"].as_f64().unwrap_or(0.0),
        gregorian: v["gregorian"].as_bool().unwrap_or(true),
        place: v["place"].as_str().unwrap_or("").to_string(),
        pressure_hpa: v["pressure_hpa"].as_f64().unwrap_or(1013.25),
        temperature_c: v["temperature_c"].as_f64().unwrap_or(20.0),
    })
}

/// core_logic.ephemeris.planet_positions(jd_ut, cfg, birth, include_outer), answered by the engine: `cfg` and `birth`
/// as JSON of dataclasses.asdict; the result as JSON of the same dict.
#[pyfunction]
#[pyo3(signature = (jd_ut, cfg, birth=None, include_outer=false))]
fn planet_positions(py: Python<'_>, jd_ut: f64, cfg: &str, birth: Option<&str>, include_outer: bool) -> PyResult<String> {
    let cfg = config_of(&parse(cfg)?);
    let birth = match birth {
        Some(b) => birth_of(&parse(b)?),
        None => None,
    };
    let pos = py.detach(|| eph::planet_positions(jd_ut, &cfg, birth.as_ref(), include_outer)).map_err(engine_err)?;
    let mut out = Map::new();
    for (n, p) in pos {
        out.insert(n.into(), json!({"lon": p.lon, "lat": p.lat, "speed": p.speed, "retrograde": p.retrograde, "sign_index": p.sign_index,
                                    "deg_in_sign": p.deg_in_sign, "dist": p.dist, "lat_speed": p.lat_speed, "dist_speed": p.dist_speed}));
    }
    Ok(Value::Object(out).to_string())
}

/// core_logic.ephemeris.ayanamsa_value(jd_ut, cfg, longitude_east), answered by the engine.
#[pyfunction]
#[pyo3(signature = (jd_ut, cfg, longitude_east=None))]
fn ayanamsa_value(py: Python<'_>, jd_ut: f64, cfg: &str, longitude_east: Option<f64>) -> PyResult<f64> {
    let cfg = config_of(&parse(cfg)?);
    py.detach(|| {
        let mut s = swisseph::lock();
        eph::ayanamsa_value(&mut s, jd_ut, &cfg, longitude_east)
    })
    .map_err(engine_err)
}

/// core_logic.ephemeris.house_cusps(jd_ut, latitude, longitude_east, system, cfg), answered by the engine (JSON).
#[pyfunction]
fn house_cusps(py: Python<'_>, jd_ut: f64, latitude: f64, longitude_east: f64, system: &str, cfg: &str) -> PyResult<String> {
    let cfg = config_of(&parse(cfg)?);
    let h = py.detach(|| eph::house_cusps(&mut swisseph::lock(), jd_ut, latitude, longitude_east, system, &cfg)).map_err(engine_err)?;
    Ok(json!({"system": h.system, "cusps": h.cusps, "ascendant": h.ascendant, "mc": h.mc, "armc": h.armc, "vertex": h.vertex}).to_string())
}

fn birth_arg(b: &str) -> PyResult<Birth> {
    birth_of(&parse(b)?).ok_or_else(|| PyValueError::new_err("birth: an object"))
}

/// core_logic.ephemeris.sunrise_sunset(birth, cfg), answered by the engine (JSON).
#[pyfunction]
fn sunrise_sunset(py: Python<'_>, birth: &str, cfg: &str) -> PyResult<String> {
    let (b, cfg) = (birth_arg(birth)?, config_of(&parse(cfg)?));
    let t = py.detach(|| eph::sunrise_sunset(&mut swisseph::lock(), &b, &cfg)).map_err(engine_err)?;
    Ok(json!({"sunrise_hours": t.sunrise_hours, "sunset_hours": t.sunset_hours, "sunrise_jd": t.sunrise_jd, "sunset_jd": t.sunset_jd,
              "upper_transit_hours": t.upper_transit_hours, "lower_transit_hours": t.lower_transit_hours,
              "upper_transit_jd": t.upper_transit_jd, "lower_transit_jd": t.lower_transit_jd}).to_string())
}

/// core_logic.ephemeris.day_night_span(birth, cfg, lmt_6am), answered by the engine (JSON).
#[pyfunction]
#[pyo3(signature = (birth, cfg, lmt_6am=false))]
fn day_night_span(py: Python<'_>, birth: &str, cfg: &str, lmt_6am: bool) -> PyResult<String> {
    let (b, cfg) = (birth_arg(birth)?, config_of(&parse(cfg)?));
    let d = py.detach(|| eph::day_night_span(&mut swisseph::lock(), &b, &cfg, lmt_6am)).map_err(engine_err)?;
    Ok(json!({"start_hours": d.start_hours, "end_hours": d.end_hours, "is_night": d.is_night, "weekday": d.weekday,
              "vedic_sunrise_hours": d.vedic_sunrise_hours}).to_string())
}

/// core_logic.ephemeris.day_lords(birth, cfg, ...), answered by the engine (JSON).
#[pyfunction]
#[pyo3(signature = (birth, cfg, kaala_day_night_separate=true, weekday_definition=0, mahakala_definition=1))]
fn day_lords(py: Python<'_>, birth: &str, cfg: &str, kaala_day_night_separate: bool, weekday_definition: i64, mahakala_definition: i64)
             -> PyResult<String> {
    let (b, cfg) = (birth_arg(birth)?, config_of(&parse(cfg)?));
    let d = py.detach(|| eph::day_lords(&mut swisseph::lock(), &b, &cfg, kaala_day_night_separate, weekday_definition, mahakala_definition))
        .map_err(engine_err)?;
    Ok(d.to_string())
}

/// core_logic.ephemeris.panchanga(birth, build_chart(birth, cfg), cfg), answered by the engine (JSON).
#[pyfunction]
fn panchanga(py: Python<'_>, birth: &str, cfg: &str) -> PyResult<String> {
    let (b, cfg) = (birth_arg(birth)?, config_of(&parse(cfg)?));
    let p = py.detach(|| {
        let mut s = swisseph::lock();
        let c = eph::build_chart(&mut s, &b, &cfg, "PORPHYRY", false)?;
        eph::panchanga(&mut s, &b, c.lon("Sun"), c.lon("Moon"), sudarshana::lagnas::sign_of(c.lagna_lon), &cfg)
    }).map_err(engine_err)?;
    Ok(p.to_string())
}

// ---------------------------------------------------------------------------------------------------------------------
// jpl_kernel: Settings > Ephemeris "XALEN" (core_logic/ephemeris/jpl.py)
// ---------------------------------------------------------------------------------------------------------------------

create_exception!(jpl_kernel, OutOfRange, PyValueError, "The moment is outside the kernel's span.");

fn kernel_err(e: jpl_kernel::Error) -> PyErr {
    match e {
        jpl_kernel::Error::OutOfRange(m) => OutOfRange::new_err(m),
        jpl_kernel::Error::NoBody(m) => PyValueError::new_err(m),
        jpl_kernel::Error::Kernel(m) => PyRuntimeError::new_err(m),
    }
}

/// Load the kernel at `path` (once a process) and return its span (first and last Julian day, TDB) and its label.
#[pyfunction(name = "load")]
fn kernel_load(path: &str) -> PyResult<(f64, f64, String)> {
    jpl_kernel::load(path).map_err(kernel_err)
}

/// swe_calc_ut's (lon, lat, distance, and their speeds a day) for Swiss Ephemeris body `body` at TT `tt` (UT `ut`):
/// engine/jpl_kernel `calc`.
#[pyfunction(name = "calc")]
#[pyo3(signature = (tt, ut, body, light, deflect, aberrate, nutate, equatorial, speed, topo=None))]
#[allow(clippy::too_many_arguments)]
fn kernel_calc(tt: f64, ut: f64, body: i32, light: bool, deflect: bool, aberrate: bool, nutate: bool, equatorial: bool, speed: bool,
               topo: Option<(f64, f64, f64)>) -> PyResult<(f64, f64, f64, f64, f64, f64)> {
    let f = jpl_kernel::Flags { light, deflect, aberrate, nutate, equatorial, speed };
    let x = jpl_kernel::calc(tt, ut, body, f, topo).map_err(kernel_err)?;
    Ok((x[0], x[1], x[2], x[3], x[4], x[5]))
}

// ---------------------------------------------------------------------------------------------------------------------
// traditions: the Traditions tab (server/traditions.py)
// ---------------------------------------------------------------------------------------------------------------------

fn tr<T>(r: traditions::R<T>) -> PyResult<T> {
    r.map_err(PyValueError::new_err)
}

#[pyfunction]
fn houses(jd_ut: f64, lat: f64, lon: f64, obliquity: f64, system: &str) -> PyResult<String> {
    tr(traditions::houses(jd_ut, lat, lon, obliquity, system))
}

#[pyfunction]
fn extra_bodies(jd_tt: f64) -> PyResult<String> {
    tr(traditions::extra_bodies(jd_tt))
}

#[pyfunction]
fn western(data: &str) -> PyResult<String> {
    tr(traditions::western(data))
}

#[pyfunction]
fn progressed_jd(birth_jd: f64, target_jd: f64) -> f64 {
    traditions::progressed_jd(birth_jd, target_jd)
}

#[pyfunction]
fn solar_arc(natal_sun: f64, progressed_sun: f64, natal: &str) -> PyResult<String> {
    tr(traditions::solar_arc(natal_sun, progressed_sun, natal))
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn chinese(solar_year: i32, solar_month: usize, jd_local: f64, hour: f64, lunar_year: i32, lunar_month: u32, lunar_day: u32, male: bool,
           year: i32, month: u32, day: u32) -> PyResult<String> {
    tr(traditions::chinese(solar_year, solar_month, jd_local, hour, lunar_year, lunar_month, lunar_day, male, year, month, day))
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn world(year: i32, month: u32, day: u32, hour: u32, jd_local: f64, male: bool, sun: f64, asc: f64, birth_year: f64, almuten: &str)
         -> PyResult<String> {
    tr(traditions::world(year, month, day, hour, jd_local, male, sun, asc, birth_year, almuten))
}

#[pyfunction]
fn iching(year: i32, month: u32, day: u32, hour: u32) -> PyResult<String> {
    tr(traditions::iching(year, month, day, hour))
}

#[pyfunction]
fn numerology(name: &str, year: u32, month: u32, day: u32, chaldean: bool, current_year: u32) -> PyResult<String> {
    tr(traditions::numerology(name, year, month, day, chaldean, current_year))
}

#[pyfunction]
fn lalkitab(houses: &str, year_of_life: u32) -> PyResult<String> {
    tr(traditions::lalkitab(houses, year_of_life))
}

/// A submodule, importable as `sudarshana_engine.<name>` too.
fn submodule<'py>(py: Python<'py>, parent: &Bound<'py, PyModule>, name: &str) -> PyResult<Bound<'py, PyModule>> {
    let m = PyModule::new(py, name)?;
    parent.add_submodule(&m)?;
    py.import("sys")?.getattr("modules")?.set_item(format!("sudarshana_engine.{name}"), &m)?;
    Ok(m)
}

#[pymodule]
fn sudarshana_engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add_function(wrap_pyfunction!(init, m)?)?;
    m.add_function(wrap_pyfunction!(call, m)?)?;
    m.add_function(wrap_pyfunction!(set_defaults, m)?)?;
    m.add_function(wrap_pyfunction!(version, m)?)?;
    m.add_function(wrap_pyfunction!(swisseph_version, m)?)?;
    m.add_function(wrap_pyfunction!(routes, m)?)?;
    m.add_function(wrap_pyfunction!(pin_clock, m)?)?;
    m.add_function(wrap_pyfunction!(sample_charts, m)?)?;
    m.add_function(wrap_pyfunction!(serves, m)?)?;
    m.add_function(wrap_pyfunction!(handle, m)?)?;
    m.add_function(wrap_pyfunction!(planet_positions, m)?)?;
    m.add_function(wrap_pyfunction!(ayanamsa_value, m)?)?;
    m.add_function(wrap_pyfunction!(house_cusps, m)?)?;
    m.add_function(wrap_pyfunction!(sunrise_sunset, m)?)?;
    m.add_function(wrap_pyfunction!(day_night_span, m)?)?;
    m.add_function(wrap_pyfunction!(day_lords, m)?)?;
    m.add_function(wrap_pyfunction!(panchanga, m)?)?;

    let k = submodule(py, m, "jpl_kernel")?;
    k.add_function(wrap_pyfunction!(kernel_load, &k)?)?;
    k.add_function(wrap_pyfunction!(kernel_calc, &k)?)?;
    k.add("OutOfRange", py.get_type::<OutOfRange>())?;

    let t = submodule(py, m, "traditions")?;
    for f in [wrap_pyfunction!(houses, &t)?, wrap_pyfunction!(extra_bodies, &t)?, wrap_pyfunction!(western, &t)?,
              wrap_pyfunction!(progressed_jd, &t)?, wrap_pyfunction!(solar_arc, &t)?, wrap_pyfunction!(chinese, &t)?,
              wrap_pyfunction!(world, &t)?, wrap_pyfunction!(iching, &t)?, wrap_pyfunction!(numerology, &t)?,
              wrap_pyfunction!(lalkitab, &t)?] {
        t.add_function(f)?;
    }
    t.add("HOUSE_SYSTEMS", traditions::house_systems())?;
    Ok(())
}
