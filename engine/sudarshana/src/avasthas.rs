//! The avasthas of BPHS 45 (core_logic/avasthas.py `graha_avasthas`, `compute_lajjitadi_avastha`; docs/SOURCES.md
//! section 10): age 45.3-4, alertness 45.5-6, the moods 45.7-18 (with PD 3.18-19), Parashara's nine moods 45.8-10, and
//! the Sayanadi activity with its three sub-states 45.30-37.

use serde_json::{json, Map, Value};

use crate::natal::graha_dignity;
use crate::py::{index, norm360, rem};
use crate::shadbala::{compound_relationships, NATURAL_RELATIONS_9};
use crate::strength as SS;

const LORDS_1: [i64; 12] = [3, 6, 4, 2, 1, 4, 6, 3, 5, 7, 7, 5];
const MT_1: [i64; 9] = [4, 1, 0, 5, 8, 6, 10, 5, 11];
const MALEFIC: [bool; 9] = [true, false, true, false, false, false, true, true, true];
pub const AGE: [&str; 5] = ["Baala (infant)", "Kumara (adolescent)", "Yuva (young)", "Vriddha (old)", "Mrita (dead)"];
pub const ALERTNESS: [&str; 3] = ["Jaagrita (awake)", "Swapna (dreaming)", "Sushupta (asleep)"];
pub const MOOD: [&str; 11] = ["Deepta (glowing)", "Swastha (comfortable)", "Mudita (delighted)", "Saanta (peaceful)", "Deena (sad)",
                              "Duhkhita (distressed)", "Vikala (crippled)", "Khala (mischievous)", "Kopita (angry)", "Lajjita (ashamed)",
                              "Garvita (proud)"];
pub const PARASHARA_MOOD: [&str; 9] = ["Deepta (glowing)", "Swastha (comfortable)", "Pramudita (delighted)", "Saanta (peaceful)",
                                       "Deena (sad)", "Vikala (crippled)", "Duhkhita (distressed)", "Khala (mischievous)", "Kopa (angry)"];
const SHORT: [&str; 9] = ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"];
pub const ACTIVITY: [&str; 12] = ["Sayana (lying down)", "Upavesana (sitting)", "Netrapani (eyes and hands)", "Prakasana (glowing)",
                                  "Gamana (on the move)", "Aagamana (coming)", "Sabha (at an assembly)", "Aagama (returning)",
                                  "Bhojana (eating)", "NrityaLipsa (desirous of dancing)", "Kautuka (eager)", "Nidra (sleeping)"];
pub const INTENSITY: [&str; 3] = ["Drishti (medium)", "Cheshta (full)", "Vicheshta (little)"];
const SAYANADI_ADD: [i64; 9] = [5, 2, 2, 3, 5, 3, 3, 4, 4];
const NAMES: [&str; 9] = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"];

fn relation(r: i64) -> &'static str {
    match r {
        1 => "great friend",
        2 => "friend",
        3 => "neutral",
        4 => "enemy",
        5 => "great enemy",
        _ => "neutral",
    }
}

/// Whether point `planet` (1 Sun .. 9 Ketu) owns `sign`, Rahu co-owning Aquarius and Ketu Scorpio.
fn owns(planet: i64, sign: i64) -> bool {
    LORDS_1[sign as usize] == planet || (sign == 10 && planet == 8) || (sign == 7 && planet == 9)
}

/// The avasthas of Sun .. Ketu (`lons`), in Python's dict order, each a JSON object as the Python gives it.
pub fn graha_avasthas(lons: &[f64], lagna_lon: f64, ghatis_since_sunrise: f64, compound: bool, varga_signs: Option<&[i64]>,
                      combust: Option<&[bool]>) -> Vec<(&'static str, Map<String, Value>)> {
    let signs: Vec<i64> = lons.iter().map(|&x| index(norm360(x), 30.0)).collect();
    let lagna_sign = index(norm360(lagna_lon), 30.0);
    let comp = compound_relationships(varga_signs.unwrap_or(&signs));
    let malefics_in = |s: i64| (0..9).filter(|&k| MALEFIC[k] && signs[k] == s).count() as i64;
    let mut out = Vec::with_capacity(9);
    for k in 0..9 {
        let lon = norm360(lons[k]);
        let planet = k as i64 + 1;
        let rasi_sign = signs[k];
        let deg = lon - rasi_sign as f64 * 30.0;
        let age = ((if rasi_sign % 2 != 0 { 30.0 - deg } else { deg }) / 6.0) as i64;
        let sign = varga_signs.map_or(rasi_sign, |v| v[k]);
        let lord = LORDS_1[sign as usize];
        let rel_alert = if compound { comp[k][(lord - 1) as usize] } else { NATURAL_RELATIONS_9[k][(lord - 1) as usize] };
        let alert = if owns(planet, sign) || sign == SS::exaltation(k + 1) { 0 } else if [1, 2, 3].contains(&rel_alert) { 1 } else { 2 };
        let rel = comp[k][(lord - 1) as usize];
        let need = if MALEFIC[k] { 2 } else { 1 };
        let from_sun = (rem(lon - lons[0] + 180.0, 360.0) - 180.0).abs();
        let mood = [
            sign == SS::exaltation(k + 1), owns(planet, sign), rel == 1, rel == 2, rel == 3, rel == 4 || rel == 5,
            malefics_in(sign) > need, [1, 3, 7].contains(&lord), k != 0 && from_sun <= 6.0,
            (sign - lagna_sign).rem_euclid(12) == 4 && malefics_in(sign) > need - 1,
            sign == SS::exaltation(k + 1) || sign == MT_1[k],
        ];
        // Parashara: the sign's dignity by the compound relationship, a malefic's company (in the rasi), the Sun's eclipse
        let mut own = owns(planet, sign);
        let mut exalted = sign == SS::exaltation(k + 1);
        let debilitated = sign == SS::debilitation(k + 1);
        let mut mt = false;
        if k < 7 && varga_signs.is_none() {
            // BPHS's degrees in the rasi: Moon 0-3 Taurus and Mercury 0-15 Virgo exalted, then moolatrikona (counted as own)
            let d = graha_dignity(NAMES[k], lon);
            mt = d == "Moolatrikona";
            exalted = d == "Exalted";
            own = own || mt;
        }
        let evil: Vec<&str> = (0..9).filter(|&q| MALEFIC[q] && q != k && signs[q] == rasi_sign).map(|q| SHORT[q]).collect();
        let burnt = combust.is_some_and(|c| c.get(k).copied().unwrap_or(false));
        let bphs = [exalted, own, !own && rel == 1, !own && rel == 2, !own && rel == 3, !evil.is_empty(), !own && rel == 4, !own && rel == 5, burnt];
        let lord_is = format!("{}'s sign: {}", SHORT[(lord - 1) as usize], relation(rel));
        let why = [
            "Exalted".to_string(), if mt { "Moolatrikona".to_string() } else { "Own sign".to_string() }, lord_is.clone(), lord_is.clone(),
            lord_is.clone(), format!("With {}", evil.join(", ")), lord_is.clone(), lord_is,
            format!("Combust: {:.0}\u{b0} from Su", from_sun),
        ];
        let p_alert = if own || exalted { 0 } else if debilitated { 2 } else { alert };
        let alert_why = if own || exalted {
            if own { if mt { "Moolatrikona".to_string() } else { "Own sign".to_string() } } else { "Exalted".to_string() }
        } else if debilitated {
            "Debilitated".to_string()
        } else {
            format!("{}'s sign: {}", SHORT[(lord - 1) as usize], relation(rel_alert))
        };
        let lo = if rasi_sign % 2 == 0 { age * 6 } else { 24 - age * 6 };
        let age_why = format!("{}\u{b0} in an {} sign ({}\u{2013}{}\u{b0}{})", deg as i64, if rasi_sign % 2 != 0 { "even" } else { "odd" }, lo, lo + 6,
                              if rasi_sign % 2 != 0 { ", counted back" } else { "" });
        let nav_no = (0.3 * deg) as i64 + 1;
        let nak = (lon * 0.075) as i64;
        let moon_nak = (norm360(lons[1]) * 0.075) as i64;
        let act = ((nav_no * (nak + 1) * planet + lagna_sign + 1 + ghatis_since_sunrise as i64 + 1 + moon_nak + 1) - 1).rem_euclid(12);
        let inten: Vec<i64> = (1..6).map(|i| ((((act + 1).pow(2) + i - 1).rem_euclid(12) + 1 + SAYANADI_ADD[k]) - 1).rem_euclid(3)).collect();
        let mut seen: Vec<&str> = Vec::new();
        for (i, f) in bphs.iter().enumerate() {
            if *f && !seen.contains(&why[i].as_str()) {
                seen.push(&why[i]);
            }
        }
        let mut m = Map::new();
        m.insert("age".into(), json!(age));
        m.insert("alertness".into(), json!(alert));
        m.insert("mood".into(), json!((0..11).filter(|&i| mood[i]).collect::<Vec<_>>()));
        m.insert("activity".into(), json!(act));
        m.insert("age_name".into(), json!(AGE[age.clamp(0, 4) as usize]));
        m.insert("alertness_name".into(), json!(ALERTNESS[alert as usize]));
        m.insert("mood_names".into(), json!((0..11).filter(|&i| mood[i]).map(|i| MOOD[i]).collect::<Vec<_>>().join(", ")));
        m.insert("parashara_mood_names".into(), json!((0..9).filter(|&i| bphs[i]).map(|i| PARASHARA_MOOD[i]).collect::<Vec<_>>().join(", ")));
        m.insert("parashara_mood_why".into(), json!(seen));
        m.insert("parashara_alertness_name".into(), json!(ALERTNESS[p_alert as usize]));
        m.insert("parashara_alertness_why".into(), json!(alert_why));
        m.insert("age_why".into(), json!(age_why));
        m.insert("activity_name".into(), json!(ACTIVITY[act as usize]));
        m.insert("intensity".into(), json!(inten));
        m.insert("intensity_names".into(), json!(inten.iter().map(|&i| INTENSITY[i as usize]).collect::<Vec<_>>()));
        out.push((NAMES[k], m));
    }
    out
}

/// The Lajjitadi avasthas of BPHS 45.11-18 as the Planets tab lists them: (the primary, its meaning, every one that holds).
pub fn lajjitadi(planet_sign: i64, house: i64, conjoined: &[&str], aspecting: &[&str], dignity: &str) -> (String, String, Vec<String>) {
    let d = dignity.to_lowercase();
    let mut states: Vec<(&str, &str)> = Vec::new();
    if d.contains("exalt") || d.contains("moolatrikona") {
        states.push(("Garvita (Proud / Majestic)", "Endowed with high confidence, nobility, and majestic success."));
    }
    if house == 5 && conjoined.iter().any(|p| ["Rahu", "Ketu", "Sun", "Mars", "Saturn"].contains(p)) {
        states.push(("Lajjita (Ashamed / Hesitant)", "Mental reserve, aversion to scandal, or delayed progeny blessings."));
    }
    if d.contains("enemy") || conjoined.contains(&"Saturn") || aspecting.iter().any(|p| ["Mars", "Saturn", "Rahu"].contains(p)) {
        states.push(("Kshudhita (Starved / Distressed)", "Deprivation, feeling unappreciated, struggles in early enterprise."));
    }
    let benefic_aspect = aspecting.iter().any(|p| ["Jupiter", "Venus", "Mercury"].contains(p));
    if [3, 7, 11].contains(&planet_sign) && !benefic_aspect && aspecting.iter().any(|p| ["Mars", "Saturn"].contains(p)) {
        states.push(("Trushita (Thirsty / Yearning)", "Deep yearning, thirst for emotional fulfillment, vulnerability."));
    }
    if d.contains("friend") || d.contains("own") || conjoined.contains(&"Jupiter") || aspecting.contains(&"Jupiter") {
        states.push(("Mudita (Delighted / Joyful)", "Contentment, agreeable temperament, generous friendships."));
    }
    if conjoined.contains(&"Sun") && aspecting.iter().any(|p| ["Mars", "Saturn", "Rahu"].contains(p)) {
        states.push(("Kshobhita (Agitated / Shaken)", "Internal tension, authoritative friction, restless mind."));
    }
    let primary = states.first().copied().unwrap_or(("Shanta (Peaceful / Neutral)", "Equable state without acute affliction or exaltation."));
    (primary.0.to_string(), primary.1.to_string(), states.iter().map(|s| s.0.to_string()).collect())
}
