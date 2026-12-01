# Graph Report - Sudarshana-Revamped  (2026-12-01)

## Corpus Check
- 280 files · ~436,159 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 18 file(s) not represented in the graph (top: .css 12, (none) 5, .example 1)

## Summary
- 5695 nodes · 15422 edges · 171 communities (149 shown, 22 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 454 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `dabc2ec9`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- factors.py
- norm360
- service.py
- Strengths.tsx
- useChart
- Longevity.tsx
- rasi.py
- windows.py
- typing
- Calculations.tsx
- Natal
- tajika.py
- core_logic/__init__.py
- shadbala/__init__.py
- TopBar.tsx
- time_search.py
- SouthGrid.tsx
- re
- format.ts
- api.ts
- calcMath.ts
- server/tables.py
- key_info.py
- MatchingKutas.tsx
- avasthas.py
- dashas.py
- math
- finance.py
- chart
- app/__init__.py
- jpl_kernel/src/lib.rs
- panchanga.py
- test_advanced_calculations.py
- store.ts
- Matching.tsx
- modes.py
- Chakras.tsx
- varga_charts.py
- Remedies.tsx
- Muhurta.tsx
- Lore.tsx
- dasa_systems/__init__.py
- traditions/src/lib.rs
- places.py
- strengths.py
- workflows.py
- astrocartography.py
- sign_strength.py
- Windows.tsx
- graha_avasthas
- _Yogas
- muhurta.py
- MatchingCompare.tsx
- Request
- Traditions.tsx
- jhd_io.py
- longevity.py
- report.py
- mundane_rodden.py
- test_pending_options.py
- Astrocartography.tsx
- json
- App.tsx
- sign
- periods
- place
- TestAuth
- view_routes.py
- server/__init__.py
- mundane_data.py
- Predictions.tsx
- Mundane.tsx
- _tables
- _db
- Timeline.tsx
- Work
- translate.ts
- ayurdaya.py
- oauth_callback
- core_logic/transits.py
- events.py
- build_places_db.py
- muhurtaMath.ts
- zones.ts
- basics.py
- auth.py
- Finance.tsx
- Starlight.tsx
- _dasa_any
- ashtakavarga.py
- lore.py
- core_logic/jamakkol.py
- utils.py
- charts.py
- settings.py
- chartGeometry.ts
- festivals.py
- Intro.tsx
- Panels.tsx
- TestEphemerisAdditions
- varga_longitude
- test_finance.py
- TestAstrocartography
- _arc_span
- Sky
- house_systems.py
- kept.ts
- wheelGeometry.ts
- traditionsMath.ts
- MuhurtaFind.tsx
- steps
- TestOAuth
- server/transits.py
- marakas
- chart_routes.py
- TestTier8GapAudits
- names.ts
- dasas.py
- JChart
- yoga_engine/__init__.py
- TestTier6GapFixes
- build_world_map.py
- Festivals
- civil_day_panchanga
- Wheels.tsx
- mundaneMath.ts
- place
- TestTier7Engines
- ref_node_assert
- test_mundane_data.py
- Loaded
- amsayu
- .touched_by
- PyResult
- kalachakra_dasa
- mundane_finance.py
- longitude_sums.py
- TestVimshottari
- host.sh
- change_password
- test_muhurta.py
- drig_dasa
- file_routes.py
- Places
- cls
- Jamakkol.tsx
- arudhas.py
- jamakkol
- bhava_chart_sign
- calc
- TestJplKernel
- deltat.py
- _bisect
- rodden.py
- remedies.py
- Detail
- core-logic
- Sudarsana
- dasa_routes.py
- traditions
- refresh.sh
- traditions
- jpl-kernel
- jpl-kernel
- server/chakras.py

## God Nodes (most connected - your core abstractions)
1. `useChart` - 198 edges
2. `norm360()` - 166 edges
3. `useKept()` - 109 edges
4. `Loaded()` - 98 edges
5. `to_jsonable()` - 66 edges
6. `supOrd()` - 66 edges
7. `JChart` - 65 edges
8. `ChartReq` - 61 edges
9. `_raw()` - 61 edges
10. `_key()` - 58 edges

## Surprising Connections (you probably didn't know these)
- `edge()` --calls--> `inside()`  [INFERRED]
  server/strengths.py → core_logic/tests/test_astrocartography.py
- `at()` --calls--> `bhavas_at()`  [INFERRED]
  core_logic/astrocartography.py → server/astrocarto.py
- `aspect_evaluation()` --indirect_call--> `label()`  [INFERRED]
  server/tables.py → core_logic/longitude_sums.py
- `edge()` --indirect_call--> `inside()`  [INFERRED]
  server/transits.py → core_logic/tests/test_astrocartography.py
- `find()` --indirect_call--> `parts()`  [INFERRED]
  server/modes.py → tools/build_world_map.py

## Import Cycles
- 3-file cycle: `web/src/Chakras.tsx -> web/src/Modes.tsx -> web/src/Starlight.tsx -> web/src/Chakras.tsx`
- 3-file cycle: `web/src/Modes.tsx -> web/src/Starlight.tsx -> web/src/StarSettings.tsx -> web/src/Modes.tsx`
- 3-file cycle: `web/src/Settings.tsx -> web/src/deviceCharts.ts -> web/src/Windows.tsx -> web/src/Settings.tsx`
- 3-file cycle: `web/src/Settings.tsx -> web/src/StarSettings.tsx -> web/src/Windows.tsx -> web/src/Settings.tsx`
- 3-file cycle: `core_logic/__init__.py -> core_logic/ayurdaya.py -> core_logic/yoga_engine/__init__.py -> core_logic/__init__.py`
- 3-file cycle: `core_logic/__init__.py -> core_logic/tithi_pravesha.py -> core_logic/time_search.py -> core_logic/__init__.py`
- 3-file cycle: `core_logic/__init__.py -> core_logic/ayurdaya.py -> core_logic/shadbala/__init__.py -> core_logic/__init__.py`
- 4-file cycle: `web/src/Modes.tsx -> web/src/Starlight.tsx -> web/src/Windows.tsx -> web/src/Settings.tsx -> web/src/Modes.tsx`
- 4-file cycle: `web/src/Modes.tsx -> web/src/Panels.tsx -> web/src/Windows.tsx -> web/src/Settings.tsx -> web/src/Modes.tsx`
- 4-file cycle: `web/src/Settings.tsx -> web/src/StarSettings.tsx -> web/src/deviceCharts.ts -> web/src/Windows.tsx -> web/src/Settings.tsx`
- 4-file cycle: `core_logic/__init__.py -> core_logic/compatibility/__init__.py -> core_logic/compatibility/kuja.py -> core_logic/shadbala/engine.py -> core_logic/__init__.py`
- 4-file cycle: `core_logic/__init__.py -> core_logic/ayurdaya.py -> core_logic/shadbala/__init__.py -> core_logic/shadbala/engine.py -> core_logic/__init__.py`
- 4-file cycle: `core_logic/__init__.py -> core_logic/ayurdaya.py -> core_logic/yoga_engine/__init__.py -> core_logic/dasa_systems/__init__.py -> core_logic/__init__.py`
- 4-file cycle: `core_logic/__init__.py -> core_logic/ayurdaya.py -> core_logic/yoga_engine/__init__.py -> core_logic/shadbala/__init__.py -> core_logic/__init__.py`
- 4-file cycle: `core_logic/__init__.py -> core_logic/ayurdaya.py -> core_logic/yoga_engine/__init__.py -> core_logic/yoga_engine/catalogue.py -> core_logic/__init__.py`
- 4-file cycle: `core_logic/__init__.py -> core_logic/ayurdaya.py -> core_logic/yoga_engine/__init__.py -> core_logic/yoga_engine/engine.py -> core_logic/__init__.py`
- 4-file cycle: `core_logic/__init__.py -> core_logic/ayurdaya.py -> core_logic/key_info.py -> core_logic/dasa_systems/__init__.py -> core_logic/__init__.py`
- 5-file cycle: `web/src/Account.tsx -> web/src/Modes.tsx -> web/src/Panels.tsx -> web/src/Windows.tsx -> web/src/Settings.tsx -> web/src/Account.tsx`
- 5-file cycle: `web/src/Account.tsx -> web/src/Modes.tsx -> web/src/Starlight.tsx -> web/src/Windows.tsx -> web/src/Settings.tsx -> web/src/Account.tsx`
- 5-file cycle: `web/src/Chakras.tsx -> web/src/Windows.tsx -> web/src/Settings.tsx -> web/src/Modes.tsx -> web/src/Starlight.tsx -> web/src/Chakras.tsx`

## Communities (171 total, 22 thin omitted)

### Community 0 - "factors.py"
Cohesion: 0.08
Nodes (41): mars(), _house(), _sign(), _sign_dignity(), ab(), alone(), carry(), cell() (+33 more)

### Community 1 - "norm360"
Cohesion: 0.04
Nodes (47): compute_22nd_drekkana(), compute_64th_navamsha(), compute_all_malicious_divisions(), compute_drekkana(), detect_marana_karaka_sthana(), evaluate_mrityu_bhaga(), evaluate_pushkara_bhaga(), get_mrityu_bhaga_degree() (+39 more)

### Community 3 - "service.py"
Cohesion: 0.07
Nodes (71): to_jsonable(), amsa(), angular_return(), ashtakavarga(), aspect_table(), astrocartography(), bars(), basics() (+63 more)

### Community 4 - "Strengths.tsx"
Cohesion: 0.04
Nodes (97): DasaLevel, DasaPeriod, PindaTransits, TransitVisit, YogaBasis, YogaListRow, YogaRow, useSaved() (+89 more)

### Community 5 - "useChart"
Cohesion: 0.05
Nodes (115): Basics, AvakahadaView(), Chakras(), DateDialog(), Mixed2(), TransitChakra(), ManyVargas(), keep() (+107 more)

### Community 6 - "Longevity.tsx"
Cohesion: 0.08
Nodes (45): Ages, LgBody, LongevityData, LongevityHeadline, LongevitySection, onSettings(), deathAt(), useDeath() (+37 more)

### Community 7 - "rasi.py"
Cohesion: 0.08
Nodes (26): chara_rangacharya_dasa(), _direction(), _from_lord_of_stronger(), sub(), kaala_dasa(), _kaala_unit(), lagna_kendradi_rasi_dasa(), lagnamsaka_dasa() (+18 more)

### Community 8 - "windows.py"
Cohesion: 0.06
Nodes (21): _bhavas(), _bodies(), house_type(), houses(), kp(), mars_bhavas(), _dignity(), graha_insights() (+13 more)

### Community 9 - "typing"
Cohesion: 0.05
Nodes (33): compute_all_planetary_friendships(), compute_aspect_details(), compute_panchadha_maitri(), compute_parasara_drik_virupas(), compute_rasi_drishti(), compute_tatkalika_relationship(), evaluate_planetary_sambandha(), get_natural_relationship() (+25 more)

### Community 10 - "Calculations.tsx"
Cohesion: 0.10
Nodes (35): ABBR, Argala(), Arudha(), BODIES, CHAPTERS, Check, CLASS, completedYears() (+27 more)

### Community 11 - "Natal"
Cohesion: 0.15
Nodes (6): _clean(), death_circumstances(), Natal, placement(), _reductions(), _short_kendra()

### Community 12 - "tajika.py"
Cohesion: 0.06
Nodes (20): compute_all_50_sahams(), resolve_body_coord(), saham_coverage(), saham_longitude(), saham_longitudes(), check_ithasala_ishrafa_yoga(), check_tajika_aspect(), compute_muntha() (+12 more)

### Community 13 - "core_logic/__init__.py"
Cohesion: 0.05
Nodes (34): compute_chandra_kalanal_chakra(), compute_kalachakra_directional_wheel(), compute_kota_chakra_structure(), compute_kurma_chakra(), compute_lagna_navatara_and_special_nakshatras(), compute_sarvatobhadra_vedhas(), compute_shoola_chakra(), compute_sudarshana_chakra() (+26 more)

### Community 14 - "shadbala/__init__.py"
Cohesion: 0.05
Nodes (30): get_graha_dignity(), compute_bhava_bala(), generate_bhava_bala_ascii_graph(), generate_bhava_bala_graph_svg(), compute_ayana_bala(), compute_cheshta_bala(), compute_dig_bala(), compute_drekkana_bala() (+22 more)

### Community 15 - "TopBar.tsx"
Cohesion: 0.06
Nodes (62): AccountPanel(), BUILT_IN, shrink(), Choice, SavedTheme, SettingOption, Settings, BarOrder (+54 more)

### Community 16 - "time_search.py"
Cohesion: 0.06
Nodes (30): _day(), _end(), lunar_date(), new_moon_by(), next_new_moon(), TestChineseCalendar, body_longitude(), _crossing() (+22 more)

### Community 17 - "SouthGrid.tsx"
Cohesion: 0.15
Nodes (33): ChartPanel, bodySizes, fitted(), fittedEach(), leastOf(), Centre(), ChartGrid(), E_COL (+25 more)

### Community 18 - "re"
Cohesion: 0.11
Nodes (16): asc_off(), born(), chart(), coord(), event(), facts(), fields(), main() (+8 more)

### Community 19 - "format.ts"
Cohesion: 0.07
Nodes (50): BestDasa, DasaItem, Home, PerDasa, savePerDasa(), PlaceSearch(), BirthDialog(), blankFields() (+42 more)

### Community 20 - "api.ts"
Cohesion: 0.03
Nodes (76): AheadEvent, AmsaRow, AskResult, Astro, authPost(), AvakahadaReading, BarPanel, CalcTopic (+68 more)

### Community 21 - "calcMath.ts"
Cohesion: 0.06
Nodes (50): antardasas(), aprakasha(), arcYears(), arudha(), ascendant(), charaKarakas(), clockHours(), d12Sign() (+42 more)

### Community 22 - "server/tables.py"
Cohesion: 0.07
Nodes (46): _points(), ChartSpec, relationships(), anga_grahas(), aspect_evaluation(), avasthas(), _avasthas(), avasthas_parashara() (+38 more)

### Community 23 - "key_info.py"
Cohesion: 0.07
Nodes (23): anga_graha(), aspect_evaluation_row(), aspected_stars(), brahma_rudra_maheswara(), drekkana_labels(), latta_star(), _lord28(), lords_of_sign() (+15 more)

### Community 24 - "MatchingKutas.tsx"
Cohesion: 0.12
Nodes (24): MatchDetail, graveDoshas(), kujaOwn(), kutaTone(), Score(), Section(), Shortlist(), upFirst() (+16 more)

### Community 25 - "avasthas.py"
Cohesion: 0.06
Nodes (21): compute_baalaadi_avastha(), compute_comprehensive_planetary_avasthas(), compute_deeptaadi_avastha(), compute_jagrataadi_avastha(), compute_lajjitadi_avastha(), compute_all_special_lagnas_and_upagrahas(), compute_aprakash_grahas(), compute_bhrigu_bindu() (+13 more)

### Community 26 - "dashas.py"
Cohesion: 0.10
Nodes (17): chara_sign_years(), compute_chara_dasa(), compute_narayana_dasa_timeline(), compute_narayana_dasa_years(), compute_narayana_sign_order(), compute_vimshottari_balance(), compute_vimshottari_tree(), node() (+9 more)

### Community 27 - "math"
Cohesion: 0.09
Nodes (23): compare_vimshottari_seeds(), _angdist(), _ascension(), _asin(), ayanamsa(), chart(), _day_arc(), _equation_of_time() (+15 more)

### Community 28 - "finance.py"
Cohesion: 0.07
Nodes (35): is_combust(), ccxt_ohlc(), _conjunctions(), _eclipses(), events(), _ingresses(), _iso(), _ms() (+27 more)

### Community 29 - "chart"
Cohesion: 0.06
Nodes (8): chart(), row(), TestMarakas, TestPlacement, TestReductions, TestRules, TestThreePairs, TestYears

### Community 30 - "app/__init__.py"
Cohesion: 0.07
Nodes (77): ChartReq, _found(), AngularReq, CalendarReq, change_timezone(), CorrelationReq, LifecycleReq, mode_angular_return() (+69 more)

### Community 31 - "jpl_kernel/src/lib.rs"
Cohesion: 0.08
Nodes (17): AU_KM, C, frames(), GMB, J2000, KERNEL, M3, MEAN_NODE_DIST (+9 more)

### Community 32 - "panchanga.py"
Cohesion: 0.07
Nodes (19): side(), evaluate_functional_nature_for_lagna(), evaluate_maraka_grahas(), find_laghu_parasari_raja_yogas(), get_houses_owned_by_planet(), compute_bhava_tithis(), compute_durmuhurta_timings(), compute_full_panchanga() (+11 more)

### Community 33 - "test_advanced_calculations.py"
Cohesion: 0.06
Nodes (20): compute_fortnight_ingress(), diff(), compute_lunar_new_year(), sun_moon_diff(), compute_solar_month_ingress(), compute_solar_new_year(), compute_year_lords(), find_planetary_aspect_event() (+12 more)

### Community 34 - "store.ts"
Cohesion: 0.10
Nodes (27): Birth, DasaEvent, Meta, Recast, Item, apply(), BAR_HIDDEN, ChartDoc (+19 more)

### Community 35 - "Matching.tsx"
Cohesion: 0.06
Nodes (62): MatchArea, MatchCell, MatchPart, MatchTone, formatDateOrdinal(), formatTime12(), formatTz(), SIGN_NAMES (+54 more)

### Community 36 - "modes.py"
Cohesion: 0.07
Nodes (25): add_months(), angular_return(), _at(), _body(), _chart(), _eclipse(), entry_chart(), lifecycle() (+17 more)

### Community 37 - "Chakras.tsx"
Cohesion: 0.05
Nodes (52): ChakraOptions, Chakras, SpecialPoint, ABBR27, ABBR28, ASPECT, BASE_POINTS, BaseDialog() (+44 more)

### Community 38 - "varga_charts.py"
Cohesion: 0.16
Nodes (30): _cn_le(), custom_varga(), d10(), d108(), d11(), d12(), d144(), d16() (+22 more)

### Community 39 - "Remedies.tsx"
Cohesion: 0.07
Nodes (58): RemedyBphsEntry, CHAPTERS, FACTS, Graha(), Level, LEVELS, Natal(), Plant() (+50 more)

### Community 40 - "Muhurta.tsx"
Cohesion: 0.07
Nodes (47): Festival, FestivalCalendar, Festivals, LunarSystem, MuhurtaDay, Place, pageScale(), calLabel() (+39 more)

### Community 41 - "Lore.tsx"
Cohesion: 0.06
Nodes (73): BhavaLore, BhavaReading, GrahaLore, JivaAjiva, LoreFacts, LoreLink, LoreQuote, LoreSide (+65 more)

### Community 42 - "dasa_systems/__init__.py"
Cohesion: 0.13
Nodes (17): _by_lord(), _conditional(), _cycle(), dasa_seed(), _elongation(), _forward_subs(), group_dasa(), karana_chaturaseeti_dasa() (+9 more)

### Community 43 - "traditions/src/lib.rs"
Cohesion: 0.04
Nodes (4): ALL_ASPECTS, CLASSICAL, HOUSES, month_stem()

### Community 44 - "places.py"
Cohesion: 0.15
Nodes (10): _connect(), countries(), _db_path(), _elevation_sql(), _place_dict(), search(), _search_geonames(), states() (+2 more)

### Community 45 - "strengths.py"
Cohesion: 0.08
Nodes (25): ashtakavarga_tables(), _ekadhipatya_pair(), prastara_tables(), ashtakavarga_of(), ashtakavarga_view(), bar_group(), bars_of(), cusp_bala_of() (+17 more)

### Community 46 - "workflows.py"
Cohesion: 0.10
Nodes (17): angular_return(), ardra_pravesha(), chart_at_jd(), dasa_transit_correlation(), entry_chart(), find_transit(), lagna_sign_change(), lifecycle_moment() (+9 more)

### Community 47 - "astrocartography.py"
Cohesion: 0.06
Nodes (25): armc_curves(), band_areas(), bands(), crossings(), at(), edge(), ecliptic_poles(), _equatorial() (+17 more)

### Community 48 - "sign_strength.py"
Cohesion: 0.06
Nodes (20): _aspect_score(), dasa_sign_lord(), _deg(), direction_override(), graha_arudha(), longitude_bhava_arudhas(), owns_sign(), planets_in_sign() (+12 more)

### Community 49 - "Windows.tsx"
Cohesion: 0.08
Nodes (65): themeNow(), AspectTable, currentSettings(), saveSettings(), PickDialog(), CustomDialog(), division(), DivisionDialog() (+57 more)

### Community 50 - "graha_avasthas"
Cohesion: 0.22
Nodes (4): graha_avasthas(), _jh_owns(), TestParasharaMoods, TestAvasthaCompound

### Community 51 - "_Yogas"
Cohesion: 0.20
Nodes (3): owns(), rasi_drishti(), _Yogas

### Community 52 - "muhurta.py"
Cohesion: 0.09
Nodes (21): rows(), _at(), chandra_house(), _combust(), day(), events(), find(), intersect() (+13 more)

### Community 53 - "MatchingCompare.tsx"
Cohesion: 0.07
Nodes (43): MatchCompare, MatchKuja, MatchSide, AGE, ALERT, AMSA_TONE(), AREA_COLS, AreaId (+35 more)

### Community 54 - "Request"
Cohesion: 0.15
Nodes (15): check_password(), _client(), delete_account(), FeedbackIn, _guard(), https(), login(), logout() (+7 more)

### Community 55 - "Traditions.tsx"
Cohesion: 0.10
Nodes (48): ABBR, BA_ZHAI, bodyLabel(), Box(), Chinese(), ChineseChart(), Count(), deg() (+40 more)

### Community 56 - "jhd_io.py"
Cohesion: 0.08
Nodes (12): decode_hm(), encode_hm(), parse_jhd_file(), parse_jhd_string(), serialize_to_jhd(), to_birth_data(), main(), diff() (+4 more)

### Community 57 - "longevity.py"
Cohesion: 0.14
Nodes (32): _ad_item(), _age(), _amsa_table(), _arc_table(), ashtakavarga_section(), _body(), _chip(), _date() (+24 more)

### Community 58 - "report.py"
Cohesion: 0.28
Nodes (12): _av(), basic(), chart_box(), complete(), dasa_block(), header(), kalachakra_title(), _lon() (+4 more)

### Community 59 - "mundane_rodden.py"
Cohesion: 0.12
Nodes (20): build(), country_table(), fetch(), iso_codes(), main(), moment(), place(), countries() (+12 more)

### Community 60 - "test_pending_options.py"
Cohesion: 0.12
Nodes (12): kp_period_date(), _amsa_context(), AmsaBala, _swarudha_good(), vaiseshikamsa_counts(), bhava_arudhas(), _amsa(), TestEventYearDefinition (+4 more)

### Community 61 - "Astrocartography.tsx"
Cohesion: 0.08
Nodes (43): AstroBand, AstroLine, AREAS, Astrocartography(), Bands(), bandSpots(), cityMarks(), COPIES (+35 more)

### Community 62 - "json"
Cohesion: 0.17
Nodes (20): available(), chinese(), compute(), _date(), _declination(), _house_of(), iching(), lalkitab() (+12 more)

### Community 63 - "App.tsx"
Cohesion: 0.06
Nodes (63): About(), CREDITS, Emblem(), Account, api, auth, CHART_FILES, ChartFormat (+55 more)

### Community 64 - "sign"
Cohesion: 0.18
Nodes (7): chart(), result(), row(), sign(), TestConditions, TestSelection, TestStrength

### Community 65 - "periods"
Cohesion: 0.09
Nodes (16): _md(), periods(), _ak_graha_years(), ak_kendradi_graha_dasa(), buddhi_gati_dasa(), _count_to(), _graha_order(), karaka_dasa() (+8 more)

### Community 66 - "place"
Cohesion: 0.17
Nodes (17): natural, ab(), BhavaSum(), dignityTone(), DRISHTI, HouseGrid(), lordTone(), ordinal() (+9 more)

### Community 67 - "TestAuth"
Cohesion: 0.09
Nodes (3): hash_password(), reset_password(), TestAuth

### Community 68 - "view_routes.py"
Cohesion: 0.09
Nodes (31): amsa(), AmsaReq, ashtakavarga(), AshtakavargaReq, aspect_table(), AspectTableReq, bars(), BarsReq (+23 more)

### Community 69 - "server/__init__.py"
Cohesion: 0.06
Nodes (10): BodyLimit, ephemeris_unavailable(), healthz(), host_ok(), swiss_ephemeris_error(), client(), TestSecurity, birth() (+2 more)

### Community 70 - "mundane_data.py"
Cohesion: 0.05
Nodes (23): birth_of(), dataset(), dropped(), _eclipses(), _event_factors(), _factors(), _file(), _files() (+15 more)

### Community 71 - "Predictions.tsx"
Cohesion: 0.13
Nodes (27): Answer, Answers, answerText(), chartKey(), COUNTS, EMPTY, EVENT_KINDS, Facts (+19 more)

### Community 72 - "Mundane.tsx"
Cohesion: 0.08
Nodes (40): ABOUT, byKind(), cap(), Card(), cellText(), colActive(), ColMenu(), COLS (+32 more)

### Community 73 - "_tables"
Cohesion: 0.12
Nodes (16): _tables(), _aspects(), _clock(), _dp_line(), _entries(), _ephemeris(), laghu_parasari(), monthly_text() (+8 more)

### Community 74 - "_db"
Cohesion: 0.11
Nodes (16): _db(), delete_chart(), delete_feedback(), delete_shared(), find_users(), get_chart(), get_facts(), get_shared() (+8 more)

### Community 75 - "Timeline.tsx"
Cohesion: 0.14
Nodes (27): SkyPlace, TimelineYear, TimeSpan, ab(), ABBR, Conjunctions(), date(), dms() (+19 more)

### Community 76 - "Work"
Cohesion: 0.18
Nodes (33): Angle(), Antardasa(), Aprakasha(), arcGap(), at(), Ayanamsa(), Balance(), core() (+25 more)

### Community 77 - "translate.ts"
Cohesion: 0.07
Nodes (49): attr(), ATTRS, back, cache, listeners, observer, ordinals(), pinned (+41 more)

### Community 78 - "ayurdaya.py"
Cohesion: 0.13
Nodes (8): ashtakavarga_years(), class_of_years(), _degrees(), maraka_stars(), pair_class(), rules(), saturn_ashtakavarga(), three_pairs()

### Community 79 - "oauth_callback"
Cohesion: 0.14
Nodes (11): _back(), _creds(), _fetch(), _first_name_username(), _give_samples(), _home(), oauth_callback(), oauth_start() (+3 more)

### Community 80 - "core_logic/transits.py"
Cohesion: 0.11
Nodes (13): check_sade_sati(), compute_anga_graha_transits(), compute_latta_afflictions(), compute_murthi_nirnaya(), evaluate_gochara_transit(), _fold(), gochara_row(), gochara_vedha() (+5 more)

### Community 81 - "events.py"
Cohesion: 0.10
Nodes (13): _builder_key(), event_dasa(), event_year_definition(), event_years(), fitted_to_span(), locate_event(), nakshatra_progression_arc(), sub_periods() (+5 more)

### Community 82 - "build_places_db.py"
Cohesion: 0.18
Nodes (12): build_fts(), download(), ensure(), iter_dump(), load_admin1(), load_countries(), load_places(), log() (+4 more)

### Community 83 - "muhurtaMath.ts"
Cohesion: 0.12
Nodes (30): AVOID_BAND, bandsOf(), Dial(), GOOD_BAND, Hit, Pick, PLANET, Ring (+22 more)

### Community 84 - "zones.ts"
Cohesion: 0.21
Nodes (18): place(), ZoneInput(), ZONE_COUNTRY, browserZone(), countryOf(), guessZone(), HALF_HOURS, offsetOf() (+10 more)

### Community 85 - "basics.py"
Cohesion: 0.08
Nodes (20): adjusted(), amsa_rulers(), basics(), body_group(), core_info(), _dms(), extra_points(), _hms() (+12 more)

### Community 86 - "auth.py"
Cohesion: 0.09
Nodes (27): AccountIn, AvatarIn, ChartIn, _check_names(), _check_room(), _check_terms(), DeleteIn, FactsIn (+19 more)

### Community 87 - "Finance.tsx"
Cohesion: 0.07
Nodes (54): FinanceBar, FinanceEvent, FinanceEventKind, FinanceOhlc, FinanceSuggest, barAt(), dayStart(), describe() (+46 more)

### Community 88 - "Starlight.tsx"
Cohesion: 0.05
Nodes (51): ChartSpec, nowMoment(), SettingGroup, Bitmap, copyBitmap(), CSS_VARS, downloadBlob(), inline() (+43 more)

### Community 89 - "_dasa_any"
Cohesion: 0.11
Nodes (14): AdjustIn, dasa(), _dasa(), _dasa_any(), dasa_transit(), entry_chart(), _event_dasa(), EventIn (+6 more)

### Community 90 - "ashtakavarga.py"
Cohesion: 0.13
Nodes (10): compute_ashtakavarga_ayurdaya(), compute_bav_and_sav(), compute_bhava_driven_sav(), compute_eight_contributor_sav(), compute_prastara_ashtakavarga(), compute_shodhya_pinda(), compute_shodhya_pinda_sensitive_points(), ekadhipatya_sodhana() (+2 more)

### Community 91 - "lore.py"
Cohesion: 0.08
Nodes (17): bhava(), bhava_reading(), _dignities(), graha(), _load(), nakshatra(), rashi(), _relations() (+9 more)

### Community 92 - "core_logic/jamakkol.py"
Cohesion: 0.09
Nodes (9): aarudam(), jama_grahas(), jamam(), kalam_points(), kavippu(), points(), udayam(), veethi() (+1 more)

### Community 93 - "utils.py"
Cohesion: 0.06
Nodes (17): _build_249_sub_table(), compute_cuspal_sub_lords(), compute_kp_significators(), get_kp_ruling_planets(), get_kp_sub_levels(), get_kp_sub_lords(), resolve_kp_horary_number(), TestKpLevels (+9 more)

### Community 94 - "charts.py"
Cohesion: 0.08
Nodes (28): argala_signs(), _arudhas(), bodies(), _boxed(), _check(), _duration(), highlight(), marana() (+20 more)

### Community 95 - "settings.py"
Cohesion: 0.10
Nodes (9): _add(), amsa_bala(), _ch(), config(), _degrees(), jchart(), schema(), varga_options() (+1 more)

### Community 96 - "chartGeometry.ts"
Cohesion: 0.20
Nodes (20): bhavaOfBox(), bodyKind(), Box, columns(), degOf(), degText(), ems(), fits() (+12 more)

### Community 97 - "festivals.py"
Cohesion: 0.16
Nodes (9): calendars(), criteria(), data(), _month_name(), _sign(), _solar_name(), tithi_text(), view() (+1 more)

### Community 98 - "Intro.tsx"
Cohesion: 0.19
Nodes (18): around(), circle(), design(), petal(), polar(), Pt, quad(), R (+10 more)

### Community 99 - "Panels.tsx"
Cohesion: 0.06
Nodes (61): AvView, GrahaInsight, Strengths, Table, lordsOf(), listen(), useLanguage(), ahead() (+53 more)

### Community 101 - "varga_longitude"
Cohesion: 0.12
Nodes (10): longitude_correlation(), amsa_ruler(), d150(), d30_unequal_longitude(), _nadi_index(), _reversing(), sub_varga(), varga_longitude() (+2 more)

### Community 102 - "test_finance.py"
Cohesion: 0.21
Nodes (5): FinanceApi, FinanceEvents, mercury(), ms(), post()

### Community 103 - "TestAstrocartography"
Cohesion: 0.21
Nodes (5): house_with(), lon_at(), post(), TestAstrocartography, wrap()

### Community 104 - "_arc_span"
Cohesion: 0.17
Nodes (6): _arc_span(), arc_years(), _lagna_cut(), lagna_years(), navamsa_years(), spans()

### Community 105 - "Sky"
Cohesion: 0.15
Nodes (6): _calendar(), _days(), _eclipses(), _entry(), _parana(), Sky

### Community 106 - "house_systems.py"
Cohesion: 0.09
Nodes (19): _armc_from_mc(), _asc1(), _asc_from_armc(), bhava_spans(), _check_latitude(), compute_campanus_houses(), compute_dinamana_ratrimana(), compute_equal_houses() (+11 more)

### Community 107 - "kept.ts"
Cohesion: 0.18
Nodes (12): chain, Changes, flush(), leave(), pending, pull(), send(), watch() (+4 more)

### Community 108 - "wheelGeometry.ts"
Cohesion: 0.15
Nodes (14): CHANDRA, KALA, KOTA_X, KOTA_Y, pack(), Point, Row, rowsOf() (+6 more)

### Community 109 - "traditionsMath.ts"
Cohesion: 0.11
Nodes (22): AZTEC_SIGNS, BRANCH_ANIMALS, BRANCH_HANZI, BRANCHES, branchIndex(), FLIGHT, flyStars(), LO_SHU (+14 more)

### Community 110 - "MuhurtaFind.tsx"
Cohesion: 0.12
Nodes (37): FestivalDate, FestivalDay, FestivalTime, MuhurtaEvent, MuhurtaFind, MuhurtaJudged, MuhurtaWindow, addDays() (+29 more)

### Community 111 - "steps"
Cohesion: 0.13
Nodes (14): jobs, unittest, python, name, name, run, uses, with (+6 more)

### Community 113 - "server/transits.py"
Cohesion: 0.06
Nodes (31): _ahead(), close_stay(), contacts_in(), cross(), open_stay(), _ashtakavarga(), _bisect(), calendar() (+23 more)

### Community 114 - "marakas"
Cohesion: 0.15
Nodes (3): _lagna_lord_with(), marakas(), sun_relation()

### Community 115 - "chart_routes.py"
Cohesion: 0.13
Nodes (14): basics(), BhavaReadingReq, chart(), graha_insights(), GrahaInsightsReq, houses(), HousesReq, JhdReq (+6 more)

### Community 117 - "names.ts"
Cohesion: 0.11
Nodes (18): Inspector(), CHART_LABELS, KEYS, labels(), retroMark(), SANSKRIT, SANSKRIT_SIGNS, shown() (+10 more)

### Community 118 - "dasas.py"
Cohesion: 0.17
Nodes (6): Dasa, level(), listing(), options(), _options(), fit_dasa()

### Community 119 - "JChart"
Cohesion: 0.09
Nodes (16): best_dasa(), _conditions(), _dignity(), _house(), _lord(), _strength(), JChart, sudarsana_chakra_dasa() (+8 more)

### Community 120 - "yoga_engine/__init__.py"
Cohesion: 0.18
Nodes (3): chart_yogas(), graha_drishti(), _lagna_degree()

### Community 122 - "build_world_map.py"
Cohesion: 0.39
Nodes (6): area(), load(), main(), parts(), path(), simplify()

### Community 123 - "Festivals"
Cohesion: 0.27
Nodes (3): dates(), Festivals, items()

### Community 124 - "civil_day_panchanga"
Cohesion: 0.18
Nodes (5): civil_day_panchanga(), part(), _ends(), yogini_mrityu(), place()

### Community 125 - "Wheels.tsx"
Cohesion: 0.12
Nodes (24): WheelSlot, GHATAKA, GhatakaDay, ghatakaHits(), MONTHS, SHALAKA, shalakaPartner(), SYLLABLES (+16 more)

### Community 126 - "mundaneMath.ts"
Cohesion: 0.07
Nodes (35): Col, fmtDate(), categories(), categoryOf(), Cell, chiSquareP(), compare(), Confidence (+27 more)

### Community 127 - "place"
Cohesion: 0.31
Nodes (18): aberrate(), add(), at(), cross(), deflect(), dot(), from_ecliptic(), moon() (+10 more)

### Community 129 - "ref_node_assert"
Cohesion: 0.32
Nodes (3): plan, nameAnka(), SYLLABLES

### Community 130 - "test_mundane_data.py"
Cohesion: 0.11
Nodes (4): Patterns, Records, calibrate(), sector_of()

### Community 131 - "Loaded"
Cohesion: 0.23
Nodes (15): Calculations(), Cusps(), Mahapurusha(), Pinda(), Raja(), Required(), Rules(), Six() (+7 more)

### Community 134 - "PyResult"
Cohesion: 0.21
Nodes (14): chinese(), extra_bodies(), houses(), iching(), input(), lalkitab(), norm(), num() (+6 more)

### Community 135 - "kalachakra_dasa"
Cohesion: 0.18
Nodes (6): kalachakra_dasa(), kalachakra_row(), kalachakra_rule(), _kc_table_row(), _kc_wrap(), sudarsana_rule()

### Community 136 - "mundane_finance.py"
Cohesion: 0.06
Nodes (42): big_companies(), build(), home(), listings(), match(), reference(), trusted(), yahoo_day() (+34 more)

### Community 137 - "longitude_sums.py"
Cohesion: 0.25
Nodes (3): label(), part_in_division(), rows()

### Community 139 - "host.sh"
Cohesion: 0.52
Nodes (5): admin(), alive(), halt(), keep(), host.sh script

### Community 140 - "change_password"
Cohesion: 0.15
Nodes (9): signed_in_only(), _account(), change_password(), _digest(), get_state(), me(), PasswordIn, _theme_now() (+1 more)

### Community 141 - "test_muhurta.py"
Cohesion: 0.11
Nodes (6): Bala, day(), Eras, find(), FindMuhurta, MuhurtaDay

### Community 142 - "drig_dasa"
Cohesion: 0.17
Nodes (6): chara_knrao_dasa(), chara_parasara_dasa(), _co_lord(), drig_dasa(), _lord(), _steps_sub()

### Community 143 - "file_routes.py"
Cohesion: 0.04
Nodes (24): TestPointNames, TestCrossingSolver, TestDrikVirupas, calculations_topics(), colors(), _gzipped(), list_countries(), list_states() (+16 more)

### Community 144 - "Places"
Cohesion: 0.12
Nodes (8): aliases(), founding(), moment_of_listing(), open_time(), Places, rodden_listing(), rodden_of(), zone()

### Community 145 - "cls"
Cohesion: 0.23
Nodes (14): Avakahada(), Bodies(), cls(), Kota(), Kurma(), Packed(), Rows(), SaptaShalaka() (+6 more)

### Community 146 - "Jamakkol.tsx"
Cohesion: 0.24
Nodes (12): Jamakkol, at(), BodyRow(), dm(), JamakkolChart(), JamakkolLeft(), Kind, ORDER (+4 more)

### Community 147 - "arudhas.py"
Cohesion: 0.25
Nodes (3): compute_all_graha_arudhas(), compute_arudha_pada(), compute_graha_arudha()

### Community 148 - "jamakkol"
Cohesion: 0.29
Nodes (4): chart_ask(), jamakkol(), panel(), _with_houses()

### Community 150 - "calc"
Cohesion: 0.32
Nodes (5): calc(), jpl_kernel(), kernel(), load(), naif()

### Community 152 - "TestJplKernel"
Cohesion: 0.13
Nodes (4): arcsec(), TestJplKernel, TestSwissIsTheDefault, TestSwissOnDE442

### Community 153 - "deltat.py"
Cohesion: 0.22
Nodes (3): deltat_se202(), _tidal(), TestDeltaT

### Community 157 - "rodden.py"
Cohesion: 0.21
Nodes (5): chart(), facts(), listing(), _query(), with_death()

### Community 159 - "remedies.py"
Cohesion: 0.07
Nodes (22): export_jhd(), ExportReq, ini_export(), ini_parse(), IniExportReq, IniReq, mundane_patterns(), PatternsReq (+14 more)

### Community 161 - "Detail"
Cohesion: 0.33
Nodes (9): Badge(), Detail(), fmtTime(), shortName(), useAdd(), useOpen(), foundingOf(), titleOf() (+1 more)

### Community 166 - "Sudarsana"
Cohesion: 0.83
Nodes (4): band(), polar(), Sudarsana(), wedge()

### Community 171 - "dasa_routes.py"
Cohesion: 0.27
Nodes (11): best_dasa(), dasa(), dasa_list(), dasa_transit(), DasaReq, entry_chart(), locate_event(), LocateReq (+3 more)

### Community 203 - "server/chakras.py"
Cohesion: 0.11
Nodes (9): eras(), lunar_month(), avakahada(), _base_star(), _bodies(), ghataka_day(), _natal_point(), special_point() (+1 more)

## Knowledge Gaps
- **6 isolated node(s):** `jpl-kernel`, `jpl-kernel`, `traditions`, `traditions`, `core-logic` (+1 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 1953 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **22 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `norm360()` connect `norm360` to `factors.py`, `rasi.py`, `typing`, `tajika.py`, `core_logic/__init__.py`, `shadbala/__init__.py`, `drig_dasa`, `file_routes.py`, `avasthas.py`, `dashas.py`, `math`, `panchanga.py`, `test_advanced_calculations.py`, `dasa_systems/__init__.py`, `workflows.py`, `graha_avasthas`, `jhd_io.py`, `core_logic/transits.py`, `utils.py`, `house_systems.py`?**
  _High betweenness centrality (0.017) - this node is a cross-community bridge._
- **Are the 78 inferred relationships involving `norm360()` (e.g. with `compute_aspect_details()` and `compute_parasara_drik_virupas()`) actually correct?**
  _`norm360()` has 78 INFERRED edges - model-reasoned connections that need verification._
- **What connects `jpl-kernel`, `jpl-kernel`, `traditions` to the rest of the system?**
  _6 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `factors.py` be split into smaller, more focused modules?**
  _Cohesion score 0.08070175438596491 - nodes in this community are weakly interconnected._
- **Why does `useChart` connect `useChart` to `Loaded`, `Strengths.tsx`, `Longevity.tsx`, `Calculations.tsx`, `TopBar.tsx`, `SouthGrid.tsx`, `Jamakkol.tsx`, `format.ts`, `MatchingKutas.tsx`, `Detail`, `store.ts`, `Matching.tsx`, `Chakras.tsx`, `Remedies.tsx`, `Muhurta.tsx`, `Lore.tsx`, `Windows.tsx`, `MatchingCompare.tsx`, `Traditions.tsx`, `Astrocartography.tsx`, `App.tsx`, `place`, `Predictions.tsx`, `Mundane.tsx`, `Timeline.tsx`, `translate.ts`, `Finance.tsx`, `Starlight.tsx`, `Panels.tsx`, `MuhurtaFind.tsx`, `names.ts`?**
  _High betweenness centrality (0.011) - this node is a cross-community bridge._
- **Should `norm360` be split into smaller, more focused modules?**
  _Cohesion score 0.038400758533501896 - nodes in this community are weakly interconnected._
- **Should `service.py` be split into smaller, more focused modules?**
  _Cohesion score 0.07236154649947753 - nodes in this community are weakly interconnected._