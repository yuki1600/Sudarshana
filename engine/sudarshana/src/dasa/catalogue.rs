//! The Dasas screen (server/dasas.py): the 49 dasas, their options (the Settings screen's, then what a dasa's own
//! Options dialog changed, `per_dasa`), the labels of their periods, and a level of periods as a click divides it.

use serde_json::{json, Map, Value};

use super::kalachakra::{kalachakra_pada, kalachakra_rule, kalachakra_sign, sudarsana_rule};
use super::{graha, kalachakra, nakshatra as nk, rasi, sub_periods, Clock, DasaChart, Period, Rule, PLANET_ABBR, SIGN_ABBR};
use crate::error::{Error, Result};
use crate::jchart::VARGA_NUMBER;
use crate::settings::Settings;

pub const LEVELS: [&str; 6] = ["Maha Dasas", "Antardasas", "Pratyantardasas", "Sookshma-antardasas", "Praana-antardasas", "Deha-antardasas"];
const PLANET_2: [&str; 10] = ["", "Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
const KARAKA_ABBR: [&str; 8] = ["AK", "AmK", "BK", "MK", "PiK", "PK", "GK", "DK"];

#[derive(Clone, Copy, PartialEq)]
enum Label {
    Planet,
    Sign,
    Kalachakra,
    Saptarshi,
    Sudarsana,
    Karaka,
}

/// (key, title, group, label, varga_title)
const CATALOGUE: [(&str, &str, &str, Label, Option<&str>); 49] = [
    ("vimsottari_dasa", "Vimsottari", "nakshatra", Label::Planet, None),
    ("ashtottari_dasa", "Ashtottari", "nakshatra", Label::Planet, None),
    ("kalachakra_dasa", "Kalachakra", "nakshatra", Label::Kalachakra, None),
    ("yogini_dasa", "Yogini", "nakshatra", Label::Planet, None),
    ("dwi_saptati_sama_dasa", "Dwisaptati sama", "nakshatra", Label::Planet, None),
    ("shat_trimsa_sama_dasa", "Shattrimsa sama", "nakshatra", Label::Planet, None),
    ("dwadasottari_dasa", "Dwadasottari", "nakshatra", Label::Planet, None),
    ("chaturaseeti_sama_dasa", "Chaturaseeti sama", "nakshatra", Label::Planet, None),
    ("sataabdika_dasa", "Sataabdika", "nakshatra", Label::Planet, None),
    ("shodasottari_dasa", "Shodasottari", "nakshatra", Label::Planet, None),
    ("panchottari_dasa", "Panchottari", "nakshatra", Label::Planet, None),
    ("shashti_hayani_dasa", "Shashtihayani", "nakshatra", Label::Planet, None),
    ("saptarshi_nakshatra_dasa", "Saptarshi nakshatra", "nakshatra", Label::Saptarshi, None),
    ("narayana_dasa_of_d_1_chart", "Narayana", "rasi", Label::Sign, Some("Narayana of")),
    ("lagnamsaka_dasa_from_d_9_chart", "Lagnamsaka", "rasi", Label::Sign, Some("Lagnamsaka from")),
    ("padanaathaamsa_dasa_of_d_9_chart", "Padanaathaamsa", "rasi", Label::Sign, Some("Padanaathaamsa of")),
    ("sudasa", "Sudasa", "rasi", Label::Sign, None),
    ("drigdasa_of_d_1", "Drigdasa of D-1", "rasi", Label::Sign, None),
    ("lagna_kendradi_rasi_dasa_of_d_1", "Lagna Kendradi rasi of D-1", "rasi", Label::Sign, None),
    ("atma_karaka_kendradi_rasi_dasa_of_d_1", "AK Kendradi rasi of D-1", "rasi", Label::Sign, None),
    ("trikona_dasa_of_d_1", "Trikona of D-1", "rasi", Label::Sign, None),
    ("chara_dasa_of_d_1", "Chara (Parasara) of D-1", "rasi", Label::Sign, None),
    ("chara_dasa_of_k_n_rao", "Chara (K.N. Rao)", "rasi", Label::Sign, None),
    ("iranganti_rangacharya_chara_dasa", "Chara (Rangacharya)", "rasi", Label::Sign, None),
    ("yogardha_dasa_of_d_1", "Yogardha of D-1", "rasi", Label::Sign, None),
    ("ubhaya_paryaya_dasa_of_d_6_chart", "Paryaaya", "rasi", Label::Sign, Some("Paryaaya of")),
    ("shoola_dasa", "Shoola", "rasi", Label::Sign, None),
    ("niryana_shoola_dasa", "Niryaana shoola", "rasi", Label::Sign, None),
    ("brahma_dasa", "Brahma", "rasi", Label::Sign, None),
    ("sthira_dasa", "Sthira", "rasi", Label::Sign, None),
    ("mandooka_dasa_of_d_11", "Mandooka of D-11", "rasi", Label::Sign, None),
    ("mandooka_dasa_of_k_n_rao", "Mandooka (K.N. Rao)", "rasi", Label::Sign, None),
    ("navamsa_dasa", "Navamsa", "rasi", Label::Sign, None),
    ("varnada_dasa", "Varnada", "rasi", Label::Sign, None),
    ("moola_dasa", "Moola", "other", Label::Planet, None),
    ("naisargika_dasa", "Naisargika", "other", Label::Planet, None),
    ("tara_dasa", "Tara", "other", Label::Planet, None),
    ("kaala_dasa", "Kaala", "other", Label::Planet, None),
    ("chakra_dasa", "Chakra", "other", Label::Sign, None),
    ("ak_kendradi_graha_dasa_of_d_1", "AK Kendradi graha of D-1", "other", Label::Planet, None),
    ("patyayini_dasa", "Patyayini", "other", Label::Planet, None),
    ("sudarsana_chakra_dasa_of_d_1", "Sudarsana Chakra", "other", Label::Sudarsana, Some("Sudarsana Chakra of")),
    ("buddhi_gati_dasa_of_d_1", "Buddhi gati", "other", Label::Planet, Some("Buddhi gati of")),
    ("rasi_bhukta_vimsottari_dasa", "Rasi bhukta Vimsottari", "other", Label::Planet, None),
    ("karaka_dasa", "Karaka", "other", Label::Karaka, None),
    ("tithi_ashtottari_dasa_of_janma_tithi_in_d_1", "Tithi Ashtottari", "other", Label::Planet, None),
    ("yoga_vimsottari_dasa", "Yoga Vimsottari", "other", Label::Planet, None),
    ("karana_chaturaseeti_sama_dasa", "Karana Chaturaseeti sama", "other", Label::Planet, None),
    ("tithi_yogini_dasa_of_janma_tithi", "Tithi Yogini", "other", Label::Planet, None),
];

const NAK_FAMILY: [&str; 11] = ["vimsottari_dasa", "ashtottari_dasa", "yogini_dasa", "dwi_saptati_sama_dasa", "shat_trimsa_sama_dasa",
                                "dwadasottari_dasa", "chaturaseeti_sama_dasa", "sataabdika_dasa", "shodasottari_dasa", "panchottari_dasa",
                                "shashti_hayani_dasa"];

fn entry(key: &str) -> Option<&'static (&'static str, &'static str, &'static str, Label, Option<&'static str>)> {
    CATALOGUE.iter().find(|e| e.0 == key)
}

/// A dasa's title, as the Dasas tab names it.
pub fn title(key: &str) -> Option<&'static str> {
    entry(key).map(|e| e.1)
}

/// Whether the screen lists this dasa.
pub fn exists(key: &str) -> bool {
    entry(key).is_some()
}

/// GET /api/dasas: every dasa, its tab, and whether its Options have a Strengths box (the rasi dasas).
pub fn listing() -> Value {
    Value::Array(CATALOGUE.iter().map(|(key, title, group, _, _)| json!({"key": key, "title": title, "group": group, "strengths": *group == "rasi"})).collect())
}

/// A dasa's options as its builder's arguments: the Settings screen's, then what its own Options dialog changed.
pub fn options(key: &str, s: &Settings) -> Map<String, Value> {
    let v = |k: &str| s.get(k).clone();
    let mut base = Map::new();
    let mut put = |k: &str, x: Value| {
        base.insert(k.into(), x);
    };
    if NAK_FAMILY.contains(&key) {
        put("seed", v("dasa_seed"));
        put("shift", v("dasa_shift"));
        put("ad_method", v("dasa_ad_method"));
        put("tribhagi", v("dasa_tribhagi"));
        if key == "vimsottari_dasa" {
            put("reverse", v("dasa_reverse"));
        }
    } else {
        match key {
            "kalachakra_dasa" => {
                put("method", v("kalachakra_method"));
                put("rohini_4_leo", v("kalachakra_rohini_leo"));
            }
            "narayana_dasa_of_d_1_chart" => {
                put("varga", v("narayana_varga"));
                put("option", json!(0));
            }
            "lagnamsaka_dasa_from_d_9_chart" => put("varga", v("lagnamsaka_varga")),
            "padanaathaamsa_dasa_of_d_9_chart" => put("varga", v("padanathamsa_varga")),
            "ubhaya_paryaya_dasa_of_d_6_chart" => put("varga", v("paryaya_varga")),
            "sudasa" => put("ad_option", v("sudasa_ad")),
            "shoola_dasa" => put("ad_start", v("shoola_ad")),
            "drigdasa_of_d_1" => put("parasara", v("drig_parasara")),
            "chara_dasa_of_d_1" => put("exaltation_exception", v("chara_exaltation")),
            "moola_dasa" => {
                put("use_lagna", v("moola_lagna"));
                put("use_moon", v("moola_moon"));
                put("use_sun", v("moola_sun"));
                put("no_correction", v("moola_no_correction"));
            }
            "naisargika_dasa" => {
                put("no_ad_for_md_lord", v("naisargika_no_lord"));
                put("third_tenth_no_ad", v("naisargika_3_10"));
                put("others_no_ad", v("naisargika_others"));
            }
            "tara_dasa" => {
                put("parasara", v("tara_parasara"));
                put("direction_from_star", v("tara_direction_from_star"));
                put("use_sesham", json!(s.int("tara_sesham") > 0));
                put("sesham_rev_apasavya", json!(s.int("tara_sesham") == 2));
            }
            "sudarsana_chakra_dasa_of_d_1" => {
                put("varga", v("sudarsana_varga"));
                put("ad_from_lord", v("sudarsana_ad_lord"));
            }
            "buddhi_gati_dasa_of_d_1" => put("varga", v("buddhi_varga")),
            _ => {}
        }
    }
    if let Some(Value::Object(per)) = s.per_dasa.get(key) {
        for (k, x) in per {
            if base.contains_key(k) {
                base.insert(k.clone(), x.clone());
            }
        }
    }
    if base.get("option").is_some_and(|o| o.as_f64() == Some(3.0) && !o.is_boolean()) {
        base.insert("option".into(), json!(0)); // Ayur Narayana is the normal dasa with other nodal signs (`typed`)
    }
    base
}

/// A whole-number option (a bool counts, as in Python); anything else is left to the Python.
pub(super) fn int(kw: &Map<String, Value>, k: &str, default: i64) -> Result<i64> {
    match kw.get(k) {
        None => Ok(default),
        Some(Value::Bool(b)) => Ok(i64::from(*b)),
        Some(v) => v.as_i64().ok_or(Error::NotPorted("a dasa option that isn't a whole number")),
    }
}

/// An on/off option: Python's truthiness.
pub(super) fn flag(kw: &Map<String, Value>, k: &str, default: bool) -> bool {
    match kw.get(k) {
        None => default,
        Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// What an event chart's dasa passes its builder beyond the dasa's options (dasa_systems.event_dasa, tajaka_dasa):
/// the years a Tajaka chart moves the natal seed on, the group dasas run past their table, Karana Chaturaseeti's 8
/// periods, Sudasa's natal Sree Lagna, and the seed sign of the AK Kendradi rasi, Brahma and Sthira dasas.
#[derive(Debug, Clone, Default)]
pub struct Extra {
    pub progress: i64,
    pub past_table: bool,
    pub event: bool,
    pub sl_lon: Option<f64>,
    pub seed: Option<i64>,
}

/// Builds a dasa's mahadasas (with their antardasas).
pub fn build(key: &str, dc: &DasaChart, clock: &Clock, kw: &Map<String, Value>) -> Result<Vec<Period>> {
    build_with(key, dc, clock, kw, &Extra::default())
}

/// The name of a dasa's builder (dasa_systems._builder_key): the event charts' rules are by builder.
pub fn builder(key: &str) -> &'static str {
    match key {
        "ashtottari_dasa" => "ashtottari",
        "yogini_dasa" => "yogini",
        "dwi_saptati_sama_dasa" => "dwisaptati",
        "shat_trimsa_sama_dasa" => "shattrimsa",
        "dwadasottari_dasa" => "dwadasottari",
        "chaturaseeti_sama_dasa" => "chaturaseeti",
        "sataabdika_dasa" => "sataabdika",
        "shodasottari_dasa" => "shodasottari",
        "panchottari_dasa" => "panchottari",
        "shashti_hayani_dasa" => "shashtihayani",
        "saptarshi_nakshatra_dasa" => "saptarshi_dasa",
        "narayana_dasa_of_d_1_chart" => "narayana_dasa",
        "lagnamsaka_dasa_from_d_9_chart" => "lagnamsaka_dasa",
        "padanaathaamsa_dasa_of_d_9_chart" => "padanaathaamsa_dasa",
        "drigdasa_of_d_1" => "drig_dasa",
        "lagna_kendradi_rasi_dasa_of_d_1" => "lagna_kendradi_rasi_dasa",
        "atma_karaka_kendradi_rasi_dasa_of_d_1" => "ak_kendradi_rasi_dasa",
        "trikona_dasa_of_d_1" => "trikona_dasa",
        "chara_dasa_of_d_1" => "chara_parasara_dasa",
        "chara_dasa_of_k_n_rao" => "chara_knrao_dasa",
        "iranganti_rangacharya_chara_dasa" => "chara_rangacharya_dasa",
        "yogardha_dasa_of_d_1" => "yogardha_dasa",
        "ubhaya_paryaya_dasa_of_d_6_chart" => "paryaya_dasa",
        "niryana_shoola_dasa" => "niryaana_shoola_dasa",
        "mandooka_dasa_of_d_11" => "mandooka_d11_dasa",
        "mandooka_dasa_of_k_n_rao" => "mandooka_knrao_dasa",
        "ak_kendradi_graha_dasa_of_d_1" => "ak_kendradi_graha_dasa",
        "sudarsana_chakra_dasa_of_d_1" => "sudarsana_chakra_dasa",
        "buddhi_gati_dasa_of_d_1" => "buddhi_gati_dasa",
        "tithi_ashtottari_dasa_of_janma_tithi_in_d_1" => "tithi_ashtottari_dasa",
        "karana_chaturaseeti_sama_dasa" => "karana_chaturaseeti_dasa",
        "tithi_yogini_dasa_of_janma_tithi" => "tithi_yogini_dasa",
        // the rest are named after their builder
        _ => entry(key).map_or("", |e| e.0),
    }
}

/// [`build`] with an event chart's [`Extra`] arguments.
pub fn build_with(key: &str, dc: &DasaChart, clock: &Clock, kw: &Map<String, Value>, x: &Extra) -> Result<Vec<Period>> {
    let nak = |name: &str| -> Result<Vec<Period>> {
        nk::nakshatra_dasa(name, dc, clock, int(kw, "shift", 0)?, flag(kw, "reverse", false), int(kw, "ad_method", 0)?, int(kw, "seed", 0)?,
                           flag(kw, "tribhagi", false), x.progress)
    };
    let group = |name: &str| -> Result<Vec<Period>> {
        nk::group_dasa(name, dc, clock, int(kw, "shift", 0)?, int(kw, "ad_method", 0)?, int(kw, "seed", 0)?, flag(kw, "tribhagi", false),
                       x.progress, x.past_table)
    };
    match key {
        "vimsottari_dasa" => nk::vimsottari_dasa(dc, clock, int(kw, "shift", 0)?, flag(kw, "reverse", false), int(kw, "ad_method", 0)?,
                                                 int(kw, "seed", 0)?, flag(kw, "tribhagi", false), x.progress),
        "ashtottari_dasa" => group("ashtottari"),
        "kalachakra_dasa" => kalachakra::kalachakra_dasa(dc, clock, int(kw, "method", 5)?, flag(kw, "rohini_4_leo", true)),
        "yogini_dasa" => nak("yogini"),
        "dwi_saptati_sama_dasa" => nak("dwisaptati"),
        "shat_trimsa_sama_dasa" => nak("shattrimsa"),
        "dwadasottari_dasa" => nak("dwadasottari"),
        "chaturaseeti_sama_dasa" => nak("chaturaseeti"),
        "sataabdika_dasa" => nak("sataabdika"),
        "shodasottari_dasa" => nak("shodasottari"),
        "panchottari_dasa" => nak("panchottari"),
        "shashti_hayani_dasa" => group("shashtihayani"),
        "saptarshi_nakshatra_dasa" => nk::saptarshi_dasa(dc, clock, x.progress),
        "narayana_dasa_of_d_1_chart" => rasi::narayana_dasa(dc, clock, int(kw, "varga", 0)?, int(kw, "option", 0)?),
        "lagnamsaka_dasa_from_d_9_chart" => rasi::lagnamsaka_dasa(dc, clock, int(kw, "varga", 1)?),
        "padanaathaamsa_dasa_of_d_9_chart" => rasi::padanaathaamsa_dasa(dc, clock, int(kw, "varga", 1)?),
        "sudasa" => rasi::sudasa(dc, clock, int(kw, "ad_option", 4)?, x.sl_lon),
        "drigdasa_of_d_1" => rasi::drig_dasa(dc, clock, flag(kw, "parasara", true)),
        "lagna_kendradi_rasi_dasa_of_d_1" => rasi::lagna_kendradi_rasi_dasa(dc, clock),
        "atma_karaka_kendradi_rasi_dasa_of_d_1" => rasi::ak_kendradi_rasi_dasa(dc, clock, x.seed),
        "trikona_dasa_of_d_1" => rasi::trikona_dasa(dc, clock),
        "chara_dasa_of_d_1" => rasi::chara_parasara_dasa(dc, clock, 0, false, flag(kw, "exaltation_exception", true)),
        "chara_dasa_of_k_n_rao" => rasi::chara_knrao_dasa(dc, clock),
        "iranganti_rangacharya_chara_dasa" => rasi::chara_rangacharya_dasa(dc, clock),
        "yogardha_dasa_of_d_1" => rasi::yogardha_dasa(dc, clock),
        "ubhaya_paryaya_dasa_of_d_6_chart" => rasi::paryaya_dasa(dc, clock, int(kw, "varga", 6)?),
        "shoola_dasa" => rasi::shoola_dasa(dc, clock, int(kw, "ad_start", 1)?),
        "niryana_shoola_dasa" => rasi::niryaana_shoola_dasa(dc, clock),
        "brahma_dasa" => rasi::brahma_dasa(dc, clock, x.seed),
        "sthira_dasa" => rasi::sthira_dasa(dc, clock, x.seed),
        "mandooka_dasa_of_d_11" => rasi::mandooka_d11_dasa(dc, clock),
        "mandooka_dasa_of_k_n_rao" => rasi::mandooka_knrao_dasa(dc, clock),
        "navamsa_dasa" => rasi::navamsa_dasa(dc, clock),
        "varnada_dasa" => rasi::varnada_dasa(dc, clock),
        "moola_dasa" => graha::moola_dasa(dc, clock, flag(kw, "use_lagna", true), flag(kw, "use_moon", true), flag(kw, "use_sun", true),
                                          flag(kw, "no_correction", false)),
        "naisargika_dasa" => graha::naisargika_dasa(dc, clock, flag(kw, "no_ad_for_md_lord", true), flag(kw, "third_tenth_no_ad", false),
                                                    flag(kw, "others_no_ad", false)),
        "tara_dasa" => graha::tara_dasa(dc, clock, flag(kw, "parasara", false), flag(kw, "direction_from_star", false), flag(kw, "use_sesham", true),
                                        flag(kw, "sesham_rev_apasavya", false)),
        "kaala_dasa" => rasi::kaala_dasa(dc, clock),
        "chakra_dasa" => rasi::chakra_dasa(dc, clock),
        "ak_kendradi_graha_dasa_of_d_1" => graha::ak_kendradi_graha_dasa(dc, clock, 0),
        "patyayini_dasa" => rasi::patyayini_dasa(dc, clock),
        "sudarsana_chakra_dasa_of_d_1" => graha::sudarsana_chakra_dasa(dc, clock, int(kw, "varga", 0)?, flag(kw, "ad_from_lord", true)),
        "buddhi_gati_dasa_of_d_1" => graha::buddhi_gati_dasa(dc, clock, int(kw, "varga", 0)?),
        "rasi_bhukta_vimsottari_dasa" => rasi::rasi_bhukta_vimsottari_dasa(dc, clock, x.progress),
        "karaka_dasa" => graha::karaka_dasa(dc, clock),
        "tithi_ashtottari_dasa_of_janma_tithi_in_d_1" => nk::tithi_ashtottari_dasa(dc, clock, x.progress),
        "yoga_vimsottari_dasa" => nk::yoga_vimsottari_dasa(dc, clock, x.progress),
        "karana_chaturaseeti_sama_dasa" => nk::karana_chaturaseeti_dasa(dc, clock, x.progress, x.event),
        "tithi_yogini_dasa_of_janma_tithi" => nk::tithi_yogini_dasa(dc, clock, x.progress),
        _ => Err(Error::Http(404, format!("no such dasa: {key}"))),
    }
}

/// The antardasas of mahadasa `i` as the report lists them (dasa_systems.sub_periods with the dasa's rule); an index the
/// periods don't have is the Python's IndexError or KeyError, a 500.
pub fn antardasas(key: &str, dc: &DasaChart, clock: &Clock, mds: &[Period], i: i64, kw: &Map<String, Value>) -> Result<Vec<Period>> {
    let r = rule(key, dc, kw)?;
    sub_periods(mds, clock, &[i], r.as_ref())?.map_err(Error::Internal)
}

/// The sub-period rule of the dasas that divide by their own table.
fn rule(key: &str, dc: &DasaChart, kw: &Map<String, Value>) -> Result<Option<Rule>> {
    Ok(match key {
        "kalachakra_dasa" => {
            let (method, leo) = (int(kw, "method", 5)?, flag(kw, "rohini_4_leo", true));
            Some(Box::new(move |p: &Period| kalachakra_rule(p, method, leo)))
        }
        "sudarsana_chakra_dasa_of_d_1" => {
            let v = int(kw, "varga", 0)?;
            let sg = *super::py_index(&dc.jc.signs, v).ok_or_else(|| Error::Value("list index out of range".into()))?;
            Some(sudarsana_rule(sg, flag(kw, "ad_from_lord", true)))
        }
        _ => None,
    })
}

fn nakshatra_abbr(i: i64) -> String {
    crate::py::strip(crate::data::string("nakshatra_abbr", i.rem_euclid(27) as usize)).to_string()
}

fn label(l: Label, p: &Period) -> String {
    let sign = |s: i64| SIGN_ABBR[s.rem_euclid(12) as usize];
    match l {
        Label::Planet => {
            if p.lord != 0 {
                PLANET_ABBR[p.lord as usize].to_string()
            } else {
                "Asc".to_string()
            }
        }
        Label::Sign => sign(p.lord).to_string(),
        Label::Kalachakra => {
            let pada = kalachakra_pada(p.lord);
            format!("{} ({}{})", sign(p.sign.unwrap_or_else(|| kalachakra_sign(p.lord as usize))), nakshatra_abbr(pada / 4), pada % 4 + 1)
        }
        Label::Saptarshi => nakshatra_abbr(p.lord),
        Label::Sudarsana => format!("{}:{}:{}", sign(p.lord), sign(p.moon.unwrap_or(0)), sign(p.sun.unwrap_or(0))),
        Label::Karaka => format!("{} {}", KARAKA_ABBR[p.karaka.unwrap_or(0) as usize], PLANET_2[p.lord as usize]),
    }
}

/// dasas.level without its answer's shape: the title and the periods at `path` (indices from the mahadasa down) with
/// their labels, as a click on a period divides it.
pub fn level_periods(key: &str, dc: &DasaChart, clock: &Clock, mds: &[Period], path: &[i64], tajaka: bool, kw: &Map<String, Value>)
                     -> Result<(String, Vec<(String, Period)>)> {
    let (_, title, _, lab, varga_title) = entry(key).ok_or_else(|| Error::Http(404, format!("no such dasa: {key}")))?;
    if path.len() >= LEVELS.len() {
        return Err(Error::Value("no level below the deha-antardasas".into()));
    }
    let periods: Vec<Period> = if path.is_empty() {
        mds.to_vec()
    } else {
        let r = rule(key, dc, kw)?;
        sub_periods(mds, clock, path, r.as_ref())?.map_err(|e| Error::Value(format!("no such period: {e}")))?
    };
    // the periods below the sign-bhukta mahadasas are labelled as signs, not planets; in a Tajaka chart the mahadasas
    // too: the sign whose index is the lord's point number
    let lab = if key == "rasi_bhukta_vimsottari_dasa" && (!path.is_empty() || tajaka) { Label::Sign } else { *lab };
    let tribhagi = key == "vimsottari_dasa" && flag(kw, "tribhagi", false);
    let title = match varga_title {
        Some(vt) => {
            let v = int(kw, "varga", 0)?;
            let n = *super::py_index(&VARGA_NUMBER, v).ok_or_else(|| Error::Value("list index out of range".into()))?;
            format!("{vt} D-{n}")
        }
        None => title.to_string(),
    };
    let rows = periods
        .into_iter()
        .map(|p| {
            // Tribhagi: each mahadasa is a third of a cycle, "Sa (Push)", and below it "Sa"
            let text = if tribhagi {
                PLANET_2[p.lord as usize].to_string() + &p.nak.map_or(String::new(), |n| format!(" ({})", nakshatra_abbr(n)))
            } else {
                label(lab, &p)
            };
            (text, p)
        })
        .collect();
    Ok((format!("{title} Dasa"), rows))
}

/// dasas.level: the periods at `path`, the dates moved by `shift_minutes` (Shift dasa dates).
pub fn level(key: &str, dc: &DasaChart, clock: &Clock, mds: &[Period], path: &[i64], tajaka: bool, kw: &Map<String, Value>,
             shift_minutes: f64) -> Result<Value> {
    let (title, rows) = level_periods(key, dc, clock, mds, path, tajaka, kw)?;
    let shift = if shift_minutes != 0.0 { Some(crate::pydt::minutes(shift_minutes)?) } else { None };
    let rows = rows
        .iter()
        .map(|(text, p)| {
            let (start, end) = match shift {
                Some(us) => (p.start.plus(us)?, p.end.plus(us)?),
                None => (p.start, p.end),
            };
            Ok(json!({"label": text, "start": start.isoformat(), "end": end.isoformat(), "years": p.years}))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"title": title, "key": key, "path": path, "level": LEVELS[path.len()], "periods": rows,
              "can_split": path.len() < LEVELS.len() - 1}))
}

/// The dasa commands that answer with a period (server/windows.py `period_at`): the period `path` leads to, and the
/// periods above it. A lord with no table of its own is Python's KeyError, which the routes answer as an unknown dasa.
pub fn period_at(key: &str, dc: &DasaChart, clock: &Clock, mds: &[Period], path: &[i64], kw: &Map<String, Value>) -> Result<Vec<Period>> {
    if path.is_empty() {
        return Err(Error::Value("choose a period first".into()));
    }
    let r = rule(key, dc, kw)?;
    let mut trail = Vec::with_capacity(path.len());
    for k in 0..path.len() {
        let level = if k == 0 {
            mds.to_vec()
        } else {
            sub_periods(mds, clock, &path[..k], r.as_ref())?.map_err(|_| Error::Http(404, format!("no such dasa: {key}")))?
        };
        if !(0..level.len() as i64).contains(&path[k]) {
            return Err(Error::Value("no such period".into()));
        }
        trail.push(level[path[k] as usize].clone());
    }
    Ok(trail)
}

/// Whether the dasa's periods are grahas (dasas._planet): Vimsottari, Ashtottari, Yogini ...
pub fn of_grahas(key: &str) -> bool {
    entry(key).is_some_and(|e| e.3 == Label::Planet)
}

/// The dasa's own label of a period (d.label, which the commands use at every level): Python's IndexError where a
/// lord is past its table (a sign under a graha's label: Rasi bhukta Vimsottari's antardasas).
pub fn dasa_label(key: &str, p: &Period) -> Result<String> {
    let lab = entry(key).ok_or_else(|| Error::Http(404, format!("no such dasa: {key}")))?.3;
    let past = |n: usize| !(0..n as i64).contains(&p.lord);
    let past_end = match lab {
        Label::Planet | Label::Karaka => past(PLANET_ABBR.len()),
        Label::Sign | Label::Sudarsana => past(SIGN_ABBR.len()),
        Label::Saptarshi => past(27),
        Label::Kalachakra => false,
    };
    if past_end {
        return Err(Error::Value("list index out of range".into()));
    }
    Ok(label(lab, p))
}

/// The sign a period's transits are counted from (windows._lord_sign): a graha's sign in the rasi chart, else the
/// period's own sign.
pub fn lord_sign(key: &str, dc: &DasaChart, p: &Period) -> Result<i64> {
    if of_grahas(key) || key == "karaka_dasa" {
        return dc.jc.signs[0].get(p.lord as usize).copied().filter(|_| p.lord >= 0).ok_or_else(|| Error::Value("list index out of range".into()));
    }
    Ok(p.sign.unwrap_or(p.lord))
}

/// "Sum of longitudes of planets upto this level" (windows.sum_longitudes): Sun .. Saturn add their longitude, Rahu
/// and Ketu 360 minus it (dasa_systems.sum_of_longitudes).
pub fn sum_longitudes(key: &str, dc: &DasaChart, clock: &Clock, mds: &[Period], path: &[i64], kw: &Map<String, Value>) -> Result<String> {
    if !of_grahas(key) {
        return Ok("Available only in dasas of grahas, such as Vimsottari dasa, Ashtottari dasa, Yogini dasa etc.".into());
    }
    let mut total = 0.0;
    for p in period_at(key, dc, clock, mds, path, kw)? {
        let l = *super::py_index(&dc.jc.lons, p.lord).ok_or_else(|| Error::Value("list index out of range".into()))?;
        total += if p.lord < 8 { l } else { 360.0 - l };
    }
    let x = crate::py::rem(crate::py::rem(total, 360.0), 360.0);
    let secs = crate::py::round(crate::py::rem(x, 30.0) * 3600.0, 2);
    Ok(format!("Sum of longitudes of grahas upto selected level is {:2} {} {:02}' {:05.2}\".", crate::py::floordiv(secs, 3600.0) as i64,
               SIGN_ABBR[crate::py::floordiv(x, 30.0) as usize], crate::py::floordiv(crate::py::rem(secs, 3600.0), 60.0) as i64,
               crate::py::rem(secs, 60.0)))
}
