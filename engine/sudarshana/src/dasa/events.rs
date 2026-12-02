//! The dasas of a derived chart (core_logic/dasa_systems/events.py; server/modes.py `fit_dasa`): a return, a pravesha
//! or another event chart, whose dasa is scaled to fill the chart's span (a convention; docs/SOURCES.md section 9.1),
//! and the Tajaka charts' seeds from the natal chart.

use serde_json::{Map, Value};

use super::catalogue::{self, build_with, builder, flag, Extra};
use super::{rasi, Clock, DasaChart, Period};
use crate::ephemeris::{Birth, Config};
use crate::error::{Error, Result};
use crate::py;
use crate::settings::Settings;

/// modes.TAJAKA, PRAVESHA, OTHER: the chart kinds of `event_year_definition`
pub const TAJAKA: i64 = 1;
pub const PRAVESHA: i64 = 2;
pub const OTHER: i64 = 5;

/// How the dasas of a derived chart fit into its span (service.EventIn, a mode's `event` sent back unchanged).
#[derive(Debug, Clone)]
pub struct Event {
    pub kind: i64,
    pub name: String,
    pub span_days: f64,
    /// Tajaka: the years, months .. after birth
    pub counts: Vec<i64>,
}

/// The year definition used while a dasa is fitted into an event span: SpecialYearForTajaka forces 3, the true
/// sidereal solar year, for a Tajaka chart and an other chart whose name has "Sol"; SpecialYearForTP 4, the 360-tithi
/// year, for a Tithi Pravesha and an other chart whose name has "Lun" or "Moon".
pub fn event_year_definition(definition: i64, kind: i64, name: &str, special_year_tajaka: bool, special_year_tp: bool) -> i64 {
    let mut d = definition;
    if special_year_tajaka && kind == TAJAKA {
        d = 3;
    }
    if special_year_tp && kind == PRAVESHA {
        d = 4;
    }
    if special_year_tajaka && kind == OTHER && name.contains("Sol") {
        d = 3;
    }
    if special_year_tp && kind == OTHER && (name.contains("Lun") || name.contains("Moon")) {
        d = 4;
    }
    d
}

/// The dasa years (of the clock's definition) that fill `span_days` from birth: y += (span - days(y)) / nominal
/// length, at most 500 steps, to 1 s.
fn years_in_span(span_days: f64, clock: &Clock, days_per_year: f64) -> Result<f64> {
    let birth = clock.date(0.0)?;
    let mut y = 0.0;
    for _ in 0..500 {
        let days = (clock.date(y)?.minus(&birth) as f64 / 1e6) / 86400.0;
        if (days - span_days).abs() <= 1.0 / 86400.0 {
            break;
        }
        y += (span_days - days) / days_per_year;
    }
    Ok(y)
}

/// Every period scaled so the whole dasa (`total_years`) fills `span_days`.
fn fitted_to_span(clock: Clock, span_days: f64, total_years: f64) -> Result<Clock> {
    if total_years == 0.0 {
        return Err(Error::Internal("ZeroDivisionError: float division by zero".into()));
    }
    let k = years_in_span(span_days, &clock, 365.24219)? / total_years;
    Ok(Clock::Scaled(Box::new(clock), k))
}

/// The years each builder's dasa runs (EVENT_YEARS; 120 unless listed), or a first cycle's (EVENT_CYCLE).
fn event_years(key: &str, mds: &[Period], kw: &Map<String, Value>) -> f64 {
    let k = builder(key);
    let cycle = match k {
        "trikona_dasa" | "chara_parasara_dasa" | "mandooka_knrao_dasa" => Some(12),
        "kalachakra_dasa" => Some(9),
        _ => None,
    };
    if k == "drig_dasa" {
        return if flag(kw, "parasara", true) { 96.0 } else { 120.0 };
    }
    if k == "karaka_dasa" {
        return 6.0 * mds.len() as f64;
    }
    if let Some(n) = cycle {
        return py::sum(mds.iter().take(n).map(|m| m.years));
    }
    match k {
        "yogini" | "shattrimsa" | "tithi_yogini_dasa" => 36.0,
        "dwisaptati" => 72.0,
        "dwadasottari" => 112.0,
        "chaturaseeti" | "karana_chaturaseeti_dasa" => 84.0,
        "sataabdika" | "saptarshi_dasa" => 100.0,
        "shodasottari" => 116.0,
        "panchottari" => 105.0,
        "ashtottari" | "tithi_ashtottari_dasa" | "shoola_dasa" | "navamsa_dasa" | "varnada_dasa" => 108.0,
        "shashtihayani" => 60.0,
        "sudarsana_chakra_dasa" => 12.0,
        "niryaana_shoola_dasa" | "sthira_dasa" | "mandooka_d11_dasa" => 96.0,
        _ => 120.0,
    }
}

/// Tajaka charts with the natal seeds (the default): the nakshatra dasas take the natal chart moved on by the years.
const TAJAKA_NATAL: [&str; 17] = ["vimsottari_dasa", "yogini", "dwisaptati", "shattrimsa", "dwadasottari", "chaturaseeti", "sataabdika",
                                  "shodasottari", "panchottari", "ashtottari", "shashtihayani", "saptarshi_dasa", "tithi_ashtottari_dasa",
                                  "tithi_yogini_dasa", "yoga_vimsottari_dasa", "karana_chaturaseeti_dasa", "rasi_bhukta_vimsottari_dasa"];
/// .. the rasi dasas the Tajaka chart with the Muntha's sign in place of the lagna's
const TAJAKA_MUNTHA: [&str; 14] = ["narayana_dasa", "lagnamsaka_dasa", "drig_dasa", "lagna_kendradi_rasi_dasa", "trikona_dasa",
                                   "chara_knrao_dasa", "chara_rangacharya_dasa", "yogardha_dasa", "paryaya_dasa", "shoola_dasa",
                                   "niryaana_shoola_dasa", "mandooka_d11_dasa", "mandooka_knrao_dasa", "navamsa_dasa"];

/// .. and these a natal point's sign counted from the Muntha as the lagna's (TAJAKA_POINT).
fn tajaka_point(k: &str, natal: &DasaChart) -> Option<usize> {
    match k {
        "ak_kendradi_rasi_dasa" => Some(natal.jc.atmakaraka()),
        "brahma_dasa" | "sthira_dasa" => Some(rasi::brahma_planet(natal)),
        _ => None,
    }
}

/// event_dasa: as for a birth chart, but Karana Chaturaseeti lists 8 periods and Sudasa cuts its first period by the
/// natal Sree Lagna.
fn event_dasa(key: &str, jc: &DasaChart, clock: &Clock, natal: Option<&DasaChart>, kw: &Map<String, Value>, mut x: Extra) -> Result<Vec<Period>> {
    let k = builder(key);
    if k == "karana_chaturaseeti_dasa" {
        x.event = true;
    }
    if k == "sudasa" {
        if let Some(n) = natal {
            x.sl_lon = Some(n.special("Sree_Lagna"));
        }
    }
    build_with(key, jc, clock, kw, &x)
}

/// tajika.muntha_position's signs, as fit_dasa asks for them (no start years, no lords' signs): the Muntha's sign in
/// each varga table.
fn muntha_signs(ref_lon: f64, ref_signs: &[i64], counts: &[i64], method: i64) -> Result<Vec<i64>> {
    match method {
        0 => Ok(vec![((ref_lon * 0.03333333333333333) as i64).rem_euclid(12); ref_signs.len()]),
        1 => {
            let total: i64 = counts.iter().sum();
            Ok(ref_signs.iter().map(|s| (s + total).rem_euclid(12)).collect())
        }
        _ => {
            let Some(first) = counts.first() else { return Err(Error::Value("list index out of range".into())) };
            if counts.len() > 1 {
                return Err(Error::Internal("TypeError: 'NoneType' object is not callable".into()));
            }
            Ok(ref_signs.iter().map(|s| (s + first).rem_euclid(12)).collect())
        }
    }
}

/// modes.EVENT_VIEW: the periods an event chart's view shows of these dasas (all of the others).
fn event_view(key: &str) -> Option<usize> {
    match key {
        "yogini_dasa" | "shat_trimsa_sama_dasa" | "tithi_yogini_dasa_of_janma_tithi" => Some(8),
        "saptarshi_nakshatra_dasa" => Some(10),
        "chara_dasa_of_d_1" => Some(12),
        _ => None,
    }
}

/// Dasas of a mundane chart with DasaSeshamInMundaneCharts off: the first period is not cut to its balance, so every
/// period moves on by the part that had run.
fn without_sesham(mds: &mut [Period], clock: &Clock) -> Result<()> {
    let Some(shift) = mds.first().map(|p| p.t) else { return Ok(()) };
    fn mv(ps: &mut [Period], shift: f64, clock: &Clock) -> Result<()> {
        for p in ps {
            p.t -= shift;
            p.start = clock.date(p.t)?;
            p.end = clock.date(p.t + p.years)?;
            if let Some(ads) = p.antardasas.as_mut() {
                mv(ads, shift, clock)?;
            }
        }
        Ok(())
    }
    mv(mds, shift, clock)
}

/// modes.fit_dasa: dasa `key` of a derived chart `event` (its birth `birth`) beside the natal chart: (the clock of its
/// dates, its periods, the year definition, its options). Each period is scaled so the whole dasa fills the span;
/// Tajaka charts take their seeds from the natal chart.
pub fn fit_dasa(key: &str, event: &DasaChart, natal: &DasaChart, birth: &Birth, cfg: &Config, s: &Settings, ev: &Event)
                -> Result<(Clock, Vec<Period>, i64, Map<String, Value>)> {
    let kw = catalogue::options(key, s);
    let k = builder(key);
    let base = Extra { past_table: matches!(k, "ashtottari" | "shashtihayani"), ..Extra::default() };
    let seed = s.per_dasa.get(key).and_then(|p| p.get("tajaka_seed")).cloned().unwrap_or_else(|| Value::String("default".into()));
    let seed = seed.as_str();
    let tajaka = ev.kind == TAJAKA;
    let own_seed = tajaka && (seed == Some("event") || (seed == Some("natal") && TAJAKA_NATAL.contains(&k)));
    let muntha = if tajaka && !own_seed {
        let ref_signs: Vec<i64> = natal.jc.signs.iter().map(|v| v[0]).collect();
        muntha_signs(natal.jc.lons[0], &ref_signs, &ev.counts, s.int("muntha_method"))?
    } else {
        Vec::new()
    };
    let build = |clock: &Clock| -> Result<Vec<Period>> {
        if tajaka && seed == Some("event") {
            // not from the natal chart: the Tajaka chart's own seed
            return event_dasa(key, event, clock, Some(natal), &kw, base.clone());
        }
        if tajaka && seed == Some("natal") && TAJAKA_NATAL.contains(&k) {
            // from the natal chart, not moved on a star a year
            return event_dasa(key, natal, clock, None, &kw, base.clone());
        }
        if tajaka {
            let years: i64 = ev.counts.iter().sum();
            if TAJAKA_NATAL.contains(&k) {
                return event_dasa(key, natal, clock, None, &kw, Extra { progress: years, ..base.clone() });
            }
            if TAJAKA_MUNTHA.contains(&k) {
                let mut moved = event.clone();
                for (row, m) in moved.jc.signs.iter_mut().zip(&muntha) {
                    row[0] = *m;
                }
                return build_with(key, &moved, clock, &kw, &base);
            }
            if let Some(p) = tajaka_point(k, natal) {
                let sg = &natal.jc.signs[0];
                let seed = (sg[p] - sg[0] + muntha[0]).rem_euclid(12);
                return build_with(key, event, clock, &kw, &Extra { seed: Some(seed), ..base.clone() });
            }
        }
        event_dasa(key, event, clock, Some(natal), &kw, base.clone())
    };
    let definition = event_year_definition(s.int("year_definition"), ev.kind, &ev.name, s.bool("special_year_tajaka"), s.bool("special_year_tp"));
    let plain = Clock::of(birth, cfg, definition, s.float("year_length"))?;
    let total = event_years(key, &build(&plain)?, &kw);
    let clock = fitted_to_span(plain, ev.span_days, total)?;
    let mut mds = build(&clock)?;
    if ev.kind == OTHER && !s.bool("dasa_sesham_mundane") {
        without_sesham(&mut mds, &clock)?;
    }
    if let Some(n) = event_view(key) {
        mds.truncate(n);
    }
    Ok((clock, mds, definition, kw))
}
