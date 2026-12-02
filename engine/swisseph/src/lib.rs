//! The Swiss Ephemeris for the Rust engine: the C library compiled in (build.rs), its state behind one lock.
//!
//! The library keeps its state (ephemeris path, sidereal mode, topocentric place, user Delta-T) in globals, and the
//! engine answers requests on many threads. So every call goes through a [`Swe`], which holds the one lock while it
//! lives: set the state and compute under the same `Swe`, as the web app's Python does under `_SWE_LOCK`
//! (core_logic/ephemeris/config.py). Functions that never read the state (julday, revjul, day_of_week) are free.
//!
//! Each method mirrors the pyswisseph function of the same name, side effects included (rise_trans and the local
//! eclipse searches set the topocentric place first when their flags are topocentric), so a port of Python code calls
//! the same C with the same state.

use std::ffi::{c_char, c_int, CStr, CString};
use std::sync::{Mutex, MutexGuard, OnceLock};

// ---------------------------------------------------------------------------------------------------------------------
// Constants (swephexp.h)
// ---------------------------------------------------------------------------------------------------------------------

pub const SUN: i32 = 0;
pub const MOON: i32 = 1;
pub const MERCURY: i32 = 2;
pub const VENUS: i32 = 3;
pub const MARS: i32 = 4;
pub const JUPITER: i32 = 5;
pub const SATURN: i32 = 6;
pub const URANUS: i32 = 7;
pub const NEPTUNE: i32 = 8;
pub const PLUTO: i32 = 9;
pub const MEAN_NODE: i32 = 10;
pub const TRUE_NODE: i32 = 11;
pub const ECL_NUT: i32 = -1;

pub const FLG_JPLEPH: i32 = 1;
pub const FLG_SWIEPH: i32 = 2;
pub const FLG_MOSEPH: i32 = 4;
pub const FLG_HELCTR: i32 = 8;
pub const FLG_TRUEPOS: i32 = 16;
pub const FLG_J2000: i32 = 32;
pub const FLG_NONUT: i32 = 64;
pub const FLG_SPEED: i32 = 256;
pub const FLG_NOGDEFL: i32 = 512;
pub const FLG_NOABERR: i32 = 1024;
pub const FLG_EQUATORIAL: i32 = 2048;
pub const FLG_XYZ: i32 = 4096;
pub const FLG_RADIANS: i32 = 8192;
pub const FLG_BARYCTR: i32 = 16384;
pub const FLG_TOPOCTR: i32 = 32768;
pub const FLG_SIDEREAL: i32 = 65536;

pub const GREG_CAL: i32 = 1;
pub const JUL_CAL: i32 = 0;

pub const SIDM_FAGAN_BRADLEY: i32 = 0;
pub const SIDM_LAHIRI: i32 = 1;
pub const SIDM_DELUCE: i32 = 2;
pub const SIDM_RAMAN: i32 = 3;
pub const SIDM_USHASHASHI: i32 = 4;
pub const SIDM_KRISHNAMURTI: i32 = 5;
pub const SIDM_DJWHAL_KHUL: i32 = 6;
pub const SIDM_YUKTESHWAR: i32 = 7;
pub const SIDM_JN_BHASIN: i32 = 8;
pub const SIDM_ALDEBARAN_15TAU: i32 = 14;
pub const SIDM_HIPPARCHOS: i32 = 15;
pub const SIDM_SASSANIAN: i32 = 16;
pub const SIDM_GALCENT_0SAG: i32 = 17;
pub const SIDM_USER: i32 = 255;
pub const SIDBIT_SSY_PLANE: i32 = 512;

pub const ECL2HOR: i32 = 0;
pub const EQU2HOR: i32 = 1;
pub const HOR2ECL: i32 = 0;
pub const HOR2EQU: i32 = 1;
pub const TRUE_TO_APP: i32 = 0;
pub const APP_TO_TRUE: i32 = 1;

pub const CALC_RISE: i32 = 1;
pub const CALC_SET: i32 = 2;
pub const CALC_MTRANSIT: i32 = 4;
pub const CALC_ITRANSIT: i32 = 8;
pub const BIT_DISC_CENTER: i32 = 256;
pub const BIT_DISC_BOTTOM: i32 = 8192;
pub const BIT_GEOCTR_NO_ECL_LAT: i32 = 128;
pub const BIT_NO_REFRACTION: i32 = 512;
pub const BIT_CIVIL_TWILIGHT: i32 = 1024;
pub const BIT_NAUTIC_TWILIGHT: i32 = 2048;
pub const BIT_ASTRO_TWILIGHT: i32 = 4096;
pub const BIT_FIXED_DISC_SIZE: i32 = 16384;
pub const BIT_HINDU_RISING: i32 = BIT_DISC_CENTER | BIT_NO_REFRACTION | BIT_GEOCTR_NO_ECL_LAT;

pub const ECL_CENTRAL: i32 = 1;
pub const ECL_NONCENTRAL: i32 = 2;
pub const ECL_TOTAL: i32 = 4;
pub const ECL_ANNULAR: i32 = 8;
pub const ECL_PARTIAL: i32 = 16;
pub const ECL_ANNULAR_TOTAL: i32 = 32;
pub const ECL_PENUMBRAL: i32 = 64;
pub const ECL_ALLTYPES_SOLAR: i32 = ECL_CENTRAL | ECL_NONCENTRAL | ECL_TOTAL | ECL_ANNULAR | ECL_PARTIAL | ECL_ANNULAR_TOTAL;
pub const ECL_ALLTYPES_LUNAR: i32 = ECL_TOTAL | ECL_PARTIAL | ECL_PENUMBRAL;
pub const ECL_VISIBLE: i32 = 128;
pub const ECL_MAX_VISIBLE: i32 = 256;

/// The Moon's tidal acceleration of DE440, DE441 and DE442 ("/cy^2).
pub const TIDAL_DE441: f64 = -25.936;
/// swe_set_delta_t_userdef(DELTAT_AUTOMATIC) goes back to the library's own Delta-T.
pub const DELTAT_AUTOMATIC: f64 = -1e-10;

const MAX_STNAME: usize = 256; // SE_MAX_STNAME

// ---------------------------------------------------------------------------------------------------------------------
// The C functions
// ---------------------------------------------------------------------------------------------------------------------

mod ffi {
    use std::ffi::{c_char, c_int};
    extern "C" {
        pub fn swe_version(s: *mut c_char) -> *mut c_char;
        pub fn swe_set_ephe_path(path: *const c_char);
        pub fn swe_set_jpl_file(fname: *const c_char);
        pub fn swe_set_tid_acc(t_acc: f64);
        pub fn swe_set_delta_t_userdef(dt: f64);
        pub fn swe_set_sid_mode(sid_mode: i32, t0: f64, ayan_t0: f64);
        pub fn swe_set_topo(geolon: f64, geolat: f64, geoalt: f64);
        pub fn swe_calc_ut(tjd_ut: f64, ipl: i32, iflag: i32, xx: *mut f64, serr: *mut c_char) -> i32;
        pub fn swe_fixstar_ut(star: *mut c_char, tjd_ut: f64, iflag: i32, xx: *mut f64, serr: *mut c_char) -> i32;
        pub fn swe_get_ayanamsa(tjd_et: f64) -> f64;
        pub fn swe_get_ayanamsa_ut(tjd_ut: f64) -> f64;
        pub fn swe_deltat_ex(tjd: f64, iflag: i32, serr: *mut c_char) -> f64;
        pub fn swe_julday(year: c_int, month: c_int, day: c_int, hour: f64, gregflag: c_int) -> f64;
        pub fn swe_revjul(jd: f64, gregflag: c_int, year: *mut c_int, month: *mut c_int, day: *mut c_int, hour: *mut f64);
        pub fn swe_day_of_week(jd: f64) -> c_int;
        pub fn swe_houses(tjd_ut: f64, geolat: f64, geolon: f64, hsys: c_int, cusps: *mut f64, ascmc: *mut f64) -> c_int;
        pub fn swe_houses_armc(armc: f64, geolat: f64, eps: f64, hsys: c_int, cusps: *mut f64, ascmc: *mut f64) -> c_int;
        pub fn swe_sidtime(tjd_ut: f64) -> f64;
        pub fn swe_rise_trans(tjd_ut: f64, ipl: i32, starname: *mut c_char, epheflag: i32, rsmi: i32, geopos: *mut f64,
                              atpress: f64, attemp: f64, tret: *mut f64, serr: *mut c_char) -> i32;
        pub fn swe_azalt(tjd_ut: f64, calc_flag: i32, geopos: *mut f64, atpress: f64, attemp: f64, xin: *mut f64, xaz: *mut f64);
        pub fn swe_azalt_rev(tjd_ut: f64, calc_flag: i32, geopos: *mut f64, xin: *mut f64, xout: *mut f64);
        pub fn swe_refrac(inalt: f64, atpress: f64, attemp: f64, calc_flag: i32) -> f64;
        pub fn swe_sol_eclipse_when_loc(tjd_start: f64, ifl: i32, geopos: *mut f64, tret: *mut f64, attr: *mut f64,
                                        backward: i32, serr: *mut c_char) -> i32;
        pub fn swe_sol_eclipse_when_glob(tjd_start: f64, ifl: i32, ifltype: i32, tret: *mut f64, backward: i32,
                                         serr: *mut c_char) -> i32;
        pub fn swe_lun_eclipse_when(tjd_start: f64, ifl: i32, ifltype: i32, tret: *mut f64, backward: i32, serr: *mut c_char) -> i32;
        pub fn swe_lun_eclipse_when_loc(tjd_start: f64, ifl: i32, geopos: *mut f64, tret: *mut f64, attr: *mut f64,
                                        backward: i32, serr: *mut c_char) -> i32;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------------------------------------------------

/// A Swiss Ephemeris error, with the library's message (pyswisseph raises `swisseph.Error` with the same text).
#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn message(buf: &[c_char; 256]) -> String {
    // SAFETY: the library writes a NUL-terminated string into serr (at most 255 characters)
    unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned()
}

fn cstring(s: &str) -> CString {
    CString::new(s.replace('\0', "")).expect("no NUL left")
}

// ---------------------------------------------------------------------------------------------------------------------
// The lock, and the files it opens with
// ---------------------------------------------------------------------------------------------------------------------

/// Where the ephemeris files are: the Swiss Ephemeris' .se1 files and sefstars.txt, and the folder of JPL's DE442
/// binary file (used inside its span, when it is there).
#[derive(Debug, Clone)]
pub struct Files {
    pub ephe_dir: String,
    pub jpl_dir: String,
    pub jpl_file: String,
}

struct State {
    opened: bool,
}

static STATE: Mutex<State> = Mutex::new(State { opened: false });
static FILES: OnceLock<Files> = OnceLock::new();
static JPL_SPAN: OnceLock<Option<(f64, f64)>> = OnceLock::new();

/// Say where the files are, once a process (later calls are ignored: the library's files stay open).
pub fn init(files: Files) {
    let _ = FILES.set(files);
}

/// The files given to [`init`].
pub fn files() -> Option<&'static Files> {
    FILES.get()
}

/// The first and last Julian day (TDB) of JPL's DE442 binary file (its record 1), or None when it is not there.
pub fn jpl_span() -> Option<(f64, f64)> {
    let f = FILES.get()?; // before init(): nothing to read, and nothing kept
    *JPL_SPAN.get_or_init(|| {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = std::fs::File::open(std::path::Path::new(&f.jpl_dir).join(&f.jpl_file)).ok()?;
        // after the title (252 bytes) and the 400 constant names (6 each): start, end, span
        file.seek(SeekFrom::Start(2652)).ok()?;
        let mut b = [0u8; 16];
        file.read_exact(&mut b).ok()?;
        Some((f64::from_le_bytes(b[..8].try_into().ok()?), f64::from_le_bytes(b[8..].try_into().ok()?)))
    })
}

/// The library's data at `jd`: JPL's DE442 file inside its span, kept a day off its ends for light-time and speeds;
/// the .se1 files outside it (where JPLEPH would fall back to the Moshier model). config.py `_ephe_flag`.
pub fn ephe_flag(jd: f64) -> i32 {
    match jpl_span() {
        Some((a, b)) if a + 1.0 <= jd && jd <= b - 1.0 => FLG_JPLEPH,
        _ => FLG_SWIEPH,
    }
}

/// The Swiss Ephemeris, locked: one at a time in the process.
pub struct Swe {
    _guard: MutexGuard<'static, State>,
}

/// Wait for the library and take it. The first taker opens the files as config.py `_require_swe` does: the path (the
/// .se1 folder, then JPL's), JPL's file when it is there, and DE441's tidal acceleration, which Delta-T before 1955
/// rests on (left automatic, the library would take it from the last file it read).
pub fn lock() -> Swe {
    let mut g = match STATE.lock() {
        Ok(g) => g,
        Err(poisoned) => {
            // a panic while the library was held (caught at the API boundary): it may have left a user Delta-T set
            unsafe { ffi::swe_set_delta_t_userdef(DELTAT_AUTOMATIC) };
            STATE.clear_poison();
            poisoned.into_inner()
        }
    };
    if !g.opened {
        if let Some(f) = FILES.get() {
            let path = cstring(&format!("{};{}", f.ephe_dir, f.jpl_dir));
            // SAFETY: valid NUL-terminated strings; the library copies them
            unsafe { ffi::swe_set_ephe_path(path.as_ptr()) };
            if jpl_span().is_some() {
                let name = cstring(&f.jpl_file);
                unsafe { ffi::swe_set_jpl_file(name.as_ptr()) };
            }
            unsafe { ffi::swe_set_tid_acc(TIDAL_DE441) };
        }
        g.opened = true;
    }
    Swe { _guard: g }
}

/// The library's version ("2.10.03").
pub fn version() -> String {
    let mut buf = [0 as c_char; 256];
    // SAFETY: the library writes at most a short version string
    unsafe { ffi::swe_version(buf.as_mut_ptr()) };
    message(&buf)
}

/// Julian day of a calendar date and decimal hour (UT); `gregorian` false for the Julian calendar.
pub fn julday(year: i32, month: i32, day: i32, hour: f64, gregorian: bool) -> f64 {
    // SAFETY: pure arithmetic, no state
    unsafe { ffi::swe_julday(year, month, day, hour, if gregorian { GREG_CAL } else { JUL_CAL }) }
}

/// The calendar date and decimal hour of a Julian day.
pub fn revjul(jd: f64, gregorian: bool) -> (i32, i32, i32, f64) {
    let (mut y, mut m, mut d, mut h) = (0, 0, 0, 0.0);
    // SAFETY: pure arithmetic into the four outputs
    unsafe { ffi::swe_revjul(jd, if gregorian { GREG_CAL } else { JUL_CAL }, &mut y, &mut m, &mut d, &mut h) };
    (y, m, d, h)
}

/// 0 Monday .. 6 Sunday.
pub fn day_of_week(jd: f64) -> i32 {
    // SAFETY: pure arithmetic
    unsafe { ffi::swe_day_of_week(jd) }
}

impl Swe {
    pub fn set_delta_t_userdef(&mut self, dt: f64) {
        unsafe { ffi::swe_set_delta_t_userdef(dt) }
    }

    pub fn set_tid_acc(&mut self, acc: f64) {
        unsafe { ffi::swe_set_tid_acc(acc) }
    }

    pub fn set_sid_mode(&mut self, mode: i32, t0: f64, ayan_t0: f64) {
        unsafe { ffi::swe_set_sid_mode(mode, t0, ayan_t0) }
    }

    pub fn set_topo(&mut self, lon: f64, lat: f64, alt: f64) {
        unsafe { ffi::swe_set_topo(lon, lat, alt) }
    }

    /// (lon, lat, distance, and their speeds), and the flags the library used.
    pub fn calc_ut(&mut self, jd_ut: f64, body: i32, flags: i32) -> Result<([f64; 6], i32), Error> {
        let mut xx = [0.0; 6];
        let mut err = [0 as c_char; 256];
        // SAFETY: xx holds 6 doubles and err 256 characters, as the library requires
        let ret = unsafe { ffi::swe_calc_ut(jd_ut, body, flags, xx.as_mut_ptr(), err.as_mut_ptr()) };
        if ret < 0 {
            return Err(Error(format!("swisseph.calc_ut: {}", message(&err))));
        }
        Ok((xx, ret))
    }

    /// A fixed star's place (by name, ",bayer" or catalogue number as sefstars.txt has it), the name it found, the flags.
    pub fn fixstar_ut(&mut self, star: &str, jd_ut: f64, flags: i32) -> Result<([f64; 6], String, i32), Error> {
        let mut st = [0 as c_char; MAX_STNAME * 2 + 1];
        for (i, b) in star.bytes().take(MAX_STNAME * 2).enumerate() {
            st[i] = b as c_char;
        }
        let mut xx = [0.0; 6];
        let mut err = [0 as c_char; 256];
        // SAFETY: st is the buffer of SE_MAX_STNAME*2+1 the library writes the full name into
        let ret = unsafe { ffi::swe_fixstar_ut(st.as_mut_ptr(), jd_ut, flags, xx.as_mut_ptr(), err.as_mut_ptr()) };
        if ret < 0 {
            return Err(Error(format!("swisseph.fixstar_ut: {}", message(&err))));
        }
        let name = unsafe { CStr::from_ptr(st.as_ptr()) }.to_string_lossy().into_owned();
        Ok((xx, name, ret))
    }

    /// The ayanamsa of the sidereal mode at `jd_et` (pyswisseph's get_ayanamsa: the ET function).
    pub fn get_ayanamsa(&mut self, jd_et: f64) -> f64 {
        unsafe { ffi::swe_get_ayanamsa(jd_et) }
    }

    pub fn get_ayanamsa_ut(&mut self, jd_ut: f64) -> f64 {
        unsafe { ffi::swe_get_ayanamsa_ut(jd_ut) }
    }

    /// Delta-T (days) at `jd` for the ephemeris of `flags`; the user-defined one when set.
    pub fn deltat_ex(&mut self, jd: f64, flags: i32) -> Result<f64, Error> {
        let mut err = [0 as c_char; 256];
        let dt = unsafe { ffi::swe_deltat_ex(jd, flags, err.as_mut_ptr()) };
        let msg = message(&err);
        if !msg.is_empty() {
            // as pyswisseph: any message is an error (a missing file, for one)
            return Err(Error(format!("swisseph.deltat_ex: {msg}")));
        }
        Ok(dt)
    }

    /// The twelve cusps and eight points (asc, mc, armc, vertex, equatorial asc, co-asc Koch, co-asc Munkasey, polar asc)
    /// of house system `hsys` ('P', 'O' ...), as pyswisseph's houses.
    pub fn houses(&mut self, jd_ut: f64, lat: f64, lon: f64, hsys: u8) -> Result<([f64; 12], [f64; 8]), Error> {
        let (mut cusps, mut ascmc) = ([0.0; 37], [0.0; 10]);
        let ret = unsafe { ffi::swe_houses(jd_ut, lat, lon, hsys as c_int, cusps.as_mut_ptr(), ascmc.as_mut_ptr()) };
        if ret < 0 {
            return Err(Error("swisseph.houses: error".into()));
        }
        Ok((cusps[1..13].try_into().unwrap(), ascmc[..8].try_into().unwrap()))
    }

    pub fn houses_armc(&mut self, armc: f64, lat: f64, eps: f64, hsys: u8) -> Result<([f64; 12], [f64; 8]), Error> {
        let (mut cusps, mut ascmc) = ([0.0; 37], [0.0; 10]);
        let ret = unsafe { ffi::swe_houses_armc(armc, lat, eps, hsys as c_int, cusps.as_mut_ptr(), ascmc.as_mut_ptr()) };
        if ret < 0 {
            return Err(Error("swisseph.houses_armc: error".into()));
        }
        Ok((cusps[1..13].try_into().unwrap(), ascmc[..8].try_into().unwrap()))
    }

    /// Greenwich sidereal time (hours).
    pub fn sidtime(&mut self, jd_ut: f64) -> f64 {
        unsafe { ffi::swe_sidtime(jd_ut) }
    }

    /// The next rise, set or transit after `jd_ut` of `body` (or the star `star`): (the library's result, -2 for a
    /// circumpolar body, and the moments). With FLG_TOPOCTR it sets the topocentric place to `geopos` first, as pyswisseph.
    #[allow(clippy::too_many_arguments)]
    pub fn rise_trans(&mut self, jd_ut: f64, body: i32, star: Option<&str>, rsmi: i32, geopos: [f64; 3], press: f64,
                      temp: f64, flags: i32) -> Result<(i32, [f64; 10]), Error> {
        let mut st = [0 as c_char; MAX_STNAME * 2 + 1];
        if let Some(s) = star {
            for (i, b) in s.bytes().take(MAX_STNAME * 2).enumerate() {
                st[i] = b as c_char;
            }
        }
        let mut geo = geopos;
        let mut tret = [0.0; 10];
        let mut err = [0 as c_char; 256];
        if flags & FLG_TOPOCTR != 0 {
            unsafe { ffi::swe_set_topo(geo[0], geo[1], geo[2]) };
        }
        let ret = unsafe {
            // an empty name is no star, as pyswisseph passes it
            ffi::swe_rise_trans(jd_ut, body, st.as_mut_ptr(), flags, rsmi, geo.as_mut_ptr(), press, temp, tret.as_mut_ptr(),
                                err.as_mut_ptr())
        };
        if ret == -1 {
            return Err(Error(format!("swisseph.rise_trans: {}", message(&err))));
        }
        Ok((ret, tret))
    }

    /// (azimuth, true altitude, apparent altitude) of an ecliptic or equatorial place.
    pub fn azalt(&mut self, jd_ut: f64, flag: i32, geopos: [f64; 3], press: f64, temp: f64, xin: [f64; 3]) -> [f64; 3] {
        let (mut geo, mut x, mut out) = (geopos, xin, [0.0; 3]);
        unsafe { ffi::swe_azalt(jd_ut, flag, geo.as_mut_ptr(), press, temp, x.as_mut_ptr(), out.as_mut_ptr()) };
        out
    }

    /// The ecliptic or equatorial place of (azimuth, true altitude).
    pub fn azalt_rev(&mut self, jd_ut: f64, flag: i32, geopos: [f64; 3], xin: [f64; 2]) -> [f64; 2] {
        let (mut geo, mut x, mut out) = (geopos, [xin[0], xin[1], 0.0], [0.0; 3]);
        unsafe { ffi::swe_azalt_rev(jd_ut, flag, geo.as_mut_ptr(), x.as_mut_ptr(), out.as_mut_ptr()) };
        [out[0], out[1]]
    }

    pub fn refrac(&mut self, alt: f64, press: f64, temp: f64, flag: i32) -> f64 {
        unsafe { ffi::swe_refrac(alt, press, temp, flag) }
    }

    /// The next solar eclipse seen from `geopos` (with FLG_TOPOCTR the topocentric place is set first, as pyswisseph).
    pub fn sol_eclipse_when_loc(&mut self, jd: f64, flags: i32, geopos: [f64; 3], backward: bool)
                                -> Result<(i32, [f64; 10], [f64; 20]), Error> {
        let (mut geo, mut tret, mut attr, mut err) = (geopos, [0.0; 10], [0.0; 20], [0 as c_char; 256]);
        if flags & FLG_TOPOCTR != 0 {
            unsafe { ffi::swe_set_topo(geo[0], geo[1], geo[2]) };
        }
        let ret = unsafe {
            ffi::swe_sol_eclipse_when_loc(jd, flags, geo.as_mut_ptr(), tret.as_mut_ptr(), attr.as_mut_ptr(), backward as i32,
                                          err.as_mut_ptr())
        };
        if ret < 0 {
            return Err(Error(format!("swisseph.sol_eclipse_when_loc: {}", message(&err))));
        }
        Ok((ret, tret, attr))
    }

    /// The next solar eclipse anywhere, of the types `kind` (0: any).
    pub fn sol_eclipse_when_glob(&mut self, jd: f64, flags: i32, kind: i32, backward: bool) -> Result<(i32, [f64; 10]), Error> {
        let (mut tret, mut err) = ([0.0; 10], [0 as c_char; 256]);
        let ret = unsafe { ffi::swe_sol_eclipse_when_glob(jd, flags, kind, tret.as_mut_ptr(), backward as i32, err.as_mut_ptr()) };
        if ret < 0 {
            return Err(Error(format!("swisseph.sol_eclipse_when_glob: {}", message(&err))));
        }
        Ok((ret, tret))
    }

    /// The next lunar eclipse, of the types `kind` (0: any).
    pub fn lun_eclipse_when(&mut self, jd: f64, flags: i32, kind: i32, backward: bool) -> Result<(i32, [f64; 10]), Error> {
        let (mut tret, mut err) = ([0.0; 10], [0 as c_char; 256]);
        let ret = unsafe { ffi::swe_lun_eclipse_when(jd, flags, kind, tret.as_mut_ptr(), backward as i32, err.as_mut_ptr()) };
        if ret < 0 {
            return Err(Error(format!("swisseph.lun_eclipse_when: {}", message(&err))));
        }
        Ok((ret, tret))
    }

    /// The next lunar eclipse seen from `geopos` (with FLG_TOPOCTR the topocentric place is set first, as pyswisseph).
    pub fn lun_eclipse_when_loc(&mut self, jd: f64, flags: i32, geopos: [f64; 3], backward: bool)
                                -> Result<(i32, [f64; 10], [f64; 20]), Error> {
        let (mut geo, mut tret, mut attr, mut err) = (geopos, [0.0; 10], [0.0; 20], [0 as c_char; 256]);
        if flags & FLG_TOPOCTR != 0 {
            unsafe { ffi::swe_set_topo(geo[0], geo[1], geo[2]) };
        }
        let ret = unsafe {
            ffi::swe_lun_eclipse_when_loc(jd, flags, geo.as_mut_ptr(), tret.as_mut_ptr(), attr.as_mut_ptr(), backward as i32,
                                          err.as_mut_ptr())
        };
        if ret < 0 {
            return Err(Error(format!("swisseph.lun_eclipse_when_loc: {}", message(&err))));
        }
        Ok((ret, tret, attr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_the_one_pyswisseph_bundles() {
        assert_eq!(version(), "2.10.03");
    }

    #[test]
    fn julday_round_trips() {
        let jd = julday(2000, 1, 1, 12.0, true);
        assert_eq!(jd, 2451545.0);
        assert_eq!(revjul(jd, true), (2000, 1, 1, 12.0));
        assert_eq!(day_of_week(jd), 5); // a Saturday
    }

    #[test]
    fn moshier_sun_without_files() {
        // no init(): the built-in Moshier model still answers
        let mut s = lock();
        let (x, _) = s.calc_ut(2451545.0, SUN, FLG_MOSEPH | FLG_SPEED).unwrap();
        assert!((x[0] - 280.37).abs() < 0.1, "{x:?}");
        assert!((x[3] - 1.019).abs() < 0.01);
    }
}
