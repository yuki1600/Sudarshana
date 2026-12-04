//! The ephemeris: birth moments, the configuration of Settings > Model and ayanamsa and Grahas, the 22 ayanamsas and
//! the grahas' sidereal positions. A port of core_logic/ephemeris (config.py, moments.py, positions.py, jpl.py);
//! docs/SOURCES.md section 1 cites each choice. The Surya Siddhanta model (Settings > Graha model) is `surya_siddhanta`,
//! read through [`sss_chart`]: its positions, houses, sunrise and ayanamsa stand in for the Swiss Ephemeris'.

use crate::error::{Error, Result};
use crate::py;
use crate::paths;
use swisseph::{self as swe, Swe};

pub mod chart;
pub mod day;
pub mod sun;
pub use chart::{build_chart, kalavela_longitudes, Chart, SpecialPoints};
pub use day::{day_lords, panchanga};
pub use sun::{day_night_span, house_cusps, lagna_at, sunrise_sunset, DaySpan, Houses, SunTimes};

// ---------------------------------------------------------------------------------------------------------------------
// The configuration (config.py EphemerisConfig)
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nodes {
    Mean,
    True,
}

/// The drik model's engine (Settings > Ephemeris): the Swiss Ephemeris, or the XALEN Ephemeris on JPL's DE442 kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Swiss,
    Xalen,
}

/// User-tunable calculation options (Settings > Model and ayanamsa, Grahas, Sunrise, Upagrahas). The defaults are
/// EphemerisConfig's; a request's come from its settings (settings.rs `config`).
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub ayanamsa: String,
    pub ayanamsa_offset_deg: f64,
    pub custom_star: Option<String>,
    pub custom_star_longitude: f64,
    pub custom_star_fixed_plane: bool,
    pub nodes: Nodes,
    pub topocentric: bool,
    pub true_positions: bool,
    pub apparent_refraction: bool,
    pub no_aberration: bool,
    pub no_gravitational_deflection: bool,
    pub no_nutation: bool,
    pub sunrise_definition: i64,
    /// The kalavelas' rise method: Kaala, Mrityu, Artha Prahara, Yama Ghantaka, Maandi, Gulika (0 beginning, 1 middle, 2 end)
    pub upagraha_rise: [i64; 6],
    pub mandi_in_saturn_portion: bool,
    pub gulika_in_saturn_portion: bool,
    pub upagraha_day_definition: i64,
    pub vyatipata_method: i64,
    pub continuous_special_lagnas: bool,
    /// Swiss Ephemeris 2.02's conventions: its Delta-T, star catalogue, ayanamsa table and rise_trans flags
    pub swisseph_202: bool,
    /// 0 drik, 1 Sri Surya Siddhanta
    pub siddhanta: i64,
    /// The size of a disc in the Surya Siddhanta model, which gives no distances: 0 the SS's own (SS 4.1-3, 7.13),
    /// 1 from the drik ephemeris' distance (search::semi_diameter)
    pub sss_discs: i64,
    pub ephemeris: Engine,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ayanamsa: "TRUE_LAHIRI".into(),
            ayanamsa_offset_deg: 0.0,
            custom_star: None,
            custom_star_longitude: 180.0,
            custom_star_fixed_plane: false,
            nodes: Nodes::Mean,
            topocentric: false,
            true_positions: true,
            apparent_refraction: false,
            no_aberration: false,
            no_gravitational_deflection: false,
            no_nutation: false,
            sunrise_definition: 0,
            upagraha_rise: [1, 1, 1, 1, 1, 0],
            mandi_in_saturn_portion: true,
            gulika_in_saturn_portion: true,
            upagraha_day_definition: 0,
            vyatipata_method: 0,
            continuous_special_lagnas: false,
            swisseph_202: false,
            siddhanta: 0,
            sss_discs: 0,
            ephemeris: Engine::Swiss,
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Birth moments (moments.py)
// ---------------------------------------------------------------------------------------------------------------------

/// Birth data in modern conventions: east longitude, east-positive time zone.
#[derive(Debug, Clone, PartialEq)]
pub struct Birth {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    /// decimal hours in local (zone) time, may exceed 24 after DST
    pub hour_local: f64,
    /// offset from UT, east positive (IST = +5.5)
    pub tz_east_hours: f64,
    pub longitude_east: f64,
    pub latitude: f64,
    pub altitude_m: f64,
    pub gregorian: bool,
    pub place: String,
    pub pressure_hpa: f64,
    pub temperature_c: f64,
}

impl Birth {
    pub fn jd_ut(&self) -> f64 {
        julian_day_ut(self.year, self.month, self.day, self.hour_local - self.tz_east_hours, self.gregorian)
    }
}

pub fn julian_day_ut(year: i32, month: i32, day: i32, hour_ut: f64, gregorian: bool) -> f64 {
    swe::julday(year, month, day, hour_ut, gregorian)
}

pub fn jd_to_calendar(jd_ut: f64, gregorian: bool) -> (i32, i32, i32, f64) {
    swe::revjul(jd_ut, gregorian)
}

// ---------------------------------------------------------------------------------------------------------------------
// Ayanamsas: the 22 choices of Settings > Ayanamsa, in their menu order (docs/SOURCES.md section 1.1)
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// a Swiss Ephemeris sidereal mode, and a correction to it
    Swe { mode: i32, delta: f64 },
    /// the tropical longitude of a star less its target: the star as the current library's catalogue gives it, and as
    /// Swiss Ephemeris 2.02's (sefstars.txt's SE2 entries)
    Star { star: &'static str, star_se202: &'static str, target: f64 },
    /// a star at its target on the solar system's rotation plane (sidereal mode 0x200)
    StarPlane { star: &'static str, star_se202: &'static str, target: f64 },
    /// the Surya Siddhanta's libration of the equinox
    Sss,
    Tropical,
    /// the user's own star (Settings' custom star)
    Custom,
}

/// An ayanamsa by its Settings key (its label is the schema's: data/settings_schema.json).
pub struct Ayanamsa {
    pub key: &'static str,
    pub kind: Kind,
}

const fn swe_mode(key: &'static str, mode: i32) -> Ayanamsa {
    Ayanamsa { key, kind: Kind::Swe { mode, delta: 0.0 } }
}

/// config.py AYANAMSAS, in the same order.
pub const AYANAMSAS: [Ayanamsa; 22] = [
    Ayanamsa { key: "TRUE_LAHIRI", kind: Kind::Star { star: "Spica", star_se202: "SE2Spica", target: 180.0 } },
    swe_mode("LAHIRI", swe::SIDM_LAHIRI),
    Ayanamsa { key: "PUSHYA_PAKSHA", kind: Kind::Star { star: ",deCnc", star_se202: ",se2deCnc", target: 106.0 } },
    swe_mode("RAMAN", swe::SIDM_RAMAN),
    swe_mode("KP", swe::SIDM_KRISHNAMURTI),
    Ayanamsa { key: "CUSTOM_STAR", kind: Kind::Custom },
    // Spica at 180 measured on the solar system's rotation plane: sidereal mode 0x200 (SE_SIDBIT_SSY_PLANE), planets and
    // Spica with SEFLG_SIDEREAL, then planet - Spica + 180
    Ayanamsa { key: "JAGANNATHA", kind: Kind::StarPlane { star: "Spica", star_se202: "SE2Spica", target: 180.0 } },
    Ayanamsa { key: "ROHINI_PAKSHA", kind: Kind::Star { star: "Aldebaran", star_se202: "SE2Aldebaran", target: 46.0 + 40.0 / 60.0 } },
    Ayanamsa { key: "SSS", kind: Kind::Sss },
    // Lahiri less 0d22'37" (no published definition found; docs/SOURCES.md section 1.1)
    Ayanamsa { key: "DEVA_DATTA", kind: Kind::Swe { mode: swe::SIDM_LAHIRI, delta: -0.37694444444444447 } },
    swe_mode("USHA_SHASHI", swe::SIDM_USHASHASHI),
    swe_mode("YUKTESHWAR", swe::SIDM_YUKTESHWAR),
    swe_mode("JN_BHASIN", swe::SIDM_JN_BHASIN),
    // Shaula (lambda Scorpii) at 240 deg, the start of Mula; a star ayanamsa on the true equinox (see `computed`)
    Ayanamsa { key: "CHANDRA_HARI", kind: Kind::Star { star: "Shaula", star_se202: "SE2Shaula", target: 240.0 } },
    swe_mode("FAGAN", swe::SIDM_FAGAN_BRADLEY),
    swe_mode("DELUCE", swe::SIDM_DELUCE),
    swe_mode("DJWHAL_KHUL", swe::SIDM_DJWHAL_KHUL),
    swe_mode("ALDEBARAN_15TA", swe::SIDM_ALDEBARAN_15TAU),
    swe_mode("GALCENT_0SG", swe::SIDM_GALCENT_0SAG),
    swe_mode("HIPPARCHOS", swe::SIDM_HIPPARCHOS),
    swe_mode("SASSANIAN", swe::SIDM_SASSANIAN),
    Ayanamsa { key: "TROPICAL", kind: Kind::Tropical },
];

/// Swiss Ephemeris 2.02.01's ayanamsa table ((t0, ayanamsa at t0) by SE_SIDM_*), for swisseph_202 (config.py
/// _SE202_AYANAMSAS).
#[rustfmt::skip]
const SE202_AYANAMSAS: [(f64, f64); 27] = [
    (2433282.5, 24.042044444), (2435553.5, 23.245522556), (2415020.0, 26.41305), (2415020.0, 21.01443999999998),
    (2415020.0, 18.66095999999999), (2415020.0, 22.363888999999972), (2415020.0, 26.963097600000026),
    (2415020.0, 21.082222), (2415020.0, 21.365556000000026), (1684532.5, -3.36667), (1684532.5, -4.76667),
    (1684532.5, -5.61667), (1684532.5, -4.56667), (1673941.0, -5.079167), (1684532.5, -4.44088389),
    (1674484.0, -9.33333), (1927135.8747793, 0.0), (1746447.518, 0.0), (2451545.0, 0.0), (2415020.0, 0.0),
    (2433282.42345905, 0.0), (1903396.8128654, 0.0), (1903396.8128654, -0.21463395), (1903396.7895321, 0.0),
    (1903396.7895321, -0.23763238), (1903396.8128654, -0.79167046), (1903396.8128654, 2.11070444),
];

/// SE_SIDM_FAGAN_BRADLEY | SE_SIDBIT_SSY_PLANE: positions on the solar system rotation plane.
const SSY_PLANE: i32 = 0x200;

/// An ayanamsa as a computation needs it: the star already chosen for swisseph_202, the user's star filled in.
#[derive(Debug, Clone)]
enum Spec {
    Swe { mode: i32, delta: f64 },
    Star { star: String, target: f64, computed: bool },
    StarPlane { star: String, target: f64 },
    Sss,
    Tropical,
}

impl Spec {
    /// The ayanamsas computed on the true equinox of date (tropical, Chandra Hari, SSS): the others are reduced by a
    /// mean-equinox ayanamsa and so take mean-equinox (SEFLG_NONUT) positions (config.py `_computed`).
    fn computed(&self) -> bool {
        matches!(self, Spec::Tropical | Spec::Sss | Spec::Star { computed: true, .. })
    }
}

fn spec(cfg: &Config) -> Result<Spec> {
    let a = AYANAMSAS.iter().find(|a| a.key == cfg.ayanamsa).ok_or_else(|| {
        let keys: Vec<&str> = AYANAMSAS.iter().map(|a| a.key).collect();
        Error::Value(format!("unknown ayanamsa {:?}; choose from {:?}", cfg.ayanamsa, keys))
    })?;
    let pick = |star: &str, star_se202: &str| if cfg.swisseph_202 { star_se202.to_string() } else { star.to_string() };
    Ok(match a.kind {
        Kind::Swe { mode, delta } => Spec::Swe { mode, delta },
        Kind::Star { star, star_se202, target } => Spec::Star { star: pick(star, star_se202), target, computed: a.key == "CHANDRA_HARI" },
        Kind::StarPlane { star, star_se202, target } => Spec::StarPlane { star: pick(star, star_se202), target },
        Kind::Sss => Spec::Sss,
        Kind::Tropical => Spec::Tropical,
        Kind::Custom => {
            // a star ayanamsa (or a fixed-plane one, as Jagannatha) of the user's star, the same star either way
            let star = cfg.custom_star.clone().filter(|s| !s.is_empty())
                .ok_or_else(|| Error::Value("CUSTOM_STAR requires cfg.custom_star".into()))?;
            if cfg.custom_star_fixed_plane {
                Spec::StarPlane { star, target: cfg.custom_star_longitude }
            } else {
                Spec::Star { star, target: cfg.custom_star_longitude, computed: false }
            }
        }
    })
}

/// The position flags of the configuration at `jd_ut` (config.py `_calc_flags`).
pub fn calc_flags(cfg: &Config, jd_ut: f64) -> i32 {
    let mut f = swe::ephe_flag(jd_ut) | swe::FLG_SPEED;
    if cfg.true_positions {
        f |= swe::FLG_TRUEPOS;
    }
    if cfg.topocentric {
        f |= swe::FLG_TOPOCTR;
    }
    if cfg.no_aberration {
        f |= swe::FLG_NOABERR;
    }
    if cfg.no_gravitational_deflection {
        f |= swe::FLG_NOGDEFL;
    }
    if cfg.no_nutation {
        f |= swe::FLG_NONUT;
    }
    f
}

/// Runs `f` under Swiss Ephemeris 2.02's Delta-T at `jd_ut` when swisseph_202 is on, then gives the library its own
/// model back (config.py `_delta_t`).
pub(crate) fn with_delta_t<T>(s: &mut Swe, jd_ut: f64, cfg: &Config, f: impl FnOnce(&mut Swe) -> Result<T>) -> Result<T> {
    if !cfg.swisseph_202 {
        return f(s);
    }
    s.set_delta_t_userdef(crate::deltat::deltat_se202(jd_ut));
    let out = f(s);
    s.set_delta_t_userdef(swe::DELTAT_AUTOMATIC);
    out
}

/// swe_set_sid_mode(mode), or Swiss Ephemeris 2.02's definition of it with swisseph_202.
fn set_swe_sid_mode(s: &mut Swe, mode: i32, cfg: &Config) {
    if cfg.swisseph_202 && (0..SE202_AYANAMSAS.len() as i32).contains(&mode) {
        let (t0, ayan) = SE202_AYANAMSAS[mode as usize];
        s.set_sid_mode(swe::SIDM_USER, t0, ayan);
    } else {
        s.set_sid_mode(mode, 0.0, 0.0);
    }
}

/// target - the star's longitude on the invariable plane (SEFLG_SIDEREAL in mode 0x200): what the star_plane
/// ayanamsa adds to the sidereal planets (config.py `_plane_shift`).
fn plane_shift(s: &mut Swe, jd_ut: f64, cfg: &Config, star: &str, target: f64) -> Result<f64> {
    s.set_sid_mode(SSY_PLANE, 0.0, 0.0);
    let flags = (calc_flags(cfg, jd_ut) & !swe::FLG_TOPOCTR) | swe::FLG_SIDEREAL;
    Ok(target - star_lon(s, star, jd_ut, flags, cfg)?)
}

/// A star's longitude, swe_fixstar_ut's, at `jd_ut` with `flags` (Delta-T as `cfg` has it). Kept: a star's ayanamsa costs
/// a star's position at every moment a page reads, and its searches read many moments again (the bodies scanned over one
/// stretch of time, a period's start and its parent's): over half of them on the Transits and Report pages. The position
/// is the star's, the moment's, the flags' and Delta-T's alone (the topocentric flag is never among them, and the one
/// sidereal mode with SEFLG_SIDEREAL is the invariable plane's, set just before).
fn star_lon(s: &mut Swe, star: &str, jd_ut: f64, flags: i32, cfg: &Config) -> Result<f64> {
    type Moments = std::collections::HashMap<(u64, i32, bool), f64>;
    // each star's moments, the newer and the older half
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Vec<(String, Moments, Moments)>>> = std::sync::OnceLock::new();
    let key = (jd_ut.to_bits(), flags, cfg.swisseph_202);
    let kept = KEPT.get_or_init(Default::default);
    {
        let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, new, old)) = k.iter_mut().find(|(n, _, _)| n == star) {
            if let Some(&x) = new.get(&key) {
                return Ok(x);
            }
            if let Some(x) = old.remove(&key) {
                new.insert(key, x);
                return Ok(x);
            }
        }
    }
    let x = with_delta_t(s, jd_ut, cfg, |s| Ok(s.fixstar_ut(star, jd_ut, flags)?.0[0]))?;
    let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
    let i = match k.iter().position(|(n, _, _)| n == star) {
        Some(i) => i,
        None => {
            k.push((star.to_string(), Moments::new(), Moments::new()));
            k.len() - 1
        }
    };
    let (_, new, old) = &mut k[i];
    if new.len() >= 100_000 {
        *old = std::mem::take(new);
    }
    new.insert(key, x);
    Ok(x)
}

/// The ayanamsa in degrees at `jd_ut` for the configured choice, the user's correction included (config.py
/// `ayanamsa_value`). The caller holds the library.
/// The SSS ayanamsa depends on the place's local time (`longitude_east`, Ujjain when not given).
pub fn ayanamsa_value(s: &mut Swe, jd_ut: f64, cfg: &Config, longitude_east: Option<f64>) -> Result<f64> {
    let base = match spec(cfg)? {
        Spec::Sss => return crate::surya_siddhanta::ayanamsa(jd_ut, longitude_east.unwrap_or(crate::surya_siddhanta::UJJAIN), cfg.ayanamsa_offset_deg),
        Spec::Tropical => 0.0,
        Spec::StarPlane { star, target } => {
            // swe_get_ayanamsa in mode 0x200 less (target - the star's sidereal longitude on that plane)
            s.set_sid_mode(SSY_PLANE, 0.0, 0.0);
            let a = s.get_ayanamsa(jd_ut);
            a - plane_shift(s, jd_ut, cfg, &star, target)?
        }
        Spec::Swe { mode, delta } => {
            set_swe_sid_mode(s, mode, cfg);
            // with swisseph_202, Swiss Ephemeris 2.02's convention: swe_get_ayanamsa (the ET function) given the UT
            (if cfg.swisseph_202 { s.get_ayanamsa(jd_ut) } else { s.get_ayanamsa_ut(jd_ut) }) + delta
        }
        spec @ Spec::Star { .. } => {
            let Spec::Star { ref star, target, .. } = spec else { unreachable!() };
            // the star takes the planet flags and is mean (no nutation), like the mean-equinox ayanamsa it stands for;
            // not for the true-equinox ones (Chandra Hari), measured on the true equinox like their planets
            let mut flags = calc_flags(cfg, jd_ut) & !swe::FLG_TOPOCTR;
            if !spec.computed() {
                flags |= swe::FLG_NONUT;
            }
            let trop = star_lon(s, star, jd_ut, flags, cfg)?;
            py::norm360(trop - target)
        }
    };
    Ok(base + cfg.ayanamsa_offset_deg)
}

// ---------------------------------------------------------------------------------------------------------------------
// The Sri Surya Siddhanta model (config.py `_sss_chart`, `_ayanamsa_first`; positions.py `_sss_positions`)
// ---------------------------------------------------------------------------------------------------------------------

/// The base ayanamsa before the star correction (config.py `_ayanamsa_first`): swe_get_ayanamsa (the ET function, given
/// the UT) in the Swiss mode of the choice (Lahiri for the star ayanamsas, 0x200 for the fixed-plane ones); the offset
/// alone for the tropical, SSS and true-equinox (Chandra Hari) ones. The SSS model's equation of time reads it.
fn ayanamsa_first(s: &mut Swe, jd_ut: f64, cfg: &Config) -> Result<f64> {
    let (mode, delta) = match spec(cfg)? {
        Spec::Tropical | Spec::Sss | Spec::Star { computed: true, .. } => return Ok(cfg.ayanamsa_offset_deg),
        Spec::Swe { mode, delta } => (mode, delta),
        Spec::StarPlane { .. } => (SSY_PLANE, 0.0),
        Spec::Star { .. } => (swe::SIDM_LAHIRI, 0.0),
    };
    set_swe_sid_mode(s, mode, cfg);
    Ok(s.get_ayanamsa(jd_ut) + delta + cfg.ayanamsa_offset_deg)
}

/// The Surya Siddhanta's chart at `jd_ut` for the place (Ujjain on the equator when none is given), under the chosen
/// ayanamsa or its own.
pub fn sss_chart(s: &mut Swe, jd_ut: f64, cfg: &Config, longitude_east: Option<f64>, latitude: Option<f64>) -> Result<crate::surya_siddhanta::Chart> {
    use crate::surya_siddhanta as ss;
    let lon = longitude_east.unwrap_or(ss::UJJAIN);
    let lat = latitude.unwrap_or(0.0);
    if matches!(spec(cfg)?, Spec::Sss) {
        ss::chart(jd_ut, lon, lat, None, cfg.ayanamsa_offset_deg, None)
    } else {
        let ay = ayanamsa_value(s, jd_ut, cfg, None)?;
        let first = ayanamsa_first(s, jd_ut, cfg)?;
        ss::chart(jd_ut, lon, lat, Some(ay), 0.0, Some(first))
    }
}

/// [`sss_chart`]'s bodies alone (surya_siddhanta::positions): the same longitudes without the lagna and houses.
fn sss_bodies(s: &mut Swe, jd_ut: f64, cfg: &Config, longitude_east: Option<f64>) -> Result<[(&'static str, f64, bool); 9]> {
    use crate::surya_siddhanta as ss;
    let lon = longitude_east.unwrap_or(ss::UJJAIN);
    if matches!(spec(cfg)?, Spec::Sss) {
        ss::positions(jd_ut, lon, None, cfg.ayanamsa_offset_deg, None)
    } else {
        let ay = ayanamsa_value(s, jd_ut, cfg, None)?;
        let first = ayanamsa_first(s, jd_ut, cfg)?;
        ss::positions(jd_ut, lon, Some(ay), 0.0, Some(first))
    }
}

/// SSS mode's positions: the model's longitudes (no latitude or distance), the speed by a one-day difference, the
/// retrogression the model's own (the sighra anomaly's range, SS 2.51-55; never the nodes'). Sun .. Ketu: the model
/// has no outer planets.
fn sss_positions(s: &mut Swe, jd_ut: f64, cfg: &Config, birth: Option<&Birth>) -> Result<Positions> {
    let lon = birth.map(|b| b.longitude_east);
    let now = sss_bodies(s, jd_ut, cfg, lon)?;
    let next = sss_bodies(s, jd_ut + 0.5, cfg, lon)?;
    let before = sss_bodies(s, jd_ut - 0.5, cfg, lon)?;
    Ok((0..9)
        .map(|i| {
            let (name, l, retrograde) = now[i];
            let speed = py::rem(next[i].1 - before[i].1 + 180.0, 360.0) - 180.0;
            (name, Place { lon: l, lat: 0.0, speed, retrograde, sign_index: py::index(l, 30.0), deg_in_sign: py::rem(l, 30.0), dist: 0.0,
                           lat_speed: 0.0, dist_speed: 0.0 })
        })
        .collect())
}

// ---------------------------------------------------------------------------------------------------------------------
// The XALEN engine: positions from JPL's DE442 kernel (jpl.py KernelSwe)
// ---------------------------------------------------------------------------------------------------------------------

/// Days kept off the kernel's ends: light-time (Pluto's ~5 hours) and the speed steps reach past the moment.
const EDGE: f64 = 1.0;
const KERNEL_FLAGS: i32 = swe::FLG_JPLEPH | swe::FLG_SWIEPH | swe::FLG_MOSEPH | swe::FLG_SPEED | swe::FLG_TRUEPOS | swe::FLG_NONUT
    | swe::FLG_NOABERR | swe::FLG_NOGDEFL | swe::FLG_TOPOCTR | swe::FLG_EQUATORIAL | swe::FLG_SIDEREAL;

fn kernel_span() -> Result<(f64, f64)> {
    if let Some(span) = jpl_kernel::span() {
        return Ok(span);
    }
    let path = paths::get().kernel.clone();
    if !std::path::Path::new(&path).is_file() {
        return Err(Error::Unavailable("the XALEN ephemeris needs NASA JPL's DE442 kernel: run ./start.sh, which downloads it to \
                                       ephemeris/jpl/".into()));
    }
    let (start, end, _label) = jpl_kernel::load(&path)?;
    Ok((start, end))
}

/// swe_calc_ut under the chosen engine: the Swiss Ephemeris, or the kernel for the Sun .. the true node inside its span
/// with the Swiss Ephemeris' Delta-T (a user-defined one too), so a moment is the same moment under either. `topo`:
/// the place set_topo gave, for topocentric flags.
pub fn calc(s: &mut Swe, cfg: &Config, jd_ut: f64, body: i32, flags: i32, topo: Option<(f64, f64, f64)>) -> Result<[f64; 6]> {
    if cfg.ephemeris != Engine::Xalen {
        return Ok(s.calc_ut(jd_ut, body, flags)?.0);
    }
    let span = kernel_span()?;
    let tt = jd_ut + s.deltat_ex(jd_ut, swe::ephe_flag(jd_ut))?;
    if !(0..12).contains(&body) || !(span.0 + EDGE <= tt && tt <= span.1 - EDGE) {
        return Ok(s.calc_ut(jd_ut, body, flags)?.0);
    }
    if flags & !KERNEL_FLAGS != 0 {
        return Err(Error::Value(format!("the JPL kernel does not answer position flags 0x{:x}", flags & !KERNEL_FLAGS)));
    }
    let topo = if flags & swe::FLG_TOPOCTR != 0 {
        Some(topo.ok_or_else(|| Error::Value("topocentric positions need set_topo first".into()))?)
    } else {
        None
    };
    let apparent = flags & swe::FLG_TRUEPOS == 0; // true positions: geometric, no light-time, deflection or aberration
    let f = jpl_kernel::Flags {
        light: apparent,
        deflect: apparent && flags & swe::FLG_NOGDEFL == 0,
        aberrate: apparent && flags & swe::FLG_NOABERR == 0,
        nutate: flags & swe::FLG_NONUT == 0,
        equatorial: flags & swe::FLG_EQUATORIAL != 0,
        speed: flags & swe::FLG_SPEED != 0,
    };
    let mut xx = jpl_kernel::calc(tt, jd_ut, body, f, topo)?;
    if flags & swe::FLG_SIDEREAL != 0 {
        // on the plane the sidereal mode names: the Swiss Ephemeris' own rotation to it, carrying the kernel's difference
        // from its place (the rotation is rigid, so to micro arc seconds)
        let on = s.calc_ut(jd_ut, body, flags)?.0;
        let off = s.calc_ut(jd_ut, body, flags & !swe::FLG_SIDEREAL)?.0;
        xx[0] = py::rem(on[0] + py::rem(xx[0] - off[0] + 180.0, 360.0) - 180.0, 360.0);
        for i in 1..6 {
            xx[i] = on[i] + xx[i] - off[i];
        }
    }
    Ok(xx)
}

// ---------------------------------------------------------------------------------------------------------------------
// Planet positions (positions.py)
// ---------------------------------------------------------------------------------------------------------------------

pub const CLASSICAL_PLANETS: [&str; 7] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
pub const OUTER_PLANETS: [&str; 3] = ["Uranus", "Neptune", "Pluto"];

pub fn planet_id(name: &str) -> i32 {
    match name {
        "Sun" => swe::SUN,
        "Moon" => swe::MOON,
        "Mercury" => swe::MERCURY,
        "Venus" => swe::VENUS,
        "Mars" => swe::MARS,
        "Jupiter" => swe::JUPITER,
        "Saturn" => swe::SATURN,
        "Uranus" => swe::URANUS,
        "Neptune" => swe::NEPTUNE,
        "Pluto" => swe::PLUTO,
        _ => -1,
    }
}

/// A graha's sidereal place: longitude, latitude, distance (AU) and their speeds a day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub lon: f64,
    pub lat: f64,
    pub speed: f64,
    pub retrograde: bool,
    pub sign_index: i64,
    pub deg_in_sign: f64,
    pub dist: f64,
    pub lat_speed: f64,
    pub dist_speed: f64,
}

/// The grahas in the Python's order: the seven, the outer three when asked, Rahu, Ketu.
pub type Positions = Vec<(&'static str, Place)>;

/// Refraction for apparent positions (ApparentRefraction on, TruePositions off): ecliptic to horizon, swe_refrac (true
/// altitude to apparent), back to the ecliptic.
fn apparent_ecliptic(s: &mut Swe, jd_ut: f64, lon: f64, lat: f64, dist: f64, b: &Birth) -> [f64; 2] {
    let geo = [b.longitude_east, b.latitude, b.altitude_m];
    let [az, true_alt, _app] = s.azalt(jd_ut, swe::ECL2HOR, geo, b.pressure_hpa, b.temperature_c, [lon, lat, dist]);
    let alt = s.refrac(true_alt, b.pressure_hpa, b.temperature_c, swe::TRUE_TO_APP);
    s.azalt_rev(jd_ut, swe::HOR2ECL, geo, [az, alt])
}

/// Sidereal positions of the seven grahas, Rahu and Ketu (and Uranus, Neptune, Pluto when asked): sidereal longitude
/// = tropical longitude - the ayanamsa. Takes the library for the whole computation.
pub fn planet_positions(jd_ut: f64, cfg: &Config, birth: Option<&Birth>, include_outer: bool) -> Result<Positions> {
    let mut s = swe::lock();
    planet_positions_with(&mut s, jd_ut, cfg, birth, include_outer)
}

/// [`planet_positions`] for a caller already holding the library.
pub fn planet_positions_with(s: &mut Swe, jd_ut: f64, cfg: &Config, birth: Option<&Birth>, include_outer: bool) -> Result<Positions> {
    if cfg.siddhanta == 1 {
        return sss_positions(s, jd_ut, cfg, birth);
    }
    let mut names: Vec<&'static str> = CLASSICAL_PLANETS.to_vec();
    if include_outer {
        names.extend(OUTER_PLANETS);
    }
    positions_of(s, jd_ut, cfg, birth, &names, true)
}

/// Some of [`planet_positions`]' bodies, each exactly as it computes them (every body is computed on its own): the
/// clocks that search the Sun's or the Moon's longitude need no others.
pub fn body_positions(s: &mut Swe, jd_ut: f64, cfg: &Config, names: &[&'static str]) -> Result<Positions> {
    positions_of(s, jd_ut, cfg, None, names, false)
}

/// One body of [`planet_positions`] (a graha, an outer planet, Rahu or Ketu), exactly as it computes it: what a search
/// reads at each moment (time_search.body_longitude's `planet_positions(jd, cfg, birth)[body]`).
pub fn body_place(s: &mut Swe, jd_ut: f64, cfg: &Config, birth: Option<&Birth>, name: &'static str) -> Result<Place> {
    let node = matches!(name, "Rahu" | "Ketu");
    if !node && planet_id(name) < 0 {
        return Err(Error::Internal(format!("KeyError: {}", py::repr_str(name))));
    }
    let names: &[&'static str] = if node { &[] } else { std::slice::from_ref(&name) };
    let out = positions_of(s, jd_ut, cfg, birth, names, node)?;
    Ok(out.into_iter().find(|(n, _)| *n == name).expect("the body asked for").1)
}

pub mod eclipse;
pub use eclipse::{next_eclipse, Eclipse};

fn positions_of(s: &mut Swe, jd_ut: f64, cfg: &Config, birth: Option<&Birth>, names: &[&'static str], nodes: bool) -> Result<Positions> {
    if cfg.siddhanta == 1 {
        // planet_positions(...)[name]: a body the model lacks (an outer planet) is a KeyError
        let all = sss_positions(s, jd_ut, cfg, birth)?;
        let mut want: Vec<&str> = names.to_vec();
        if nodes {
            want.extend(["Rahu", "Ketu"]);
        }
        return want
            .into_iter()
            .map(|n| all.iter().find(|p| p.0 == n).cloned().ok_or_else(|| Error::Internal(format!("KeyError: {}", py::repr_str(n)))))
            .collect();
    }
    let fr = Frame::new(s, jd_ut, cfg, birth, true)?;
    let mut ids: Vec<i32> = names.iter().map(|n| planet_id(n)).collect();
    if nodes {
        ids.push(node_id(cfg));
    }
    let rows = fr.rows(s, cfg, birth, &ids)?;
    let mut out: Positions = names.iter().zip(&rows).map(|(n, r)| (*n, fr.place(n, r))).collect();
    if nodes {
        let xx = rows[names.len()];
        out.push(("Rahu", fr.place("Rahu", &xx)));
        out.push(("Ketu", fr.place("Ketu", &xx)));
    }
    Ok(out)
}

/// The node the settings use (Settings > Grahas: mean or true).
pub fn node_id(cfg: &Config) -> i32 {
    if cfg.nodes == Nodes::Mean {
        swe::MEAN_NODE
    } else {
        swe::TRUE_NODE
    }
}

/// A body's number for the library: a graha's, an outer planet's, or the node's for Rahu and Ketu (-1: none).
pub fn body_id(name: &str, cfg: &Config) -> i32 {
    if matches!(name, "Rahu" | "Ketu") {
        node_id(cfg)
    } else {
        planet_id(name)
    }
}

/// What a moment's positions are reduced by (positions.py `planet_positions`, before its bodies): the position flags,
/// the ayanamsa and, once asked for, its rate a day (only the speeds need it); the topocentric place and the invariable
/// plane's sidereal mode, which are the library's state, set again before each body. A search that reads only
/// longitudes skips the rate, and the bodies of one moment share the frame: the same numbers, fewer computations (a
/// star's ayanamsa costs a star's position each time).
#[derive(Debug, Clone)]
pub struct Frame {
    pub jd_ut: f64,
    flags: i32,
    sp: Spec,
    ay: f64,
    ay_rate: Option<f64>,
    topo: Option<(f64, f64, f64)>,
    lon_east: Option<f64>,
}

impl Frame {
    /// A moment's frame: its ayanamsa, and its rate too with `rate`.
    pub fn new(s: &mut Swe, jd_ut: f64, cfg: &Config, birth: Option<&Birth>, rate: bool) -> Result<Frame> {
        if cfg.siddhanta == 1 {
            return Err(Error::NotPorted("the Sri Surya Siddhanta model"));
        }
        let mut topo = None;
        if cfg.topocentric {
            let b = birth.ok_or_else(|| Error::Value("topocentric positions need birth (lon/lat/altitude)".into()))?;
            s.set_topo(b.longitude_east, b.latitude, b.altitude_m);
            topo = Some((b.longitude_east, b.latitude, b.altitude_m));
        }
        let mut flags = calc_flags(cfg, jd_ut);
        let sp = spec(cfg)?;
        if !sp.computed() {
            // sidereal mode: mean equinox, like the ayanamsa it is reduced by; the true-equinox ayanamsas take true-equinox positions
            flags |= swe::FLG_NONUT;
        }
        let lon_east = birth.map(|b| b.longitude_east);
        let ay = if let Spec::StarPlane { ref star, target } = sp {
            // sidereal positions on the invariable plane, shifted by the star
            flags = (flags & !swe::FLG_NONUT) | swe::FLG_SIDEREAL;
            -plane_shift(s, jd_ut, cfg, star, target)?
        } else {
            ayanamsa_value(s, jd_ut, cfg, lon_east)?
        };
        let mut fr = Frame { jd_ut, flags, sp, ay, ay_rate: None, topo, lon_east };
        if rate {
            fr.rate(s, cfg)?;
        }
        Ok(fr)
    }

    fn star_plane(&self) -> bool {
        matches!(self.sp, Spec::StarPlane { .. })
    }

    pub fn has_rate(&self) -> bool {
        self.ay_rate.is_some()
    }

    /// The ayanamsa's motion a day (deg), computed the first time it is asked for.
    pub fn rate(&mut self, s: &mut Swe, cfg: &Config) -> Result<f64> {
        if let Some(r) = self.ay_rate {
            return Ok(r);
        }
        let jd = self.jd_ut;
        let r = match &self.sp {
            Spec::StarPlane { star, target } => plane_shift(s, jd - 0.5, cfg, star, *target)? - plane_shift(s, jd + 0.5, cfg, star, *target)?,
            _ => ayanamsa_value(s, jd + 0.5, cfg, self.lon_east)? - ayanamsa_value(s, jd - 0.5, cfg, self.lon_east)?, // deg/day
        };
        self.ay_rate = Some(r);
        Ok(r)
    }

    /// The library's rows of the bodies `ids` (see [`body_id`]) at the frame's moment, refraction applied.
    pub fn rows(&self, s: &mut Swe, cfg: &Config, birth: Option<&Birth>, ids: &[i32]) -> Result<Vec<[f64; 6]>> {
        if let Some((lon, lat, alt)) = self.topo {
            s.set_topo(lon, lat, alt); // nothing when the place is the one set
        }
        if self.star_plane() {
            s.set_sid_mode(SSY_PLANE, 0.0, 0.0);
        }
        let (jd_ut, flags, topo) = (self.jd_ut, self.flags, self.topo);
        let mut raw = with_delta_t(s, jd_ut, cfg, |s| ids.iter().map(|&id| calc(s, cfg, jd_ut, id, flags, topo)).collect::<Result<Vec<_>>>())?;
        if cfg.apparent_refraction && !cfg.true_positions && !self.star_plane() {
            let b = birth.ok_or_else(|| Error::Value("ApparentRefraction needs the birth place".into()))?;
            // the sidereal longitude goes to swe_azalt as if it were the ecliptic of date
            for row in raw.iter_mut() {
                let [lon, lat] = apparent_ecliptic(s, jd_ut, row[0] - self.ay, row[1], row[2], b);
                *row = [lon + self.ay, lat, row[2], row[3], row[4], row[5]];
            }
        }
        Ok(raw)
    }

    /// A body's place from its row (the node's for Rahu and Ketu), as planet_positions gives it. The frame has its rate.
    pub fn place(&self, name: &str, r: &[f64; 6]) -> Place {
        let ay_rate = self.ay_rate.expect("a frame with its rate");
        let pack = |lon_trop: f64, lat: f64, speed_trop: f64, dist: f64, lat_speed: f64, dist_speed: f64| {
            let lon = py::norm360(lon_trop - self.ay);
            let speed = speed_trop - ay_rate;
            Place { lon, lat, speed, retrograde: speed < 0.0, sign_index: py::index(lon, 30.0), deg_in_sign: py::rem(lon, 30.0), dist,
                    lat_speed, dist_speed }
        };
        if name == "Ketu" {
            pack(r[0] + 180.0, -r[1], r[3], r[2], -r[4], r[5])
        } else {
            pack(r[0], r[1], r[3], r[2], r[4], r[5])
        }
    }

    /// A body's longitude from its row: its place's, without the speed.
    pub fn lon(&self, name: &str, r: &[f64; 6]) -> f64 {
        py::norm360(if name == "Ketu" { r[0] + 180.0 } else { r[0] } - self.ay)
    }
}
