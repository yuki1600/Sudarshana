//! `sudarshana_engine.call(name, args)`: the ported functions by name, their arguments and answer as JSON, for the parity
//! tests (webos/server/tests/test_engine.py) to set each beside the Python function it ports.

use serde_json::{json, Value};

use sudarshana::{aspects as AF, avasthas as AV, natal as N, shadbala as SB, strength as SS, vargas as V};

fn maps<K: ToString>(v: Vec<(K, serde_json::Map<String, Value>)>) -> Value {
    Value::Object(v.into_iter().map(|(k, m)| (k.to_string(), Value::Object(m))).collect())
}

fn sb_json(sb: &SB::Shadbala) -> Value {
    json!({"planets": maps(sb.planets.clone()), "bhavas": sb.bhavas, "natures": sb.natures})
}

fn signs20(v: &Value) -> [[i64; 9]; 20] {
    std::array::from_fn(|i| std::array::from_fn(|j| v[i][j].as_i64().unwrap_or(0)))
}

fn amsa(v: &Value) -> Option<SB::AmsaBala> {
    if !v.is_object() {
        return None;
    }
    let b = |k: &str| v[k].as_bool().unwrap_or(false);
    Some(SB::AmsaBala {
        swarudha: v["swarudha"].as_i64().unwrap_or(0), past_table: b("past_table"), combustion: b("combustion"),
        dispositor_combustion: b("dispositor_combustion"), combustion_classical: b("combustion_classical"), defeat: b("defeat"),
        dispositor_defeat: b("dispositor_defeat"), neecha: b("neecha"), dispositor_neecha: b("dispositor_neecha"),
        dispositor_neecha_rasi: b("dispositor_neecha_rasi"), poor_vimsopaka: b("poor_vimsopaka"),
        dispositor_poor_vimsopaka: b("dispositor_poor_vimsopaka"), sayanadi: b("sayanadi"), dispositor_sayanadi: b("dispositor_sayanadi"),
        rasi_lons: v["rasi_lons"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default(),
        retrograde: v["retrograde"].as_array().map(|a| a.iter().filter_map(Value::as_bool).collect()).unwrap_or_default(),
        lagna_signs: v["lagna_signs"].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default(),
        lagna_lon: v["lagna_lon"].as_f64().unwrap_or(0.0), ghatis_since_sunrise: v["ghatis_since_sunrise"].as_f64().unwrap_or(0.0),
    })
}

fn f(a: &Value, i: usize) -> f64 {
    a[i].as_f64().unwrap_or(0.0)
}

fn i(a: &Value, k: usize) -> i64 {
    a[k].as_i64().unwrap_or(0)
}

fn b(a: &Value, k: usize) -> bool {
    a[k].as_bool().unwrap_or(false)
}

fn ints(a: &Value, k: usize) -> Vec<i64> {
    a[k].as_array().map(|v| v.iter().filter_map(Value::as_i64).collect()).unwrap_or_default()
}

fn floats(a: &Value, k: usize) -> Vec<f64> {
    a[k].as_array().map(|v| v.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

fn bools(a: &Value, k: usize) -> Vec<bool> {
    a[k].as_array().map(|v| v.iter().filter_map(Value::as_bool).collect()).unwrap_or_default()
}

/// VargaOptions from a dict of its fields (missing ones the defaults).
fn opt(v: &Value) -> V::VargaOptions {
    let d = V::VargaOptions::default();
    let g = |k: &str, x: i64| v[k].as_i64().unwrap_or(x);
    V::VargaOptions {
        d2: g("d2", d.d2), d3: g("d3", d.d3), d4: g("d4", d.d4), d5: g("d5", d.d5), d7: g("d7", d.d7), d8: g("d8", d.d8),
        d9: g("d9", d.d9), d10: g("d10", d.d10), d11: g("d11", d.d11), d12: g("d12", d.d12), d16: g("d16", d.d16),
        d20: g("d20", d.d20), d24: g("d24", d.d24), d27: g("d27", d.d27), d30: g("d30", d.d30), d60: g("d60", d.d60),
        d81: g("d81", d.d81), d108: g("d108", d.d108), d150: g("d150", d.d150), ardha_nadi_ruler: g("ardha_nadi_ruler", d.ardha_nadi_ruler),
        mirror_reversed_longitudes: v["mirror_reversed_longitudes"].as_bool().unwrap_or(d.mirror_reversed_longitudes),
        equal_d30_longitudes: v["equal_d30_longitudes"].as_bool().unwrap_or(d.equal_d30_longitudes),
    }
}

fn typed(v: &Value) -> Option<SS::Typed> {
    if !v.is_object() {
        return None;
    }
    let six = |k: &str| v[k].as_array().map(|a| std::array::from_fn(|i| a.get(i).and_then(Value::as_i64)));
    Some(SS::Typed {
        aq: v["aq"].as_u64().map(|x| x as usize),
        sc: v["sc"].as_u64().map(|x| x as usize),
        start: v["start"].as_i64(),
        start_exception: v["start_exception"].as_i64(),
        stronger: six("stronger"),
        exception: six("exception"),
    })
}

fn r<T: serde::Serialize>(x: sudarshana::Result<T>) -> Result<Value, String> {
    x.map(|v| json!(v)).map_err(|e| e.to_string())
}

/// Runs the function `name` on `args` (a JSON array). The strength functions take, after their own arguments, the
/// nodal-exaltation flag and the typed strengths (or null), set for the call.
pub fn call(name: &str, a: &Value) -> Result<Value, String> {
    let rule = |k: usize| a[k].as_str().and_then(|s| s.chars().next()).unwrap_or('A');
    Ok(match name {
        // varga_charts
        "varga_sign" => r(V::varga_sign(f(a, 0), i(a, 1), &opt(&a[2])))?,
        "varga_longitude" => r(V::varga_longitude(f(a, 0), i(a, 1), &opt(&a[2])))?,
        "sub_varga" => r(V::sub_varga(f(a, 0), i(a, 1), i(a, 2), &opt(&a[3])))?,
        "custom_varga" => json!(V::custom_varga(f(a, 0), i(a, 1), b(a, 2), b(a, 3), b(a, 4), i(a, 5))),
        "d150" => json!(V::d150(f(a, 0), &opt(&a[1]))),
        "bhava_chart_sign" => json!(V::bhava_chart_sign(f(a, 0), f(a, 1), b(a, 2), b(a, 3), b(a, 4))),
        "amsa_ruler" => json!(V::amsa_ruler(f(a, 0), i(a, 1) as usize, &opt(&a[2]), i(a, 3))),
        "d30_unequal_longitude" => json!(V::d30_unequal_longitude(f(a, 0), b(a, 1))),
        // natal_chart
        "natal_varga" => {
            let (lon, n) = (f(a, 0), i(a, 1));
            json!(match n {
                1 => N::varga_d1(lon), 2 => N::varga_d2(lon, b(a, 2)), 3 => N::varga_d3(lon, b(a, 2)), 4 => N::varga_d4(lon),
                5 => N::varga_d5(lon), 6 => N::varga_d6(lon), 7 => N::varga_d7(lon), 8 => N::varga_d8(lon), 9 => N::varga_d9(lon),
                10 => N::varga_d10(lon), 11 => N::varga_d11(lon), 12 => N::varga_d12(lon), 16 => N::varga_d16(lon),
                20 => N::varga_d20(lon), 24 => N::varga_d24(lon), 27 => N::varga_d27(lon), 30 => N::varga_d30(lon),
                40 => N::varga_d40(lon), 45 => N::varga_d45(lon), 60 => N::varga_d60(lon), 81 => N::varga_d81(lon),
                108 => N::varga_d108(lon, b(a, 2)), 144 => N::varga_d144(lon), _ => return Err(format!("no D-{n}")),
            })
        }
        "graha_dignity" => json!(N::graha_dignity(a[0].as_str().unwrap_or(""), f(a, 1))),
        "nakshatra_info" => json!(N::nakshatra_info(f(a, 0))),
        "split_sign_dms" => json!(N::split_sign_dms(f(a, 0))),
        "deg_to_dms" => json!(N::deg_to_dms(f(a, 0))),
        "chara_karaka_slots" => json!(N::chara_karaka_slots(&floats(a, 0), &ints(a, 1), i(a, 2))),
        "planetary_war" => json!(N::planetary_war(&floats(a, 0)).into_iter().map(|(_, w)| w).collect::<Vec<_>>()),
        "is_combust" => json!(N::is_combust(i(a, 0) as usize, &floats(a, 1), &bools(a, 2), b(a, 3), b(a, 4))),
        "mrityu_bhaga_distance" => json!(N::mrityu_bhaga_distance(a[0].as_str().unwrap_or(""), f(a, 1), b(a, 2), i(a, 3))),
        "pushkara_position" => json!(N::pushkara_position(f(a, 0), b(a, 1))),
        "drekkana" => json!(N::drekkana(f(a, 0), a[1].as_str().unwrap_or(""))),
        "arudha_pada" => json!(N::arudha_pada(i(a, 0), i(a, 1))),
        // yoga_engine.chart_yogas over a chart of the given longitudes: [lons 0..9, hora, ghati, group, varga, bhavas|null,
        // cusp_in_middle, nodal]
        "chart_yogas" => {
            let l = floats(a, 0);
            let lons: [f64; 10] = std::array::from_fn(|p| l[p]);
            let bhavas: Option<Vec<sudarshana::houses::Span>> = a[5].as_array().map(|v| {
                v.iter().map(|x| (x[0].as_f64().unwrap_or(0.0), x[1].as_f64().unwrap_or(0.0), x[2].as_f64().unwrap_or(0.0))).collect()
            });
            sudarshana::strength::set_nodal_exaltation(b(a, 7));
            let jc = sudarshana::jchart::JChart::from_lons(lons);
            json!(sudarshana::yoga::chart_yogas(&jc, f(a, 1), f(a, 2), lons[0], i(a, 3), i(a, 4) as usize, bhavas.as_deref(), b(a, 6)))
        }
        // shadbala and avasthas
        "chart_shadbala" => {
            let (birth, cfg) = (crate::birth_of(&a[0]).ok_or("birth")?, crate::config_of(&a[1]));
            SB::set_moolatrikona_bphs(b(a, 2));
            let mut sw = swisseph::lock();
            let ch = sudarshana::ephemeris::build_chart(&mut sw, &birth, &cfg, "PORPHYRY", false).map_err(|e| e.to_string())?;
            let sb = SB::chart_shadbala(&mut sw, &birth, &ch, &cfg).map_err(|e| e.to_string())?;
            let mut out = sb_json(&sb);
            out["rashmis"] = maps(SB::rashmis_ishta_kashta(&sb));
            out
        }
        "aspect_value" => json!(SB::aspect_value(f(a, 0), i(a, 1), b(a, 2))),
        "compound_relationships" => json!(SB::compound_relationships(&ints(a, 0))),
        "vimsopaka_balas" => json!(SB::vimsopaka_balas(&signs20(&a[0]), b(a, 1))),
        "vaiseshikamsa_counts" => {
            SS::set_nodal_exaltation(b(a, 2));
            json!(SB::vaiseshikamsa_counts(&signs20(&a[0]), amsa(&a[1]).as_ref()))
        }
        "graha_avasthas" => {
            SS::set_nodal_exaltation(b(a, 6));
            let vs = a[4].as_array().map(|v| v.iter().filter_map(Value::as_i64).collect::<Vec<_>>());
            let cb = a[5].as_array().map(|v| v.iter().filter_map(Value::as_bool).collect::<Vec<_>>());
            maps(AV::graha_avasthas(&floats(a, 0), f(a, 1), f(a, 2), b(a, 3), vs.as_deref(), cb.as_deref()))
        }
        "lajjitadi" => {
            let strs = |k: usize| a[k].as_array().map(|v| v.iter().filter_map(Value::as_str).collect::<Vec<_>>()).unwrap_or_default();
            json!(AV::lajjitadi(i(a, 0), i(a, 1), &strs(2), &strs(3), a[4].as_str().unwrap_or("")))
        }
        "natural_relationship" => json!(AF::natural_relationship(a[0].as_str().unwrap_or(""), a[1].as_str().unwrap_or(""))),
        "panchadha_maitri" => json!(AF::panchadha_maitri(a[0].as_str().unwrap_or(""), a[1].as_str().unwrap_or(""), i(a, 2), i(a, 3))),
        "drik_virupas" => json!(AF::parasara_drik_virupas(f(a, 0), a[1].as_str().unwrap_or(""), f(a, 2))),
        // sign_strength: (..., nodal_parasara, typed)
        _ if name.starts_with("ss.") => {
            let n = a.as_array().map_or(0, Vec::len);
            SS::set_nodal_exaltation(a[n - 2].as_bool().unwrap_or(false));
            let t = typed(&a[n - 1]);
            let (signs, lons) = (ints(a, 2), floats(a, 3));
            SS::with_typed(t, || -> Result<Value, String> {
                Ok(match &name[3..] {
                    "rasi_drishti" => json!(SS::rasi_drishti(i(a, 0), i(a, 1))),
                    "stronger_co_lord" => json!(SS::stronger_co_lord(i(a, 0) as usize, i(a, 1) as usize, &signs, &lons)),
                    "stronger_co_lord_dasa" => json!(SS::stronger_co_lord_dasa(i(a, 0) as usize, i(a, 1) as usize, &signs)),
                    "stronger_sign" => json!(SS::stronger_sign(i(a, 0), i(a, 1), &signs, &lons, rule(4))),
                    "stronger_by_dignity" => json!(SS::stronger_by_dignity(i(a, 0) as usize, i(a, 1) as usize, &signs, &lons)),
                    "stronger_for_sthira" => json!(SS::stronger_for_sthira(i(a, 0) as usize, i(a, 1) as usize, &signs, &lons)),
                    "dasa_sign_lord" => json!(SS::dasa_sign_lord(i(a, 0), &signs)),
                    "sign_lord" => json!(SS::sign_lord(i(a, 0), &signs, &lons)),
                    "stronger_of_7th" => json!(SS::stronger_of_7th(i(a, 0), &signs, &lons)),
                    "direction_override" => json!(SS::direction_override(i(a, 0), &signs, &lons)),
                    "graha_arudha" => json!(SS::graha_arudha(i(a, 0) as usize, &signs, &lons, b(a, 1))),
                    "bhava_arudhas" => json!(SS::bhava_arudhas(&signs, &lons, b(a, 0), b(a, 1))),
                    "sort_signs" => json!(SS::sort_signs(&ints(a, 0), &signs, &lons, rule(1))),
                    "planets_in_sign" => json!(SS::planets_in_sign(i(a, 0), &signs, &lons)),
                    "longitude_bhava_arudhas" => {
                        let table = floats(a, 1);
                        json!(SS::longitude_bhava_arudhas(f(a, 0), &|g| table[g as usize], b(a, 4), b(a, 5)))
                    }
                    other => return Err(format!("no function {other}")),
                })
            })?
        }
        other => return Err(format!("no function {other}")),
    })
}
