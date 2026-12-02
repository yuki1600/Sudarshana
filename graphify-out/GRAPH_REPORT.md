# Graph Report - Sudarshana-Revamped  (2026-12-02)

## Corpus Check
- 290 files · ~454,352 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 18 file(s) not represented in the graph (top: .css 12, (none) 4, .example 1)

## Summary
- 5874 nodes · 16121 edges · 178 communities (152 shown, 26 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 514 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `3b63ffe4`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Transits.tsx
- Panels.tsx
- Strengths.tsx
- norm360
- useChart
- Matching.tsx
- core_logic/__init__.py
- compatibility/__init__.py
- TopBar.tsx
- natal_chart/__init__.py
- api.ts
- dasa_systems/__init__.py
- Calculations.tsx
- factors.py
- Lore.tsx
- app/__init__.py
- Remedies.tsx
- server/transits.py
- re
- server/tables.py
- jhd_io.py
- chart
- calcMath.ts
- SouthGrid.tsx
- shadbala/__init__.py
- Astrocartography.tsx
- EphemerisConfig
- math
- finance.py
- MatchingCompare.tsx
- solve_longitude_crossing
- jpl_kernel/src/lib.rs
- format.ts
- Traditions.tsx
- store.ts
- Chakras.tsx
- modes.py
- charts.py
- key_info.py
- Longevity.tsx
- test_advanced_calculations.py
- panchanga.py
- tajika.py
- traditions/src/lib.rs
- places.py
- ChartReq
- lore.py
- astrocartography.py
- ephemeris/__init__.py
- Muhurta.tsx
- sign_strength.py
- avasthas.py
- muhurta.py
- windows.py
- longevity.py
- workflows.py
- MuhurtaFind.tsx
- Natal
- TestAuth
- json
- strengths.py
- varga_charts.py
- BirthData
- mode_routes.py
- view_routes.py
- to_jsonable
- translate.ts
- muhurtaMath.ts
- nakshatra.py
- server/__init__.py
- mundane_data.py
- graha.py
- _Yogas
- sign
- _db
- Finance.tsx
- hooks.ts
- Wheels.tsx
- Predictions.tsx
- auth.py
- service.py
- events.py
- Timeline.tsx
- ashtakavarga.py
- ayurdaya.py
- basics.py
- _tables
- report.py
- core_logic/transits.py
- functools
- test_pending_options.py
- Sky
- financeLanes.ts
- traditionsMath.ts
- JChart
- MatchingKutas.tsx
- Mundane.tsx
- festivals.py
- test_finance.py
- test_muhurta.py
- zones.ts
- mundaneMath.ts
- birth_of
- settings.py
- names.ts
- TestAstrocartography
- test_mundane_data.py
- Intro.tsx
- varga_longitude
- core_logic/jamakkol.py
- kalachakra.py
- steps
- mundane_rodden.py
- login
- server/chakras.py
- chart_routes.py
- remedies.py
- Places
- language.ts
- wheelGeometry.ts
- TestOAuth
- chinese_calendar.py
- dasa_routes.py
- PriceChart
- chakraTables.ts
- mundaneMath.test.ts
- oauth_callback
- place
- f
- ref_node_assert
- TestTier8GapAudits
- yoga_engine/__init__.py
- Festivals
- .sees_house
- PyResult
- TestTier6GapFixes
- mundane_finance.py
- longitude_sums.py
- Finance
- Card
- kept.ts
- Detail
- calc
- unittest
- TestTier7Engines
- .touched_by
- daily_panchanga.py
- TestJamakkol
- TestVimshottari
- host.sh
- jamakkol
- Filters
- jpl.py
- test_imports.py
- calendars.py
- BirthIn
- rodden.py
- tableRows
- deltat.py
- build_places_db.py
- EventIn
- zoneClock
- avasthaCells
- core-logic
- yogini_mrityu
- _account
- selectKeys.ts
- refresh.sh
- _bisect
- bhava_chart_sign
- jpl-kernel
- jpl-kernel
- traditions
- traditions
- dashas.py

## God Nodes (most connected - your core abstractions)
1. `useChart` - 198 edges
2. `norm360()` - 183 edges
3. `useKept()` - 111 edges
4. `Loaded()` - 98 edges
5. `EphemerisConfig` - 86 edges
6. `BirthData` - 78 edges
7. `to_jsonable()` - 66 edges
8. `supOrd()` - 66 edges
9. `JChart` - 65 edges
10. `ChartReq` - 61 edges

## Surprising Connections (you probably didn't know these)
- `separation()` --calls--> `norm360()`  [INFERRED]
  webos/core_logic/miscellany.py → webos/core_logic/utils.py
- `sun_moon_diff()` --calls--> `norm360()`  [INFERRED]
  webos/core_logic/mundane.py → webos/core_logic/utils.py
- `diff()` --calls--> `norm360()`  [INFERRED]
  webos/core_logic/mundane.py → webos/core_logic/utils.py
- `rel_pos()` --calls--> `norm360()`  [INFERRED]
  webos/core_logic/mundane.py → webos/core_logic/utils.py
- `edge()` --calls--> `inside()`  [INFERRED]
  webos/server/strengths.py → webos/core_logic/tests/test_astrocartography.py

## Import Cycles
- 3-file cycle: `webos/web/src/Chakras.tsx -> webos/web/src/Modes.tsx -> webos/web/src/Starlight.tsx -> webos/web/src/Chakras.tsx`
- 3-file cycle: `webos/web/src/Modes.tsx -> webos/web/src/Starlight.tsx -> webos/web/src/StarSettings.tsx -> webos/web/src/Modes.tsx`
- 3-file cycle: `webos/web/src/Settings.tsx -> webos/web/src/deviceCharts.ts -> webos/web/src/Windows.tsx -> webos/web/src/Settings.tsx`
- 3-file cycle: `webos/web/src/Settings.tsx -> webos/web/src/StarSettings.tsx -> webos/web/src/Windows.tsx -> webos/web/src/Settings.tsx`
- 3-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/tithi_pravesha.py -> webos/core_logic/time_search.py -> webos/core_logic/__init__.py`
- 3-file cycle: `webos/core_logic/ephemeris/__init__.py -> webos/core_logic/ephemeris/sunrise.py -> webos/core_logic/time_search.py -> webos/core_logic/ephemeris/__init__.py`
- 3-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/ayurdaya.py -> webos/core_logic/shadbala/__init__.py -> webos/core_logic/__init__.py`
- 3-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/ayurdaya.py -> webos/core_logic/yoga_engine/__init__.py -> webos/core_logic/__init__.py`
- 3-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/ephemeris/__init__.py -> webos/core_logic/ephemeris/config.py -> webos/core_logic/__init__.py`
- 4-file cycle: `webos/web/src/Modes.tsx -> webos/web/src/Starlight.tsx -> webos/web/src/Windows.tsx -> webos/web/src/Settings.tsx -> webos/web/src/Modes.tsx`
- 4-file cycle: `webos/web/src/Modes.tsx -> webos/web/src/Panels.tsx -> webos/web/src/Windows.tsx -> webos/web/src/Settings.tsx -> webos/web/src/Modes.tsx`
- 4-file cycle: `webos/web/src/Settings.tsx -> webos/web/src/StarSettings.tsx -> webos/web/src/deviceCharts.ts -> webos/web/src/Windows.tsx -> webos/web/src/Settings.tsx`
- 4-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/ephemeris/__init__.py -> webos/core_logic/ephemeris/sunrise.py -> webos/core_logic/time_search.py -> webos/core_logic/__init__.py`
- 4-file cycle: `webos/core_logic/ephemeris/__init__.py -> webos/core_logic/ephemeris/build.py -> webos/core_logic/ephemeris/sunrise.py -> webos/core_logic/time_search.py -> webos/core_logic/ephemeris/__init__.py`
- 4-file cycle: `webos/core_logic/ephemeris/__init__.py -> webos/core_logic/ephemeris/day.py -> webos/core_logic/ephemeris/sunrise.py -> webos/core_logic/time_search.py -> webos/core_logic/ephemeris/__init__.py`
- 4-file cycle: `webos/core_logic/ephemeris/__init__.py -> webos/core_logic/ephemeris/points.py -> webos/core_logic/ephemeris/sunrise.py -> webos/core_logic/time_search.py -> webos/core_logic/ephemeris/__init__.py`
- 4-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/ayurdaya.py -> webos/core_logic/key_info.py -> webos/core_logic/dasa_systems/__init__.py -> webos/core_logic/__init__.py`
- 4-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/ayurdaya.py -> webos/core_logic/shadbala/__init__.py -> webos/core_logic/shadbala/engine.py -> webos/core_logic/__init__.py`
- 4-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/ayurdaya.py -> webos/core_logic/yoga_engine/__init__.py -> webos/core_logic/dasa_systems/__init__.py -> webos/core_logic/__init__.py`
- 4-file cycle: `webos/core_logic/__init__.py -> webos/core_logic/ayurdaya.py -> webos/core_logic/yoga_engine/__init__.py -> webos/core_logic/shadbala/__init__.py -> webos/core_logic/__init__.py`

## Communities (178 total, 26 thin omitted)

### Community 0 - "Transits.tsx"
Cohesion: 0.03
Nodes (149): About(), AheadEvent, Basics, CalendarRow, CorrelationRow, DomainAhead, Jamakkol, JamakkolPoint (+141 more)

### Community 1 - "Panels.tsx"
Cohesion: 0.03
Nodes (106): api, AvView, GrahaInsight, Strengths, lordsOf(), degText(), useTopVarga(), tr() (+98 more)

### Community 2 - "Strengths.tsx"
Cohesion: 0.04
Nodes (106): DasaPeriod, PindaTransits, Table, TransitVisit, YogaBasis, YogaListRow, YogaRow, Calculations() (+98 more)

### Community 3 - "norm360"
Cohesion: 0.04
Nodes (50): by_sign(), compare_vimshottari_seeds(), _armc_from_mc(), _asc1(), _asc_from_armc(), bhava_spans(), _check_latitude(), compute_campanus_houses() (+42 more)

### Community 4 - "useChart"
Cohesion: 0.06
Nodes (93): AccountPanel(), themeNow(), AspectTable, currentSettings(), savePerDasa(), saveSettings(), SettingGroup, Bitmap (+85 more)

### Community 5 - "Matching.tsx"
Cohesion: 0.07
Nodes (50): chartName(), MatchPart, copyBitmap(), CSS_VARS, downloadBlob(), inline(), sharePng(), toClipboard() (+42 more)

### Community 6 - "core_logic/__init__.py"
Cohesion: 0.04
Nodes (36): compute_chandra_kalanal_chakra(), compute_kalachakra_directional_wheel(), compute_kota_chakra_structure(), compute_kurma_chakra(), compute_lagna_navatara_and_special_nakshatras(), compute_sarvatobhadra_vedhas(), compute_shoola_chakra(), compute_sudarshana_chakra() (+28 more)

### Community 7 - "compatibility/__init__.py"
Cohesion: 0.05
Nodes (35): get_natural_relationship(), compute_ancillary_kootas(), compute_dashakoota(), compare_charts(), mars(), relation(), _place_class(), _who() (+27 more)

### Community 8 - "TopBar.tsx"
Cohesion: 0.05
Nodes (79): CHART_FILES, ChartFormat, Choice, CloudChart, RoddenChart, Settings, SharedChart, moveTo() (+71 more)

### Community 9 - "natal_chart/__init__.py"
Cohesion: 0.03
Nodes (28): compute_aspect_details(), compute_parasara_drik_virupas(), evaluate_planetary_sambandha(), get_houses_owned_by_planet(), compute_all_graha_arudhas(), compute_arudha_pada(), compute_graha_arudha(), chara_karaka_slots() (+20 more)

### Community 10 - "api.ts"
Cohesion: 0.03
Nodes (76): AmsaRow, AskResult, Astro, auth, authPost(), AvakahadaReading, BarPanel, CalcTopic (+68 more)

### Community 11 - "dasa_systems/__init__.py"
Cohesion: 0.06
Nodes (39): periods(), ak_kendradi_rasi_dasa(), brahma_dasa(), brahma_planet(), chakra_dasa(), chara_knrao_dasa(), chara_parasara_dasa(), chara_rangacharya_dasa() (+31 more)

### Community 12 - "Calculations.tsx"
Cohesion: 0.08
Nodes (78): nowMoment(), ABBR, Angle(), Antardasa(), Aprakasha(), arcGap(), Argala(), Arudha() (+70 more)

### Community 13 - "factors.py"
Cohesion: 0.08
Nodes (41): _apart(), side(), _house(), _sign(), _sign_dignity(), ab(), alone(), carry() (+33 more)

### Community 14 - "Lore.tsx"
Cohesion: 0.06
Nodes (73): BhavaLore, BhavaReading, GrahaLore, JivaAjiva, LoreFacts, LoreLink, LoreQuote, LoreSide (+65 more)

### Community 15 - "app/__init__.py"
Cohesion: 0.06
Nodes (42): JhdReq, dasa_list(), calculations_topics(), colors(), export_jhd(), ExportReq, _gzipped(), ini_export() (+34 more)

### Community 16 - "Remedies.tsx"
Cohesion: 0.07
Nodes (60): RemediesChartFlags, RemedyBphsEntry, RemedyVaishnavaTopic, CHAPTERS, FACTS, Graha(), Level, LEVELS (+52 more)

### Community 17 - "server/transits.py"
Cohesion: 0.06
Nodes (39): is_combust(), in_gandanta(), _iso(), samvatsaras(), year(), at(), combust(), refine() (+31 more)

### Community 18 - "re"
Cohesion: 0.08
Nodes (19): TestPointNames, asc_off(), born(), chart(), coord(), event(), facts(), fields() (+11 more)

### Community 19 - "server/tables.py"
Cohesion: 0.06
Nodes (47): _points(), ChartSpec, relationships(), anga_grahas(), aspect_evaluation(), avasthas(), _avasthas(), avasthas_parashara() (+39 more)

### Community 20 - "jhd_io.py"
Cohesion: 0.06
Nodes (12): decode_hm(), encode_hm(), parse_jhd_file(), parse_jhd_string(), serialize_to_jhd(), to_birth_data(), diff(), TestEphemerisOracle (+4 more)

### Community 21 - "chart"
Cohesion: 0.06
Nodes (8): chart(), row(), TestMarakas, TestPlacement, TestReductions, TestRules, TestThreePairs, TestYears

### Community 22 - "calcMath.ts"
Cohesion: 0.06
Nodes (50): antardasas(), aprakasha(), arcYears(), arudha(), ascendant(), charaKarakas(), clockHours(), d12Sign() (+42 more)

### Community 23 - "SouthGrid.tsx"
Cohesion: 0.11
Nodes (51): ChartPanel, bhavaOfBox(), bodyKind(), bodySizes, Box, columns(), degOf(), ems() (+43 more)

### Community 24 - "shadbala/__init__.py"
Cohesion: 0.06
Nodes (24): graha_avasthas(), compute_dig_bala(), compute_drekkana_bala(), compute_full_shadbala(), compute_graha_yuddha_bala(), compute_kendradi_bala(), compute_nathonnatha_bala(), compute_ojayugmarasyamsa_bala() (+16 more)

### Community 25 - "Astrocartography.tsx"
Cohesion: 0.08
Nodes (43): AstroBand, AstroLine, AREAS, Astrocartography(), Bands(), bandSpots(), cityMarks(), COPIES (+35 more)

### Community 26 - "EphemerisConfig"
Cohesion: 0.07
Nodes (26): EphemerisConfig, body_longitude(), _crossing(), cusps_by_reference(), ecliptic_rise_set(), event_period(), fortnight(), half_cycle_period() (+18 more)

### Community 27 - "math"
Cohesion: 0.08
Nodes (24): _angdist(), _ascension(), _asin(), ayanamsa(), chart(), _day_arc(), _equation_of_time(), _fold() (+16 more)

### Community 28 - "finance.py"
Cohesion: 0.07
Nodes (32): _bar_ends(), blocks_events(), ccxt_ohlc(), check_span(), _conjunctions(), _eclipses(), events(), _events() (+24 more)

### Community 29 - "MatchingCompare.tsx"
Cohesion: 0.07
Nodes (51): MatchCompare, MatchKuja, MatchSide, natural, ab(), AGE, ALERT, AMSA_TONE() (+43 more)

### Community 30 - "solve_longitude_crossing"
Cohesion: 0.06
Nodes (21): compute_fortnight_ingress(), diff(), compute_lunar_new_year(), sun_moon_diff(), compute_solar_month_ingress(), compute_solar_new_year(), compute_year_lords(), find_planetary_aspect_event() (+13 more)

### Community 31 - "jpl_kernel/src/lib.rs"
Cohesion: 0.08
Nodes (17): AU_KM, C, frames(), GMB, J2000, KERNEL, M3, MEAN_NODE_DIST (+9 more)

### Community 32 - "format.ts"
Cohesion: 0.07
Nodes (46): BestDasa, DasaItem, DasaLevel, Home, PerDasa, SettingOption, Inspector(), PlaceSearch() (+38 more)

### Community 33 - "Traditions.tsx"
Cohesion: 0.10
Nodes (47): TraditionExtra, TraditionPart, ABBR, BA_ZHAI, Box(), Chinese(), ChineseChart(), Count() (+39 more)

### Community 34 - "store.ts"
Cohesion: 0.09
Nodes (31): Birth, ChartSpec, DasaEvent, Meta, Recast, BarOrder, SaveTo, Item (+23 more)

### Community 35 - "Chakras.tsx"
Cohesion: 0.06
Nodes (48): ChakraOptions, Chakras, SpecialPoint, ABBR27, ABBR28, ASPECT, BASE_POINTS, BENEFICS (+40 more)

### Community 36 - "modes.py"
Cohesion: 0.07
Nodes (25): add_months(), angular_return(), _at(), _body(), _chart(), _eclipse(), entry_chart(), lifecycle() (+17 more)

### Community 37 - "charts.py"
Cohesion: 0.08
Nodes (29): group(), argala_signs(), _arudhas(), bodies(), _boxed(), _check(), _duration(), highlight() (+21 more)

### Community 38 - "key_info.py"
Cohesion: 0.07
Nodes (23): anga_graha(), aspect_evaluation_row(), aspected_stars(), brahma_rudra_maheswara(), drekkana_labels(), latta_star(), _lord28(), lords_of_sign() (+15 more)

### Community 39 - "Longevity.tsx"
Cohesion: 0.09
Nodes (44): Ages, LgBody, LongevityData, LongevityHeadline, LongevitySection, ageAt(), ages(), at() (+36 more)

### Community 40 - "test_advanced_calculations.py"
Cohesion: 0.08
Nodes (17): compute_all_planetary_friendships(), compute_panchadha_maitri(), compute_rasi_drishti(), compute_tatkalika_relationship(), compute_22nd_drekkana(), compute_64th_navamsha(), compute_all_malicious_divisions(), compute_drekkana() (+9 more)

### Community 41 - "panchanga.py"
Cohesion: 0.09
Nodes (17): evaluate_maraka_grahas(), find_laghu_parasari_raja_yogas(), compute_bhava_tithis(), compute_durmuhurta_timings(), compute_full_panchanga(), compute_gowri_panchangam(), compute_karana(), compute_muhurta_timings() (+9 more)

### Community 42 - "tajika.py"
Cohesion: 0.07
Nodes (18): compute_all_50_sahams(), resolve_body_coord(), saham_coverage(), check_ithasala_ishrafa_yoga(), check_tajika_aspect(), compute_muntha(), compute_sahams(), detect_16_tajika_yogas() (+10 more)

### Community 43 - "traditions/src/lib.rs"
Cohesion: 0.04
Nodes (4): ALL_ASPECTS, CLASSICAL, HOUSES, month_stem()

### Community 44 - "places.py"
Cohesion: 0.15
Nodes (10): _connect(), countries(), _db_path(), _elevation_sql(), _place_dict(), search(), _search_geonames(), states() (+2 more)

### Community 45 - "ChartReq"
Cohesion: 0.10
Nodes (38): ChartReq, AheadReq, AskReq, astrocartography(), AstroReq, chart_ask(), DomainReq, festivals() (+30 more)

### Community 46 - "lore.py"
Cohesion: 0.08
Nodes (17): bhava(), bhava_reading(), _dignities(), graha(), _load(), nakshatra(), rashi(), _relations() (+9 more)

### Community 47 - "astrocartography.py"
Cohesion: 0.06
Nodes (25): armc_curves(), band_areas(), bands(), crossings(), at(), edge(), ecliptic_poles(), _equatorial() (+17 more)

### Community 48 - "ephemeris/__init__.py"
Cohesion: 0.06
Nodes (45): build_chart(), _ayanamsa_first(), _ayanamsa_spec(), ayanamsa_value(), _ayanamsa_value(), _calc_flags(), _computed(), _delta_t() (+37 more)

### Community 49 - "Muhurta.tsx"
Cohesion: 0.08
Nodes (42): FestivalCalendar, Festivals, LunarSystem, MuhurtaDay, Place, calLabel(), calTip(), DayView() (+34 more)

### Community 50 - "sign_strength.py"
Cohesion: 0.07
Nodes (19): _aspect_score(), dasa_sign_lord(), _deg(), direction_override(), graha_arudha(), longitude_bhava_arudhas(), owns_sign(), planets_in_sign() (+11 more)

### Community 51 - "avasthas.py"
Cohesion: 0.07
Nodes (17): compute_baalaadi_avastha(), compute_comprehensive_planetary_avasthas(), compute_deeptaadi_avastha(), compute_jagrataadi_avastha(), compute_lajjitadi_avastha(), _jh_owns(), compute_vaiseshikamsa(), compute_vimsopaka_bala() (+9 more)

### Community 52 - "muhurta.py"
Cohesion: 0.09
Nodes (21): rows(), _at(), chandra_house(), _combust(), day(), events(), find(), intersect() (+13 more)

### Community 53 - "windows.py"
Cohesion: 0.07
Nodes (20): _bhavas(), _bodies(), house_type(), houses(), kp(), mars_bhavas(), _dignity(), graha_insights() (+12 more)

### Community 54 - "longevity.py"
Cohesion: 0.13
Nodes (33): _ad_item(), _age(), _amsa_table(), _arc_table(), ashtakavarga_section(), _body(), _chip(), _date() (+25 more)

### Community 55 - "workflows.py"
Cohesion: 0.07
Nodes (19): compute_angular_separation_return(), separation(), angular_return(), ardra_pravesha(), chart_at_jd(), dasa_transit_correlation(), entry_chart(), find_transit() (+11 more)

### Community 56 - "MuhurtaFind.tsx"
Cohesion: 0.11
Nodes (39): Festival, FestivalDate, FestivalDay, FestivalTime, MuhurtaEvent, MuhurtaFind, MuhurtaJudged, MuhurtaWindow (+31 more)

### Community 57 - "Natal"
Cohesion: 0.10
Nodes (10): amsayu(), _clean(), death_circumstances(), _lagna_lord_with(), marakas(), Natal, placement(), _reductions() (+2 more)

### Community 58 - "TestAuth"
Cohesion: 0.09
Nodes (3): hash_password(), reset_password(), TestAuth

### Community 59 - "json"
Cohesion: 0.16
Nodes (14): area(), load(), main(), parts(), path(), simplify(), write(), build() (+6 more)

### Community 60 - "strengths.py"
Cohesion: 0.09
Nodes (23): prastara_tables(), ashtakavarga_of(), ashtakavarga_view(), bar_group(), bars_of(), cusp_bala_of(), _motion(), pinda_transits() (+15 more)

### Community 61 - "varga_charts.py"
Cohesion: 0.16
Nodes (30): _cn_le(), custom_varga(), d10(), d108(), d11(), d12(), d144(), d16() (+22 more)

### Community 62 - "BirthData"
Cohesion: 0.12
Nodes (24): BirthData, _apparent_ecliptic(), refr(), TestMeridianAndRefraction, available(), chinese(), compute(), _date() (+16 more)

### Community 63 - "mode_routes.py"
Cohesion: 0.12
Nodes (31): _found(), AngularReq, CalendarReq, change_timezone(), CorrelationReq, LifecycleReq, mode_angular_return(), mode_lifecycle() (+23 more)

### Community 64 - "view_routes.py"
Cohesion: 0.10
Nodes (31): amsa(), AmsaReq, ashtakavarga(), AshtakavargaReq, aspect_table(), AspectTableReq, bars(), BarsReq (+23 more)

### Community 65 - "to_jsonable"
Cohesion: 0.12
Nodes (32): to_jsonable(), amsa(), ashtakavarga(), aspect_table(), astrocartography(), bars(), best_dasa(), bhava_reading() (+24 more)

### Community 66 - "translate.ts"
Cohesion: 0.10
Nodes (33): GRAMMAR, loaded, PAKSHA, SIGN_ABBR, SIGN_KEYS, wordsFor(), add(), ASPIRATE (+25 more)

### Community 67 - "muhurtaMath.ts"
Cohesion: 0.11
Nodes (32): AVOID_BAND, bandsOf(), Dial(), GOOD_BAND, Hit, Pick, PLANET, PopInfo (+24 more)

### Community 68 - "nakshatra.py"
Cohesion: 0.11
Nodes (17): _by_lord(), _conditional(), _cycle(), dasa_seed(), _elongation(), _forward_subs(), group_dasa(), karana_chaturaseeti_dasa() (+9 more)

### Community 69 - "server/__init__.py"
Cohesion: 0.06
Nodes (11): BodyLimit, ephemeris_unavailable(), host_ok(), signed_in_only(), swiss_ephemeris_error(), client(), TestSecurity, Timeline (+3 more)

### Community 70 - "mundane_data.py"
Cohesion: 0.08
Nodes (18): dataset(), dropped(), _eclipses(), _event_factors(), _factors(), _file(), _files(), _index() (+10 more)

### Community 71 - "graha.py"
Cohesion: 0.10
Nodes (15): _md(), _ak_graha_years(), ak_kendradi_graha_dasa(), buddhi_gati_dasa(), _count_to(), _graha_order(), karaka_dasa(), karakas() (+7 more)

### Community 72 - "_Yogas"
Cohesion: 0.18
Nodes (3): owns(), rasi_drishti(), _Yogas

### Community 73 - "sign"
Cohesion: 0.18
Nodes (7): chart(), result(), row(), sign(), TestConditions, TestSelection, TestStrength

### Community 74 - "_db"
Cohesion: 0.11
Nodes (28): change_password(), _check_room(), _db(), delete_account(), delete_chart(), delete_feedback(), delete_shared(), find_users() (+20 more)

### Community 75 - "Finance.tsx"
Cohesion: 0.08
Nodes (31): FinanceBar, FinanceEvent, FinanceEventKind, FinanceSuggest, barAt(), Change, changeOver(), dayStart() (+23 more)

### Community 76 - "hooks.ts"
Cohesion: 0.11
Nodes (24): CREDITS, Emblem(), BUILT_IN, shrink(), Account, onSettings(), SavedTheme, backdropClose() (+16 more)

### Community 77 - "Wheels.tsx"
Cohesion: 0.12
Nodes (30): WheelSlot, Avakahada(), band(), Bodies(), cls(), Kota(), KOTA_ZONES, Kurma() (+22 more)

### Community 78 - "Predictions.tsx"
Cohesion: 0.13
Nodes (27): Answer, Answers, answerText(), chartKey(), COUNTS, EMPTY, EVENT_KINDS, Facts (+19 more)

### Community 79 - "auth.py"
Cohesion: 0.07
Nodes (28): AccountIn, AvatarIn, ChartIn, _check_names(), _check_terms(), DeleteIn, FactsIn, FeedbackIn (+20 more)

### Community 80 - "service.py"
Cohesion: 0.10
Nodes (19): festivals(), _festivals(), lifecycle(), locate_event(), _mode_s(), muhurta_day(), _muhurta_day(), muhurta_find() (+11 more)

### Community 81 - "events.py"
Cohesion: 0.11
Nodes (12): _builder_key(), event_dasa(), event_years(), fitted_to_span(), locate_event(), nakshatra_progression_arc(), sub_periods(), sum_of_longitudes() (+4 more)

### Community 82 - "Timeline.tsx"
Cohesion: 0.15
Nodes (28): SkyPlace, TimelineYear, TimeSpan, ab(), ABBR, Conjunctions(), date(), dms() (+20 more)

### Community 83 - "ashtakavarga.py"
Cohesion: 0.11
Nodes (13): ashtakavarga_tables(), compute_ashtakavarga_ayurdaya(), compute_bav_and_sav(), compute_bhava_driven_sav(), compute_eight_contributor_sav(), compute_prastara_ashtakavarga(), compute_shodhya_pinda(), compute_shodhya_pinda_sensitive_points() (+5 more)

### Community 84 - "ayurdaya.py"
Cohesion: 0.09
Nodes (14): _arc_span(), arc_years(), ashtakavarga_years(), class_of_years(), _degrees(), _lagna_cut(), lagna_years(), maraka_stars() (+6 more)

### Community 85 - "basics.py"
Cohesion: 0.10
Nodes (17): amsa_rulers(), basics(), body_group(), core_info(), _dms(), extra_points(), _hms(), _hms12() (+9 more)

### Community 86 - "_tables"
Cohesion: 0.12
Nodes (16): _tables(), _aspects(), _clock(), _dp_line(), _entries(), _ephemeris(), laghu_parasari(), monthly_text() (+8 more)

### Community 87 - "report.py"
Cohesion: 0.12
Nodes (17): Dasa, level(), listing(), options(), _options(), _av(), basic(), chart_box() (+9 more)

### Community 88 - "core_logic/transits.py"
Cohesion: 0.11
Nodes (13): check_sade_sati(), compute_anga_graha_transits(), compute_latta_afflictions(), compute_murthi_nirnaya(), evaluate_gochara_transit(), _fold(), gochara_row(), gochara_vedha() (+5 more)

### Community 89 - "functools"
Cohesion: 0.15
Nodes (11): fit_dasa(), dasa(), _dasa(), _dasa_any(), dasa_transit(), entry_chart(), _event_dasa(), _on_dasa() (+3 more)

### Community 90 - "test_pending_options.py"
Cohesion: 0.14
Nodes (11): event_year_definition(), kp_period_date(), AmsaBala, vaiseshikamsa_counts(), bhava_arudhas(), _amsa(), TestAvasthaCompound, TestEventYearDefinition (+3 more)

### Community 91 - "Sky"
Cohesion: 0.15
Nodes (6): _calendar(), _days(), _eclipses(), _entry(), _parana(), Sky

### Community 92 - "financeLanes.ts"
Cohesion: 0.14
Nodes (20): barAxis(), barTicks(), DOTS, fitLanes(), fromClock(), GAP, laneHeight(), laneRows() (+12 more)

### Community 93 - "traditionsMath.ts"
Cohesion: 0.11
Nodes (22): AZTEC_SIGNS, BRANCH_ANIMALS, BRANCH_HANZI, BRANCHES, branchIndex(), FLIGHT, flyStars(), LO_SHU (+14 more)

### Community 94 - "JChart"
Cohesion: 0.13
Nodes (8): best_dasa(), _conditions(), _dignity(), _house(), _lord(), _strength(), JChart, rasi_bhukta_vimsottari_dasa()

### Community 95 - "MatchingKutas.tsx"
Cohesion: 0.13
Nodes (23): MatchDetail, graveDoshas(), kujaOwn(), kutaTone(), Score(), Shortlist(), upFirst(), ASHTA_ABOUT (+15 more)

### Community 96 - "Mundane.tsx"
Cohesion: 0.09
Nodes (17): ABOUT, Col, COLS, DATE, KIND, Listing, ListKey, needs() (+9 more)

### Community 97 - "festivals.py"
Cohesion: 0.16
Nodes (9): calendars(), criteria(), data(), _month_name(), _sign(), _solar_name(), tithi_text(), view() (+1 more)

### Community 98 - "test_finance.py"
Cohesion: 0.14
Nodes (7): finance_events(), fetch(), FinanceApi, FinanceEvents, mercury(), ms(), post()

### Community 99 - "test_muhurta.py"
Cohesion: 0.11
Nodes (6): Bala, day(), Eras, find(), FindMuhurta, MuhurtaDay

### Community 100 - "zones.ts"
Cohesion: 0.21
Nodes (18): place(), ZoneInput(), ZONE_COUNTRY, browserZone(), countryOf(), guessZone(), HALF_HOURS, offsetOf() (+10 more)

### Community 101 - "mundaneMath.ts"
Cohesion: 0.11
Nodes (20): categories(), categoryOf(), Cell, chiSquareP(), compare(), Confidence, DatasetName, DATASETS (+12 more)

### Community 102 - "birth_of"
Cohesion: 0.14
Nodes (5): birth_of(), sections(), table(), TestLongevity, TestBhavaReading

### Community 103 - "settings.py"
Cohesion: 0.10
Nodes (9): _add(), amsa_bala(), _ch(), config(), _degrees(), jchart(), schema(), varga_options() (+1 more)

### Community 104 - "names.ts"
Cohesion: 0.12
Nodes (19): CHART_LABELS, KEYS, labels(), SANSKRIT, SANSKRIT_SIGNS, shown(), signName(), bodyLabel() (+11 more)

### Community 105 - "TestAstrocartography"
Cohesion: 0.21
Nodes (5): house_with(), lon_at(), post(), TestAstrocartography, wrap()

### Community 106 - "test_mundane_data.py"
Cohesion: 0.11
Nodes (4): Patterns, Records, calibrate(), sector_of()

### Community 107 - "Intro.tsx"
Cohesion: 0.19
Nodes (18): around(), circle(), design(), petal(), polar(), Pt, quad(), R (+10 more)

### Community 108 - "varga_longitude"
Cohesion: 0.12
Nodes (10): longitude_correlation(), amsa_ruler(), d150(), d30_unequal_longitude(), _nadi_index(), _reversing(), sub_varga(), varga_longitude() (+2 more)

### Community 109 - "core_logic/jamakkol.py"
Cohesion: 0.14
Nodes (8): aarudam(), jama_grahas(), jamam(), kalam_points(), kavippu(), points(), udayam(), veethi()

### Community 110 - "kalachakra.py"
Cohesion: 0.18
Nodes (7): kalachakra_dasa(), kalachakra_pada(), kalachakra_row(), kalachakra_rule(), _kc_table_row(), _kc_wrap(), sudarsana_rule()

### Community 111 - "steps"
Cohesion: 0.11
Nodes (17): run, jobs, unittest, python, name, working-directory, name, run (+9 more)

### Community 112 - "mundane_rodden.py"
Cohesion: 0.13
Nodes (13): countries(), hms(), km(), main(), match(), name_of(), new_record(), research() (+5 more)

### Community 113 - "login"
Cohesion: 0.16
Nodes (10): check_password(), _client(), _digest(), _guard(), login(), logout(), logout_all(), _own_password() (+2 more)

### Community 114 - "server/chakras.py"
Cohesion: 0.15
Nodes (7): avakahada(), _base_star(), _bodies(), ghataka_day(), _natal_point(), special_point(), wheels()

### Community 115 - "chart_routes.py"
Cohesion: 0.15
Nodes (13): basics(), BhavaReadingReq, chart(), graha_insights(), GrahaInsightsReq, houses(), HousesReq, kp() (+5 more)

### Community 116 - "remedies.py"
Cohesion: 0.20
Nodes (9): _abhukta_mula(), calculation_topics(), chart_flags(), _jyeshtha_gandanta(), _load(), _moon_gandanta(), _near_eclipse(), _sankranti() (+1 more)

### Community 117 - "Places"
Cohesion: 0.12
Nodes (8): aliases(), founding(), moment_of_listing(), open_time(), Places, rodden_listing(), rodden_of(), zone()

### Community 118 - "language.ts"
Cohesion: 0.19
Nodes (16): attr(), ATTRS, back, cache, listen(), listeners, observer, ordinals() (+8 more)

### Community 119 - "wheelGeometry.ts"
Cohesion: 0.15
Nodes (14): CHANDRA, KALA, KOTA_X, KOTA_Y, pack(), Point, Row, rowsOf() (+6 more)

### Community 121 - "chinese_calendar.py"
Cohesion: 0.21
Nodes (6): _day(), _end(), lunar_date(), new_moon_by(), next_new_moon(), TestChineseCalendar

### Community 122 - "dasa_routes.py"
Cohesion: 0.30
Nodes (10): best_dasa(), dasa(), dasa_transit(), DasaReq, entry_chart(), locate_event(), LocateReq, _on_dasa() (+2 more)

### Community 123 - "PriceChart"
Cohesion: 0.20
Nodes (15): aspectSide(), aspectW(), bandColor(), eventAbbr(), eventActor(), eventColor(), grahaStyle(), isAspect() (+7 more)

### Community 124 - "chakraTables.ts"
Cohesion: 0.20
Nodes (12): GHATAKA, GhatakaDay, ghatakaHits(), MONTHS, SHALAKA, shalakaPartner(), SYLLABLES, TARA_KIND (+4 more)

### Community 125 - "mundaneMath.test.ts"
Cohesion: 0.15
Nodes (12): fmtDate(), FactorRow, NO_FILTER, bce, draw, india, quake, unsworn (+4 more)

### Community 126 - "oauth_callback"
Cohesion: 0.19
Nodes (9): _back(), _creds(), _fetch(), _home(), https(), oauth_callback(), oauth_start(), _redirect_uri() (+1 more)

### Community 127 - "place"
Cohesion: 0.31
Nodes (18): aberrate(), add(), at(), cross(), deflect(), dot(), from_ecliptic(), moon() (+10 more)

### Community 128 - "f"
Cohesion: 0.23
Nodes (10): children(), move(), dasa_year_mapper(), advance(), f(), local(), rebased(), to_date() (+2 more)

### Community 129 - "ref_node_assert"
Cohesion: 0.32
Nodes (3): plan, nameAnka(), SYLLABLES

### Community 132 - "Festivals"
Cohesion: 0.27
Nodes (3): dates(), Festivals, items()

### Community 134 - "PyResult"
Cohesion: 0.21
Nodes (14): chinese(), extra_bodies(), houses(), iching(), input(), lalkitab(), norm(), num() (+6 more)

### Community 136 - "mundane_finance.py"
Cohesion: 0.06
Nodes (41): big_companies(), build(), home(), listings(), match(), reference(), trusted(), yahoo_day() (+33 more)

### Community 137 - "longitude_sums.py"
Cohesion: 0.25
Nodes (3): label(), part_in_division(), rows()

### Community 138 - "Finance"
Cohesion: 0.20
Nodes (11): FinanceOhlc, eventMatches(), EventsMenu(), Finance(), fmtPrice(), fmtWhen(), nearestBar(), safeZone() (+3 more)

### Community 139 - "Card"
Cohesion: 0.22
Nodes (11): cap(), Card(), facts(), fmtYear(), money(), num(), outcomeOf(), Overview() (+3 more)

### Community 140 - "kept.ts"
Cohesion: 0.36
Nodes (8): chain, Changes, flush(), leave(), pending, pull(), send(), watch()

### Community 141 - "Detail"
Cohesion: 0.33
Nodes (9): Badge(), Detail(), fmtTime(), shortName(), useAdd(), useOpen(), foundingOf(), titleOf() (+1 more)

### Community 142 - "calc"
Cohesion: 0.32
Nodes (5): calc(), jpl_kernel(), kernel(), load(), naif()

### Community 143 - "unittest"
Cohesion: 0.06
Nodes (9): _build_249_sub_table(), compute_cuspal_sub_lords(), compute_kp_significators(), get_kp_ruling_planets(), get_kp_sub_levels(), get_kp_sub_lords(), resolve_kp_horary_number(), TestDeltaT (+1 more)

### Community 149 - "host.sh"
Cohesion: 0.52
Nodes (5): admin(), alive(), halt(), keep(), host.sh script

### Community 150 - "jamakkol"
Cohesion: 0.29
Nodes (4): chart_ask(), jamakkol(), panel(), _with_houses()

### Community 151 - "Filters"
Cohesion: 0.38
Nodes (7): byKind(), Filters(), MultiPick(), applyFilter(), countBy(), indicesOf(), kindOf()

### Community 152 - "jpl.py"
Cohesion: 0.06
Nodes (12): asc2eph(), _curl(), fetch_jpl_file(), text(), fetch_jpl_files(), fetch_kernel(), KernelSwe, _sha256() (+4 more)

### Community 156 - "BirthIn"
Cohesion: 0.11
Nodes (21): angular_return(), basics(), BirthIn, build_chart(), calendar(), chakras(), correlation(), _domain() (+13 more)

### Community 157 - "rodden.py"
Cohesion: 0.21
Nodes (5): chart(), facts(), listing(), _query(), with_death()

### Community 158 - "tableRows"
Cohesion: 0.47
Nodes (6): cellText(), colActive(), ColMenu(), DataTable(), tableRows(), cellMatches()

### Community 160 - "build_places_db.py"
Cohesion: 0.19
Nodes (12): build_fts(), download(), ensure(), iter_dump(), load_admin1(), load_countries(), load_places(), log() (+4 more)

### Community 162 - "zoneClock"
Cohesion: 0.40
Nodes (5): flagParts(), fullWhen(), pad2(), shortWhen(), zoneClock()

### Community 163 - "avasthaCells"
Cohesion: 0.60
Nodes (5): avasthaCells(), firsts(), lajTone(), moodTone(), short()

### Community 165 - "yogini_mrityu"
Cohesion: 0.50
Nodes (3): part(), yogini_mrityu(), place()

### Community 167 - "selectKeys.ts"
Cohesion: 0.83
Nodes (3): onKey(), starts(), startSelectKeys()

### Community 176 - "dashas.py"
Cohesion: 0.10
Nodes (17): chara_sign_years(), compute_chara_dasa(), compute_narayana_dasa_timeline(), compute_narayana_dasa_years(), compute_narayana_sign_order(), compute_vimshottari_balance(), compute_vimshottari_tree(), node() (+9 more)

## Knowledge Gaps
- **6 isolated node(s):** `jpl-kernel`, `jpl-kernel`, `traditions`, `traditions`, `core-logic` (+1 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 2023 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **26 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `norm360()` connect `norm360` to `f`, `core_logic/__init__.py`, `compatibility/__init__.py`, `natal_chart/__init__.py`, `dasa_systems/__init__.py`, `factors.py`, `unittest`, `jhd_io.py`, `shadbala/__init__.py`, `math`, `solve_longitude_crossing`, `test_advanced_calculations.py`, `panchanga.py`, `tajika.py`, `dashas.py`, `ephemeris/__init__.py`, `avasthas.py`, `workflows.py`, `core_logic/transits.py`?**
  _High betweenness centrality (0.026) - this node is a cross-community bridge._
- **Are the 78 inferred relationships involving `norm360()` (e.g. with `compute_aspect_details()` and `compute_parasara_drik_virupas()`) actually correct?**
  _`norm360()` has 78 INFERRED edges - model-reasoned connections that need verification._
- **What connects `jpl-kernel`, `jpl-kernel`, `traditions` to the rest of the system?**
  _6 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Transits.tsx` be split into smaller, more focused modules?**
  _Cohesion score 0.03352856294032765 - nodes in this community are weakly interconnected._
- **Why does `TestTier7Engines` connect `TestTier7Engines` to `unittest`?**
  _High betweenness centrality (0.014) - this node is a cross-community bridge._
- **Should `Panels.tsx` be split into smaller, more focused modules?**
  _Cohesion score 0.03362290862290862 - nodes in this community are weakly interconnected._
- **Why does `Natal` connect `Natal` to `.touched_by`, `ayurdaya.py`, `.sees_house`, `core_logic/__init__.py`?**
  _High betweenness centrality (0.013) - this node is a cross-community bridge._