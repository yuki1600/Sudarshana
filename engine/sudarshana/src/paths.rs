//! Where the engine's files are: given once by whoever starts it (the web server from its own folders, the desktop
//! app from its bundle).

use std::sync::OnceLock;

#[derive(Debug, Clone, Default)]
pub struct Paths {
    /// the Swiss Ephemeris' .se1 files and sefstars.txt (webos/ephemeris/data)
    pub ephe: String,
    /// NASA JPL's DE442 for the Swiss Ephemeris, de442.eph (webos/ephemeris/jpl); used inside its span when there
    pub jpl: String,
    /// NASA JPL's DE442 kernel, de442.bsp, for Settings > Ephemeris "XALEN"
    pub kernel: String,
    /// the app's data folder (webos/data)
    pub data: String,
    /// the folder of the generated databases: places.db (webos/databases)
    pub databases: String,
    /// where the IANA zones' TZif files are, in the order to search them: the app's data/zoneinfo first (on the web,
    /// then the tzdata package the server's zoneinfo falls back on)
    pub zoneinfo: Vec<String>,
}

static PATHS: OnceLock<Paths> = OnceLock::new();

/// Say where the files are, once a process; later calls are ignored.
pub fn init(p: Paths) {
    swisseph::init(swisseph::Files { ephe_dir: p.ephe.clone(), jpl_dir: p.jpl.clone(), jpl_file: "de442.eph".into() });
    crate::zones::set_dirs(&p.zoneinfo);
    let _ = PATHS.set(p);
}

pub fn get() -> &'static Paths {
    static NONE: OnceLock<Paths> = OnceLock::new();
    PATHS.get().unwrap_or_else(|| NONE.get_or_init(Paths::default))
}
