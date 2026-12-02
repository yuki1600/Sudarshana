//! The chart the dasa systems and the yoga checks read (core_logic/dasa_systems/chart.py `JChart`): the rasi longitudes
//! of points 0 Lagna .. 9 Ketu and their signs in the 23 vargas of the chart tables, in that table's order.

use crate::ephemeris::Chart;
use crate::natal as N;

pub const POINTS: [&str; 10] = ["Lagna", "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];
/// The vargas of the chart tables (Key Info's 23 charts), in their order (dasa_systems.VARGAS).
pub const VARGA_NUMBER: [i64; 23] = [1, 9, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144];

/// The sign of a longitude in table varga `v` (D-2 the Uma-Shambhu hora, D-3 Parasara's, D-108 from the navamsa: the
/// natal_chart functions as dasa_systems.VARGAS calls them).
pub fn varga(v: usize, lon: f64) -> i64 {
    match VARGA_NUMBER[v] {
        1 => N::varga_d1(lon),
        9 => N::varga_d9(lon),
        2 => N::varga_d2(lon, true),
        3 => N::varga_d3(lon, false),
        4 => N::varga_d4(lon),
        5 => N::varga_d5(lon),
        6 => N::varga_d6(lon),
        7 => N::varga_d7(lon),
        8 => N::varga_d8(lon),
        10 => N::varga_d10(lon),
        11 => N::varga_d11(lon),
        12 => N::varga_d12(lon),
        16 => N::varga_d16(lon),
        20 => N::varga_d20(lon),
        24 => N::varga_d24(lon),
        27 => N::varga_d27(lon),
        30 => N::varga_d30(lon),
        40 => N::varga_d40(lon),
        45 => N::varga_d45(lon),
        60 => N::varga_d60(lon),
        81 => N::varga_d81(lon),
        108 => N::varga_d108(lon, true),
        _ => N::varga_d144(lon),
    }
}

/// JChart's longitudes and signs.
#[derive(Debug, Clone)]
pub struct JChart {
    /// rasi longitudes of points 0 Lagna .. 9 Ketu
    pub lons: [f64; 10],
    /// `signs[v][p]`: point p's sign in table varga v
    pub signs: Vec<[i64; 10]>,
}

impl JChart {
    pub fn new(ch: &Chart) -> JChart {
        Self::from_lons(std::array::from_fn(|p| if p == 0 { ch.lagna_lon } else { ch.lon(POINTS[p]) }))
    }

    /// From the rasi longitudes of points 0 Lagna .. 9 Ketu.
    pub fn from_lons(lons: [f64; 10]) -> JChart {
        let signs = (0..VARGA_NUMBER.len()).map(|v| lons.map(|x| varga(v, x))).collect();
        JChart { lons, signs }
    }

    /// server/settings.py `jchart`: the chart with the chosen varga schemes (the natal defaults when they are the default).
    pub fn with_options(ch: &Chart, opt: &crate::vargas::VargaOptions) -> crate::Result<JChart> {
        let mut jc = JChart::new(ch);
        if *opt != crate::vargas::VargaOptions::default() {
            jc.signs = crate::vargas::DIVISIONS
                .iter()
                .map(|&n| {
                    let mut row = [0i64; 10];
                    for (p, x) in jc.lons.iter().enumerate() {
                        row[p] = crate::vargas::varga_sign(*x, n, opt)?;
                    }
                    Ok(row)
                })
                .collect::<crate::Result<_>>()?;
        }
        Ok(jc)
    }

    /// The atmakaraka: the graha furthest in its sign (eight karakas, Rahu counted from the end of its sign).
    pub fn atmakaraka(&self) -> usize {
        let mut deg: Vec<f64> = self.lons[..9].iter().map(|&x| crate::py::rem(x, 30.0)).collect();
        deg[8] = 30.0 - deg[8];
        // max() keeps the first of equals
        let mut best = 1;
        for p in 2..9 {
            if deg[p] > deg[best] {
                best = p;
            }
        }
        best
    }
}
