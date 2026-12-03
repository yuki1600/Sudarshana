//! The next solar or lunar eclipse (core_logic/ephemeris/points.py `next_eclipse`; the Swiss Ephemeris' own searches,
//! its documentation 5.2): anywhere on the Earth, or seen from a place.

use swisseph as swe;

use super::{planet_positions, Birth, Config};
use crate::error::{Error, Result};

/// An eclipse: its kind ("solar", "lunar"), its type (total, annular, partial, penumbral), its greatest moment, its
/// beginning and end (UT Julian days) and the Sun's, the Moon's and Rahu's longitudes at the greatest moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Eclipse {
    pub kind: &'static str,
    pub kind_of: &'static str,
    pub max_jd: f64,
    pub begin_jd: f64,
    pub end_jd: f64,
    pub sun_lon: f64,
    pub moon_lon: f64,
    pub rahu_lon: f64,
}

/// The next (`backward`: the last) eclipse of `kind` after `jd_ut`; with `birth`, one seen from that place. The
/// longitudes are `cfg`'s (the Python's default configuration when the caller gives none).
pub fn next_eclipse(jd_ut: f64, kind: &str, birth: Option<&Birth>, backward: bool, cfg: &Config) -> Result<Eclipse> {
    let (ret, tret, begin, end, kind) = {
        let mut s = swe::lock();
        let geo = birth.map(|b| [b.longitude_east, b.latitude, b.altitude_m]);
        let flag = swe::ephe_flag(jd_ut);
        match kind {
            "solar" => match geo {
                Some(g) => {
                    let (ret, tret, _) = s.sol_eclipse_when_loc(jd_ut, flag, g, backward)?;
                    (ret, tret, tret[1], tret[4], "solar")
                }
                None => {
                    let (ret, tret) = s.sol_eclipse_when_glob(jd_ut, flag, 0, backward)?;
                    (ret, tret, tret[2], tret[3], "solar")
                }
            },
            "lunar" => {
                let (ret, tret) = match geo {
                    Some(g) => {
                        let (ret, tret, _) = s.lun_eclipse_when_loc(jd_ut, flag, g, backward)?;
                        (ret, tret)
                    }
                    None => s.lun_eclipse_when(jd_ut, flag, 0, backward)?,
                };
                (ret, tret, tret[6], tret[7], "lunar") // the penumbral phase
            }
            _ => return Err(Error::Value("kind must be 'solar' or 'lunar'".into())),
        }
    };
    let types = [(swe::ECL_TOTAL, "total"), (swe::ECL_ANNULAR, "annular"), (swe::ECL_PARTIAL, "partial"), (swe::ECL_PENUMBRAL, "penumbral")];
    let kind_of = types.iter().find(|(bit, _)| ret & bit != 0).map_or("unknown", |t| t.1);
    let pos = planet_positions(tret[0], cfg, None, false)?;
    let lon = |n: &str| pos.iter().find(|(m, _)| *m == n).map_or(0.0, |(_, p)| p.lon);
    Ok(Eclipse { kind, kind_of, max_jd: tret[0], begin_jd: begin, end_jd: end, sun_lon: lon("Sun"), moon_lon: lon("Moon"), rahu_lon: lon("Rahu") })
}
