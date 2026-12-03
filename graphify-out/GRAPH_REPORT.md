# Graph Report - Sudarshana-Revamped  (2026-12-03)

## Corpus Check
- 384 files · ~613,120 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 20 file(s) not represented in the graph (top: .css 12, (none) 4, .plist 2)

## Summary
- 8290 nodes · 22400 edges · 228 communities (192 shown, 36 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 861 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2c7e7306`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- useChart
- Value
- Panels.tsx
- json
- useChart
- Config
- core_logic/chakras.py
- matching.py
- Starlight.tsx
- festivals.rs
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
- to_birth_data
- chart
- calcMath.ts
- SouthGrid.tsx
- norm360
- Astrocartography.tsx
- swisseph/src/lib.rs
- math
- finance.py
- MatchingCompare.tsx
- test_engine.py
- jpl_kernel/src/lib.rs
- ui.tsx
- Traditions.tsx
- store.ts
- Chakras.tsx
- modes.py
- charts.py
- key_info.py
- Longevity.tsx
- domains.rs
- panchanga.py
- vargas.rs
- traditions/src/lib.rs
- places.py
- app/__init__.py
- lore.py
- astrocartography.py
- ephemeris/__init__.py
- Muhurta.tsx
- sign_strength.py
- core_logic/__init__.py
- muhurta.py
- api/transit.rs
- longevity.py
- longevity.rs
- MuhurtaFind.tsx
- Natal
- TestAuth
- mundane_ncei.py
- strengths.py
- varga_charts.py
- BirthData
- env
- view_routes.py
- service.py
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
- App.tsx
- ayurdaya.rs
- Predictions.tsx
- auth.py
- Yogas
- events.py
- Timeline.tsx
- muhurta.rs
- ayurdaya.py
- server/transits.py
- _tables
- report.py
- core_logic/transits.py
- dasas.py
- python/src/lib.rs
- Sky
- financeLanes.ts
- traditionsMath.ts
- JChart
- api/panchanga.rs
- Mundane.tsx
- Period
- natal.rs
- FindMuhurta
- zones.ts
- mundaneMath.ts
- birth_of
- TestEngine
- catalogue.rs
- TestAstrocartography
- shadbala.rs
- Intro.tsx
- Natal
- core_logic/jamakkol.py
- kalachakra.py
- steps
- zones.rs
- login
- strength.rs
- chart_routes.py
- remedies.py
- Places
- language.ts
- finance.rs
- TestOAuth
- DasaChart
- dasa_routes.py
- PriceChart
- ephemeris/mod.rs
- mundaneMath.test.ts
- signup
- local.rs
- compatibility/__init__.py
- calls.rs
- TestTier8GapAudits
- .sees
- Festivals
- Value
- bridge.rs
- TestTier6GapFixes
- mundane_finance.py
- longitude_sums.py
- Finance
- c_char
- ref_node_assert
- Detail
- timeline.rs
- kp_astrology.py
- TestTier7Engines
- src/places.rs
- cell
- both
- TestVimshottari
- host.sh
- events.rs
- Filters
- TestJplKernel
- test_imports.py
- serve.rs
- avasthas.rs
- rodden.py
- tableRows
- graha.rs
- build_places_db.py
- rem
- zoneClock
- Result
- core-logic
- kalachakra.rs
- api/mod.rs
- main.tsx
- refresh.sh
- skipUnless
- conditional.rs
- sky.rs
- threading
- aspects.rs
- test_astrocartography.py
- dashas.py
- drig_dasa
- sahams.rs
- tajika.rs
- R
- src-tauri/src/lib.rs
- dasa/mod.rs
- arc_span
- TestDasaRoutes
- ashtakavarga.rs
- TestPlaces
- norm360
- Card
- sudarshana-engine
- c_int
- DateTime
- py.rs
- with
- lock
- import-certificate.sh
- _timing
- sudarshana-engine
- share_chart
- TestModeCharts
- desktop.yml
- ChartSpec
- part
- steps
- include
- TestJamakkol
- Paths
- Files
- marakas
- special_tithis
- day
- build
- lords_of_sign
- pachakadi_of_rasi
- Bala
- Eras
- Timeline
- State
- chinese
- annual_tithi_pravesha
- ALL_ASPECTS
- HOUSES
- _fetch

## God Nodes (most connected - your core abstractions)
1. `Value` - 337 edges
2. `useChart` - 198 edges
3. `norm360()` - 183 edges
4. `Config` - 138 edges
5. `useKept()` - 109 edges
6. `Loaded()` - 98 edges
7. `Request` - 87 edges
8. `EphemerisConfig` - 86 edges
9. `Period` - 85 edges
10. `DasaChart` - 85 edges

## Surprising Connections (you probably didn't know these)
- `ok()` --references--> `Value`  [EXTRACTED]
  desktop/src-tauri/src/local.rs → engine/sudarshana/src/error.rs
- `read_json()` --references--> `Value`  [EXTRACTED]
  desktop/src-tauri/src/local.rs → engine/sudarshana/src/error.rs
- `summary()` --references--> `Value`  [EXTRACTED]
  desktop/src-tauri/src/local.rs → engine/sudarshana/src/error.rs
- `call()` --references--> `Value`  [EXTRACTED]
  desktop/src-tauri/src/local.rs → engine/sudarshana/src/error.rs
- `engine_paths()` --references--> `Paths`  [EXTRACTED]
  desktop/src-tauri/src/serve.rs → engine/sudarshana/src/paths.rs

## Import Cycles
- 1-file cycle: `engine/sudarshana/src/api/strengths.rs -> engine/sudarshana/src/api/strengths.rs`
- 2-file cycle: `engine/sudarshana/src/dasa/kalachakra.rs -> engine/sudarshana/src/dasa/mod.rs -> engine/sudarshana/src/dasa/kalachakra.rs`
- 2-file cycle: `engine/sudarshana/src/ephemeris/mod.rs -> engine/sudarshana/src/ephemeris/sun.rs -> engine/sudarshana/src/ephemeris/mod.rs`
- 2-file cycle: `engine/sudarshana/src/ephemeris/chart.rs -> engine/sudarshana/src/ephemeris/mod.rs -> engine/sudarshana/src/ephemeris/chart.rs`
- 2-file cycle: `engine/sudarshana/src/ephemeris/eclipse.rs -> engine/sudarshana/src/ephemeris/mod.rs -> engine/sudarshana/src/ephemeris/eclipse.rs`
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

## Communities (228 total, 36 thin omitted)

### Community 0 - "useChart"
Cohesion: 0.05
Nodes (108): AheadEvent, Basics, CalendarRow, CorrelationRow, DomainAhead, LoreNote, Inspector(), Mixed2() (+100 more)

### Community 1 - "Value"
Cohesion: 0.04
Nodes (127): aspect_table(), table(), ashtakavarga(), chart(), best(), Built, dasa(), dasa_chart() (+119 more)

### Community 2 - "Panels.tsx"
Cohesion: 0.02
Nodes (210): AspectTable, AvView, DasaPeriod, GrahaInsight, Strengths, Table, TransitVisit, YogaBasis (+202 more)

### Community 3 - "json"
Cohesion: 0.05
Nodes (61): CLASS_NAMES, ORDINAL, PLANET_ABBR, REFS, options(), view(), Ctx, extra_points() (+53 more)

### Community 4 - "useChart"
Cohesion: 0.07
Nodes (56): BestDasa, DasaItem, DasaLevel, PerDasa, savePerDasa(), BaseDialog(), DateDialog(), HouseDialog() (+48 more)

### Community 5 - "Config"
Cohesion: 0.05
Nodes (74): sun_sign(), Clock, Fixed, Scaled, Solar, Tithi, elongation(), sun() (+66 more)

### Community 6 - "core_logic/chakras.py"
Cohesion: 0.04
Nodes (25): compute_chandra_kalanal_chakra(), compute_kalachakra_directional_wheel(), compute_kota_chakra_structure(), compute_kurma_chakra(), compute_lagna_navatara_and_special_nakshatras(), compute_sarvatobhadra_vedhas(), compute_shoola_chakra(), compute_sudarshana_chakra() (+17 more)

### Community 7 - "matching.py"
Cohesion: 0.10
Nodes (13): compute_ancillary_kootas(), compute_dashakoota(), compute_bhakoota_kuta(), compute_gana_kuta(), compute_graha_maitri_kuta(), compute_nadi_kuta(), compute_tara_kuta(), compute_varna_kuta() (+5 more)

### Community 8 - "Starlight.tsx"
Cohesion: 0.04
Nodes (112): AccountPanel(), BUILT_IN, shrink(), themeNow(), api, ChartFormat, ChartSpec, Choice (+104 more)

### Community 9 - "festivals.rs"
Cohesion: 0.08
Nodes (50): ARUNODAYA, bisect(), calendar(), calendars_of(), criteria(), data(), date_iso(), days_of() (+42 more)

### Community 10 - "api.ts"
Cohesion: 0.03
Nodes (69): AmsaRow, AskResult, Astro, auth, authPost(), AvakahadaReading, BarPanel, CalcTopic (+61 more)

### Community 11 - "dasa_systems/__init__.py"
Cohesion: 0.08
Nodes (25): ak_kendradi_rasi_dasa(), chara_rangacharya_dasa(), _direction(), _from_lord_of_stronger(), sub(), kaala_dasa(), _kaala_unit(), lagna_kendradi_rasi_dasa() (+17 more)

### Community 12 - "Calculations.tsx"
Cohesion: 0.08
Nodes (77): ABBR, Angle(), Antardasa(), Aprakasha(), arcGap(), Argala(), Arudha(), at() (+69 more)

### Community 13 - "factors.py"
Cohesion: 0.13
Nodes (12): carry(), _family(), _health(), marriage_dasas(), marriage_lords(), match_factors(), _mind(), moon() (+4 more)

### Community 14 - "Lore.tsx"
Cohesion: 0.06
Nodes (73): BhavaLore, BhavaReading, GrahaLore, JivaAjiva, LoreFacts, LoreLink, LoreQuote, LoreSide (+65 more)

### Community 15 - "app/__init__.py"
Cohesion: 0.05
Nodes (33): JhdReq, calculations_topics(), colors(), export_jhd(), ExportReq, _gzipped(), ini_export(), ini_parse() (+25 more)

### Community 16 - "Remedies.tsx"
Cohesion: 0.09
Nodes (50): RemedyBphsEntry, CHAPTERS, FACTS, Graha(), Level, LEVELS, Natal(), Plant() (+42 more)

### Community 17 - "server/transits.py"
Cohesion: 0.09
Nodes (18): _ahead(), close_stay(), contacts_in(), cross(), open_stay(), _bisect(), domain_ahead(), domain_rows() (+10 more)

### Community 18 - "re"
Cohesion: 0.09
Nodes (27): asc_off(), born(), chart(), coord(), event(), facts(), fields(), main() (+19 more)

### Community 19 - "server/tables.py"
Cohesion: 0.06
Nodes (50): amsa_rulers(), _points(), rows(), anga_grahas(), aspect_evaluation(), avasthas(), _avasthas(), avasthas_parashara() (+42 more)

### Community 20 - "to_birth_data"
Cohesion: 0.06
Nodes (12): decode_hm(), encode_hm(), parse_jhd_file(), parse_jhd_string(), serialize_to_jhd(), to_birth_data(), diff(), TestEphemerisOracle (+4 more)

### Community 21 - "chart"
Cohesion: 0.06
Nodes (8): chart(), row(), TestMarakas, TestPlacement, TestReductions, TestRules, TestThreePairs, TestYears

### Community 22 - "calcMath.ts"
Cohesion: 0.06
Nodes (50): antardasas(), aprakasha(), arcYears(), arudha(), ascendant(), charaKarakas(), clockHours(), d12Sign() (+42 more)

### Community 23 - "SouthGrid.tsx"
Cohesion: 0.07
Nodes (72): Jamakkol, JamakkolPoint, Moment, bhavaOfBox(), bodyKind(), bodySizes, Box, columns() (+64 more)

### Community 24 - "norm360"
Cohesion: 0.02
Nodes (108): compute_bhrigu_pada_progression(), fertility_reading(), progression_sun_arc(), solar_progression_years(), sudarsana_progression_arc(), compute_all_graha_arudhas(), compute_arudha_pada(), compute_graha_arudha() (+100 more)

### Community 25 - "Astrocartography.tsx"
Cohesion: 0.07
Nodes (46): AstroBand, AstroLine, AREAS, Astrocartography(), Bands(), bandSpots(), cityMarks(), COPIES (+38 more)

### Community 26 - "swisseph/src/lib.rs"
Cohesion: 0.02
Nodes (79): APP_TO_TRUE, BIT_ASTRO_TWILIGHT, BIT_CIVIL_TWILIGHT, BIT_DISC_BOTTOM, BIT_DISC_CENTER, BIT_FIXED_DISC_SIZE, BIT_GEOCTR_NO_ECL_LAT, BIT_HINDU_RISING (+71 more)

### Community 27 - "math"
Cohesion: 0.04
Nodes (42): deltat_se202(), _tidal(), _armc_from_mc(), _asc1(), _asc_from_armc(), bhava_spans(), _check_latitude(), compute_campanus_houses() (+34 more)

### Community 28 - "finance.py"
Cohesion: 0.05
Nodes (38): _bar_ends(), blocks_events(), ccxt_ohlc(), check_span(), _conjunctions(), hits(), _eclipses(), events() (+30 more)

### Community 29 - "MatchingCompare.tsx"
Cohesion: 0.03
Nodes (128): chartName(), MatchArea, MatchCell, MatchCompare, MatchDetail, MatchKuja, MatchMatrix, MatchPart (+120 more)

### Community 30 - "test_engine.py"
Cohesion: 0.03
Nodes (33): compute_baalaadi_avastha(), compute_comprehensive_planetary_avasthas(), compute_deeptaadi_avastha(), compute_jagrataadi_avastha(), compute_lajjitadi_avastha(), graha_avasthas(), _jh_owns(), compute_angular_separation_return() (+25 more)

### Community 31 - "jpl_kernel/src/lib.rs"
Cohesion: 0.09
Nodes (44): aberrate(), add(), at(), AU_KM, C, calc(), cross(), deflect() (+36 more)

### Community 32 - "ui.tsx"
Cohesion: 0.09
Nodes (41): Home, BirthDialog(), blankFields(), Clock, clockFields(), CoordFmt, DmsFields(), Fields (+33 more)

### Community 33 - "Traditions.tsx"
Cohesion: 0.09
Nodes (50): TraditionExtra, TraditionPart, ABBR, BA_ZHAI, bodyLabel(), Box(), Chinese(), ChineseChart() (+42 more)

### Community 34 - "store.ts"
Cohesion: 0.11
Nodes (26): Birth, DasaEvent, Meta, Recast, Item, apply(), BAR_HIDDEN, ChartDoc (+18 more)

### Community 35 - "Chakras.tsx"
Cohesion: 0.04
Nodes (106): ChakraOptions, Chakras, SpecialPoint, WheelSlot, ABBR27, ABBR28, ASPECT, BASE_POINTS (+98 more)

### Community 36 - "modes.py"
Cohesion: 0.05
Nodes (32): add_months(), angular_return(), _at(), _body(), _chart(), _eclipse(), entry_chart(), fit_dasa() (+24 more)

### Community 37 - "charts.py"
Cohesion: 0.08
Nodes (29): group(), argala_signs(), _arudhas(), bodies(), _boxed(), _check(), _duration(), highlight() (+21 more)

### Community 38 - "key_info.py"
Cohesion: 0.10
Nodes (16): anga_graha(), aspect_evaluation_row(), aspected_stars(), brahma_rudra_maheswara(), drekkana_labels(), latta_star(), _lord28(), nak27() (+8 more)

### Community 39 - "Longevity.tsx"
Cohesion: 0.08
Nodes (46): Ages, LgBody, LongevityData, LongevityHeadline, LongevitySection, deathAt(), useDeath(), ageAt() (+38 more)

### Community 40 - "domains.rs"
Cohesion: 0.06
Nodes (52): ab(), ahead(), AHEAD_CAP, AHEAD_GRAHAS, AHEAD_YEARS, BENEFICS, bisect(), capitalize() (+44 more)

### Community 41 - "panchanga.py"
Cohesion: 0.07
Nodes (19): evaluate_maraka_grahas(), find_laghu_parasari_raja_yogas(), compute_bhava_tithis(), compute_durmuhurta_timings(), compute_full_panchanga(), compute_gowri_panchangam(), compute_karana(), compute_muhurta_timings() (+11 more)

### Community 42 - "vargas.rs"
Cohesion: 0.09
Nodes (62): amsa_ruler(), bhava_chart_sign(), cn_le(), CUSTOM_PERIOD, CUSTOM_START, custom_varga(), d10(), d108() (+54 more)

### Community 44 - "places.py"
Cohesion: 0.15
Nodes (10): _connect(), countries(), _db_path(), _elevation_sql(), _place_dict(), search(), _search_geonames(), states() (+2 more)

### Community 45 - "app/__init__.py"
Cohesion: 0.08
Nodes (73): ChartReq, _found(), AngularReq, CalendarReq, change_timezone(), CorrelationReq, LifecycleReq, mode_angular_return() (+65 more)

### Community 46 - "lore.py"
Cohesion: 0.06
Nodes (27): _bhavas(), _bodies(), house_type(), houses(), kp(), mars_bhavas(), _dignity(), graha_insights() (+19 more)

### Community 47 - "astrocartography.py"
Cohesion: 0.09
Nodes (20): armc_curves(), band_areas(), bands(), crossings(), at(), edge(), ecliptic_poles(), _equatorial() (+12 more)

### Community 48 - "ephemeris/__init__.py"
Cohesion: 0.03
Nodes (95): build_chart(), _ayanamsa_first(), _ayanamsa_spec(), ayanamsa_value(), _ayanamsa_value(), _calc_flags(), _computed(), _delta_t() (+87 more)

### Community 49 - "Muhurta.tsx"
Cohesion: 0.08
Nodes (42): FestivalCalendar, Festivals, LunarSystem, MuhurtaDay, Place, calLabel(), calTip(), DayView() (+34 more)

### Community 50 - "sign_strength.py"
Cohesion: 0.05
Nodes (29): chara_karaka_slots(), _amsa_context(), AmsaBala, vaiseshikamsa_counts(), _aspect_score(), bhava_arudhas(), dasa_sign_lord(), _deg() (+21 more)

### Community 51 - "core_logic/__init__.py"
Cohesion: 0.03
Nodes (43): compute_ashtakavarga_ayurdaya(), compute_bav_and_sav(), compute_bhava_driven_sav(), compute_eight_contributor_sav(), compute_prastara_ashtakavarga(), compute_shodhya_pinda(), compute_shodhya_pinda_sensitive_points(), ekadhipatya_sodhana() (+35 more)

### Community 52 - "muhurta.py"
Cohesion: 0.06
Nodes (27): eras(), lunar_month(), calendars(), data(), tithi_text(), view(), year(), _at() (+19 more)

### Community 53 - "api/transit.rs"
Cohesion: 0.04
Nodes (56): anga_graha(), ANGA_INDEX, ANGA_LIMBS, ANGA_NINE, ANGA_RESULTS, ANGA_SIX, ARUDHAS, aspect_hit() (+48 more)

### Community 54 - "longevity.py"
Cohesion: 0.14
Nodes (32): _ad_item(), _age(), _amsa_table(), _arc_table(), ashtakavarga_section(), _body(), _chip(), _date() (+24 more)

### Community 55 - "longevity.rs"
Cohesion: 0.07
Nodes (47): AB, ad_item(), age(), AGE_ROWS, amsa_table(), arc_table(), ashtakavarga_section(), beyond() (+39 more)

### Community 56 - "MuhurtaFind.tsx"
Cohesion: 0.11
Nodes (39): Festival, FestivalDate, FestivalDay, FestivalTime, MuhurtaEvent, MuhurtaFind, MuhurtaJudged, MuhurtaWindow (+31 more)

### Community 57 - "Natal"
Cohesion: 0.12
Nodes (3): _degrees(), Natal, three_pairs()

### Community 58 - "TestAuth"
Cohesion: 0.09
Nodes (3): hash_password(), reset_password(), TestAuth

### Community 59 - "mundane_ncei.py"
Cohesion: 0.31
Nodes (7): build(), country_table(), fetch(), iso_codes(), main(), moment(), place()

### Community 60 - "strengths.py"
Cohesion: 0.09
Nodes (23): ashtakavarga_tables(), _ekadhipatya_pair(), prastara_tables(), ashtakavarga_of(), ashtakavarga_view(), bar_group(), bars_of(), cusp_bala_of() (+15 more)

### Community 61 - "varga_charts.py"
Cohesion: 0.10
Nodes (40): amsa_ruler(), bhava_chart_sign(), _cn_le(), custom_varga(), d10(), d108(), d11(), d12() (+32 more)

### Community 62 - "BirthData"
Cohesion: 0.10
Nodes (26): _day(), _end(), lunar_date(), new_moon_by(), next_new_moon(), TestChineseCalendar, available(), chinese() (+18 more)

### Community 63 - "env"
Cohesion: 0.14
Nodes (14): APPLE_API_ISSUER, APPLE_API_KEY, APPLE_API_KEY_CONTENT, APPLE_CERTIFICATE, APPLE_CERTIFICATE_PASSWORD, APPLE_SIGNING_IDENTITY, AZURE_CERTIFICATE_PROFILE, AZURE_CLIENT_ID (+6 more)

### Community 64 - "view_routes.py"
Cohesion: 0.09
Nodes (35): amsa(), AmsaReq, ashtakavarga(), AshtakavargaReq, aspect_table(), AspectTableReq, bars(), BarsReq (+27 more)

### Community 65 - "service.py"
Cohesion: 0.05
Nodes (90): to_jsonable(), AdjustIn, amsa(), angular_return(), ashtakavarga(), aspect_table(), astrocartography(), bars() (+82 more)

### Community 66 - "translate.ts"
Cohesion: 0.07
Nodes (43): GRAMMAR, loaded, PAKSHA, SIGN_ABBR, SIGN_KEYS, wordsFor(), CHART_LABELS, KEYS (+35 more)

### Community 67 - "muhurtaMath.ts"
Cohesion: 0.11
Nodes (32): AVOID_BAND, bandsOf(), Dial(), GOOD_BAND, Hit, Pick, PLANET, PopInfo (+24 more)

### Community 68 - "nakshatra.py"
Cohesion: 0.13
Nodes (17): _by_lord(), _conditional(), _cycle(), dasa_seed(), _elongation(), _forward_subs(), group_dasa(), karana_chaturaseeti_dasa() (+9 more)

### Community 69 - "server/__init__.py"
Cohesion: 0.07
Nodes (9): BodyLimit, ephemeris_unavailable(), healthz(), host_ok(), swiss_ephemeris_error(), EngineRoutes, _send_json(), client() (+1 more)

### Community 70 - "mundane_data.py"
Cohesion: 0.06
Nodes (20): birth_of(), dataset(), dropped(), _eclipses(), _event_factors(), _factors(), _file(), _files() (+12 more)

### Community 71 - "graha.py"
Cohesion: 0.14
Nodes (11): _ak_graha_years(), ak_kendradi_graha_dasa(), buddhi_gati_dasa(), _count_to(), _graha_order(), karakas(), moola_dasa(), _moola_years() (+3 more)

### Community 72 - "_Yogas"
Cohesion: 0.15
Nodes (3): owns(), rasi_drishti(), _Yogas

### Community 73 - "sign"
Cohesion: 0.11
Nodes (13): best_dasa(), _conditions(), _dignity(), _house(), _lord(), _strength(), chart(), result() (+5 more)

### Community 74 - "_db"
Cohesion: 0.09
Nodes (31): signed_in_only(), _back(), _creds(), _db(), delete_account(), delete_chart(), delete_feedback(), delete_shared() (+23 more)

### Community 75 - "Finance.tsx"
Cohesion: 0.08
Nodes (31): FinanceBar, FinanceEvent, FinanceEventKind, FinanceSuggest, barAt(), Change, changeOver(), dayStart() (+23 more)

### Community 76 - "App.tsx"
Cohesion: 0.05
Nodes (70): About(), CREDITS, Emblem(), Account, CHART_FILES, CloudChart, RoddenChart, SharedChart (+62 more)

### Community 77 - "ayurdaya.rs"
Cohesion: 0.04
Nodes (52): add(), ANTIDOTES, APOKLIMA, BALARISHTA, CLASSES, Death, DEEP_EXALTATION, degrees() (+44 more)

### Community 78 - "Predictions.tsx"
Cohesion: 0.13
Nodes (27): Answer, Answers, answerText(), chartKey(), COUNTS, EMPTY, EVENT_KINDS, Facts (+19 more)

### Community 79 - "auth.py"
Cohesion: 0.08
Nodes (27): _account(), AccountIn, AvatarIn, change_password(), ChartIn, _check_names(), _check_room(), FactsIn (+19 more)

### Community 80 - "Yogas"
Cohesion: 0.09
Nodes (27): chart_yogas(), debil(), exalt(), Found, graha_drishti(), karakas(), lagna_degree(), m12() (+19 more)

### Community 81 - "events.py"
Cohesion: 0.08
Nodes (16): _builder_key(), event_dasa(), event_year_definition(), event_years(), fitted_to_span(), locate_event(), nakshatra_progression_arc(), sub_periods() (+8 more)

### Community 82 - "Timeline.tsx"
Cohesion: 0.14
Nodes (27): SkyPlace, TimelineYear, TimeSpan, ab(), ABBR, Conjunctions(), date(), dms() (+19 more)

### Community 83 - "muhurta.rs"
Cohesion: 0.06
Nodes (43): AMRIT_SIDDHI, at(), BAD_TARAS, BAD_YOGAS, chandra_house(), combust(), Day, day() (+35 more)

### Community 84 - "ayurdaya.py"
Cohesion: 0.06
Nodes (21): amsayu(), _arc_span(), arc_years(), ashtakavarga_years(), class_of_years(), _clean(), death_circumstances(), _hurt() (+13 more)

### Community 85 - "server/transits.py"
Cohesion: 0.02
Nodes (59): basics(), body_group(), core_info(), _dms(), extra_points(), _hms(), _hms12(), many_vargas() (+51 more)

### Community 86 - "_tables"
Cohesion: 0.09
Nodes (22): _tables(), _aspects(), hits(), _clock(), _dp_line(), _entries(), _ephemeris(), laghu_parasari() (+14 more)

### Community 87 - "report.py"
Cohesion: 0.28
Nodes (12): _av(), basic(), chart_box(), complete(), dasa_block(), header(), kalachakra_title(), _lon() (+4 more)

### Community 88 - "core_logic/transits.py"
Cohesion: 0.06
Nodes (20): civil_day_panchanga(), part(), _ends(), check_sade_sati(), compute_anga_graha_transits(), compute_kota_chakra_placement(), compute_latta_afflictions(), compute_murthi_nirnaya() (+12 more)

### Community 89 - "dasas.py"
Cohesion: 0.21
Nodes (4): Dasa, level(), options(), _options()

### Community 90 - "python/src/lib.rs"
Cohesion: 0.10
Nodes (32): ayanamsa_value(), birth_arg(), birth_of(), call(), chinese(), config_of(), day_lords(), day_night_span() (+24 more)

### Community 91 - "Sky"
Cohesion: 0.10
Nodes (11): _bisect(), _calendar(), criteria(), _days(), _eclipses(), _entry(), _month_name(), _parana() (+3 more)

### Community 92 - "financeLanes.ts"
Cohesion: 0.14
Nodes (20): barAxis(), barTicks(), DOTS, fitLanes(), fromClock(), GAP, laneHeight(), laneRows() (+12 more)

### Community 93 - "traditionsMath.ts"
Cohesion: 0.11
Nodes (22): AZTEC_SIGNS, BRANCH_ANIMALS, BRANCH_HANZI, BRANCHES, branchIndex(), FLIGHT, flyStars(), LO_SHU (+14 more)

### Community 94 - "JChart"
Cohesion: 0.09
Nodes (11): JChart, sudarsana_chakra_dasa(), brahma_dasa(), brahma_planet(), chakra_dasa(), _forward_from(), navamsa_dasa(), rasi_bhukta_vimsottari_dasa() (+3 more)

### Community 95 - "api/panchanga.rs"
Cohesion: 0.07
Nodes (41): aspects(), ASPECTS, clock(), DP_HEAD, dp_line(), entries(), ephemeris_text(), int_field() (+33 more)

### Community 96 - "Mundane.tsx"
Cohesion: 0.09
Nodes (17): ABOUT, Col, COLS, DATE, KIND, Listing, ListKey, needs() (+9 more)

### Community 97 - "Period"
Cohesion: 0.18
Nodes (48): Period, periods(), AD_STEPS, ak_kendradi_rasi_dasa(), brahma_dasa(), brahma_planet(), chakra_dasa(), chara_knrao_dasa() (+40 more)

### Community 98 - "natal.rs"
Cohesion: 0.08
Nodes (40): debilitation(), exaltation(), KARAKA_SLOTS, MB_ROWS, MKS_HOUSES, MRITYU_BHAGA_MAANDI, MRITYU_BHAGA_PARASARA, MRITYU_MOON_SARAVALI (+32 more)

### Community 100 - "zones.ts"
Cohesion: 0.21
Nodes (18): place(), ZoneInput(), ZONE_COUNTRY, browserZone(), countryOf(), guessZone(), HALF_HOURS, offsetOf() (+10 more)

### Community 101 - "mundaneMath.ts"
Cohesion: 0.11
Nodes (20): categories(), categoryOf(), Cell, chiSquareP(), compare(), Confidence, DatasetName, DATASETS (+12 more)

### Community 102 - "birth_of"
Cohesion: 0.24
Nodes (3): sections(), table(), TestLongevity

### Community 103 - "TestEngine"
Cohesion: 0.14
Nodes (3): schema(), client(), TestEngine

### Community 104 - "catalogue.rs"
Cohesion: 0.09
Nodes (32): build(), build_with(), CATALOGUE, dasa_label(), entry(), exists(), flag(), int() (+24 more)

### Community 105 - "TestAstrocartography"
Cohesion: 0.21
Nodes (5): house_with(), lon_at(), post(), TestAstrocartography, wrap()

### Community 106 - "shadbala.rs"
Cohesion: 0.07
Nodes (36): amsa_context(), AmsaBala, AmsaCtx, aspect_value(), AYANA_SIGN, BAD_SAYANADI, CHESHTA, compound_relationships() (+28 more)

### Community 107 - "Intro.tsx"
Cohesion: 0.19
Nodes (18): around(), circle(), design(), petal(), polar(), Pt, quad(), R (+10 more)

### Community 108 - "Natal"
Cohesion: 0.12
Nodes (13): amsayu(), clean(), death_circumstances(), hurt(), lagna_cut(), lagna_lord_with(), marakas(), moon_with_malefic() (+5 more)

### Community 109 - "core_logic/jamakkol.py"
Cohesion: 0.14
Nodes (8): aarudam(), jama_grahas(), jamam(), kalam_points(), kavippu(), points(), udayam(), veethi()

### Community 110 - "kalachakra.py"
Cohesion: 0.12
Nodes (10): _md(), periods(), karaka_dasa(), kalachakra_dasa(), kalachakra_pada(), kalachakra_row(), kalachakra_rule(), _kc_table_row() (+2 more)

### Community 111 - "steps"
Cohesion: 0.09
Nodes (24): run, runs-on, steps, jobs, engine, unittest, python, name (+16 more)

### Community 112 - "zones.rs"
Cohesion: 0.11
Nodes (29): abbr(), After, Fixed, Rules, bad(), Bytes, Bytes<'a>, Cache (+21 more)

### Community 113 - "login"
Cohesion: 0.28
Nodes (6): check_password(), _client(), _guard(), login(), _own_password(), SignIn

### Community 114 - "strength.rs"
Cohesion: 0.11
Nodes (32): aspect_score(), bhava_arudhas(), co_lord_head(), count(), dasa_sign_lord(), debilitation(), deg(), direction_override() (+24 more)

### Community 115 - "chart_routes.py"
Cohesion: 0.15
Nodes (13): basics(), BhavaReadingReq, chart(), graha_insights(), GrahaInsightsReq, houses(), HousesReq, kp() (+5 more)

### Community 116 - "remedies.py"
Cohesion: 0.18
Nodes (9): _abhukta_mula(), calculation_topics(), chart_flags(), _jyeshtha_gandanta(), _load(), _moon_gandanta(), _near_eclipse(), _sankranti() (+1 more)

### Community 117 - "Places"
Cohesion: 0.06
Nodes (10): Patterns, Records, aliases(), founding(), moment_of_listing(), open_time(), Places, rodden_listing() (+2 more)

### Community 118 - "language.ts"
Cohesion: 0.18
Nodes (17): attr(), ATTRS, back, cache, listen(), listeners, observer, ordinals() (+9 more)

### Community 119 - "finance.rs"
Cohesion: 0.12
Nodes (32): aspects(), BLOCK_MS, blocks_events(), COMBUST_BODIES, eclipses(), event(), events(), fetch() (+24 more)

### Community 121 - "DasaChart"
Cohesion: 0.13
Nodes (28): by_lord(), cycle(), DasaChart, conditional(), dasa_seed(), DASA_SEEDS, elongation(), group_dasa() (+20 more)

### Community 122 - "dasa_routes.py"
Cohesion: 0.19
Nodes (11): best_dasa(), dasa(), dasa_list(), dasa_transit(), DasaReq, entry_chart(), locate_event(), LocateReq (+3 more)

### Community 123 - "PriceChart"
Cohesion: 0.20
Nodes (15): aspectSide(), aspectW(), bandColor(), eventAbbr(), eventActor(), eventColor(), grahaStyle(), isAspect() (+7 more)

### Community 124 - "ephemeris/mod.rs"
Cohesion: 0.03
Nodes (97): adjust_in(), Adjusted, adjusted(), AdjustIn, apply_process_wide(), from_body(), PLANET_ABBR, PLANETS (+89 more)

### Community 125 - "mundaneMath.test.ts"
Cohesion: 0.15
Nodes (12): fmtDate(), FactorRow, NO_FILTER, bce, draw, india, quake, unsworn (+4 more)

### Community 126 - "signup"
Cohesion: 0.17
Nodes (7): _check_terms(), _first_name_username(), _give_samples(), sample_charts(), signup(), SignUp, _throttle()

### Community 127 - "local.rs"
Cohesion: 0.12
Nodes (18): Answer, call(), chart_name(), charts_are_files(), decode(), fail(), file_name(), KEPT_MOST (+10 more)

### Community 128 - "compatibility/__init__.py"
Cohesion: 0.09
Nodes (19): get_natural_relationship(), _apart(), compare_charts(), mars(), relation(), side(), _place_class(), _sign() (+11 more)

### Community 129 - "calls.rs"
Cohesion: 0.10
Nodes (20): amsa(), b(), bools(), call(), f(), floats(), i(), ints() (+12 more)

### Community 132 - "Festivals"
Cohesion: 0.27
Nodes (3): dates(), Festivals, items()

### Community 133 - "Value"
Cohesion: 0.12
Nodes (21): Nodes, Mean, True, check(), coerces_as_pydantic(), default_of(), DEFAULTS, defaults_are_the_tables() (+13 more)

### Community 134 - "bridge.rs"
Cohesion: 0.12
Nodes (5): Bridge, BRIDGE, Pending, start(), webos()

### Community 136 - "mundane_finance.py"
Cohesion: 0.06
Nodes (46): big_companies(), build(), home(), listings(), match(), reference(), trusted(), yahoo_day() (+38 more)

### Community 137 - "longitude_sums.py"
Cohesion: 0.25
Nodes (3): label(), part_in_division(), rows()

### Community 138 - "Finance"
Cohesion: 0.20
Nodes (11): FinanceOhlc, eventMatches(), EventsMenu(), Finance(), fmtPrice(), fmtWhen(), nearestBar(), safeZone() (+3 more)

### Community 139 - "c_char"
Cohesion: 0.22
Nodes (13): Error, message(), swe_calc_ut(), swe_deltat_ex(), swe_fixstar_ut(), swe_lun_eclipse_when(), swe_lun_eclipse_when_loc(), swe_rise_trans() (+5 more)

### Community 140 - "ref_node_assert"
Cohesion: 0.15
Nodes (11): plan, nameAnka(), SYLLABLES, BEFORE, CONSONANTS, MARKS, OFFSET, toDevanagari() (+3 more)

### Community 141 - "Detail"
Cohesion: 0.33
Nodes (9): Badge(), Detail(), fmtTime(), shortName(), useAdd(), useOpen(), foundingOf(), titleOf() (+1 more)

### Community 142 - "timeline.rs"
Cohesion: 0.09
Nodes (24): BODIES, eclipses_of(), GANDANTA, HEAVY, in_gandanta(), iso(), JOVIAN_YEAR, KALI (+16 more)

### Community 143 - "kp_astrology.py"
Cohesion: 0.06
Nodes (23): dasa_year_mapper(), advance(), f(), local(), rebased(), to_date(), to_date_moon(), cusp() (+15 more)

### Community 145 - "src/places.rs"
Cohesion: 0.11
Nodes (17): POINT_NAMES, string(), STRING_TABLES, string_tables(), connect(), countries(), float_of(), json_of() (+9 more)

### Community 146 - "cell"
Cohesion: 0.18
Nodes (22): _house(), _sign_dignity(), ab(), alone(), cell(), dignity_tone(), _doshas(), kuja_cancelled() (+14 more)

### Community 147 - "both"
Cohesion: 0.21
Nodes (4): both(), random_births(), TestSearches, TestStrengthRoutes

### Community 149 - "host.sh"
Cohesion: 0.52
Nodes (5): admin(), alive(), halt(), keep(), host.sh script

### Community 150 - "events.rs"
Cohesion: 0.17
Nodes (17): builder(), Extra, event_dasa(), event_view(), event_year_definition(), event_years(), fit_dasa(), fitted_to_span() (+9 more)

### Community 151 - "Filters"
Cohesion: 0.38
Nodes (7): byKind(), Filters(), MultiPick(), applyFilter(), countBy(), indicesOf(), kindOf()

### Community 152 - "TestJplKernel"
Cohesion: 0.13
Nodes (4): arcsec(), TestJplKernel, TestSwissIsTheDefault, TestSwissOnDE442

### Community 155 - "serve.rs"
Cohesion: 0.17
Nodes (12): answer(), api(), asset(), CSP, decode_path(), detail(), dist_file(), engine_paths() (+4 more)

### Community 156 - "avasthas.rs"
Cohesion: 0.10
Nodes (18): ACTIVITY, AGE, ALERTNESS, graha_avasthas(), INTENSITY, LORDS_1, MALEFIC, MOOD (+10 more)

### Community 157 - "rodden.py"
Cohesion: 0.15
Nodes (6): chart(), facts(), listing(), _query(), with_death(), Rodden

### Community 158 - "tableRows"
Cohesion: 0.43
Nodes (7): cellText(), colActive(), ColMenu(), Database(), DataTable(), tableRows(), cellMatches()

### Community 159 - "graha.rs"
Cohesion: 0.19
Nodes (19): ak_kendradi_graha_dasa(), buddhi_gati_dasa(), count_to(), graha_order(), karaka_dasa(), karakas(), m12(), moola_dasa() (+11 more)

### Community 160 - "build_places_db.py"
Cohesion: 0.29
Nodes (11): build_fts(), download(), ensure(), iter_dump(), load_admin1(), load_countries(), load_places(), log() (+3 more)

### Community 161 - "rem"
Cohesion: 0.15
Nodes (21): arc_contains(), bhava_spans(), house_of(), Span, sign_of(), classical_combustion(), drekkana(), fold180() (+13 more)

### Community 162 - "zoneClock"
Cohesion: 0.40
Nodes (5): flagParts(), fullWhen(), pad2(), shortWhen(), zoneClock()

### Community 163 - "Result"
Cohesion: 0.06
Nodes (35): ADDED_LAGNAS, BODIES, combinations(), laghu_parasari(), NAMES, part_in_division(), POINTS, Error (+27 more)

### Community 165 - "kalachakra.rs"
Cohesion: 0.19
Nodes (14): entry(), kalachakra_dasa(), kalachakra_row(), kalachakra_rule(), kalachakra_sign(), KALACHAKRA_YEARS, KC_A, KC_B (+6 more)

### Community 166 - "api/mod.rs"
Cohesion: 0.08
Nodes (25): detail(), find(), handle(), Handler, matches(), query(), Route, ROUTES (+17 more)

### Community 167 - "main.tsx"
Cohesion: 0.15
Nodes (12): chain, Changes, flush(), leave(), pending, pull(), send(), watch() (+4 more)

### Community 169 - "skipUnless"
Cohesion: 0.14
Nodes (6): call(), longitudes(), TestDesktopCsp, TestLongevity, TestPortedFunctions, TestStrengths

### Community 170 - "conditional.rs"
Cohesion: 0.23
Nodes (12): best_dasa(), conditions(), DASAS, dignity(), ENEMY, house(), lord(), OWN_SIGNS (+4 more)

### Community 171 - "sky.rs"
Cohesion: 0.22
Nodes (7): deltat_se202(), DT, J2000, TABLE_START, tidal(), TIDAL_DE431, TIDAL_TABLE

### Community 172 - "threading"
Cohesion: 0.20
Nodes (4): _client(), main(), answer(), main()

### Community 173 - "aspects.rs"
Cohesion: 0.20
Nodes (9): GRAHA_LIST, naisargika(), natural_relationship(), natural_row(), node_columns(), NODE_ROW, panchadha_maitri(), parasara_drik_virupas() (+1 more)

### Community 174 - "test_astrocartography.py"
Cohesion: 0.16
Nodes (7): inside(), lon_at(), off(), TestAstrocartography, edge(), _visits(), edge()

### Community 176 - "dashas.py"
Cohesion: 0.09
Nodes (18): chara_sign_years(), compare_vimshottari_seeds(), compute_chara_dasa(), compute_narayana_dasa_timeline(), compute_narayana_dasa_years(), compute_narayana_sign_order(), compute_vimshottari_balance(), compute_vimshottari_tree() (+10 more)

### Community 178 - "drig_dasa"
Cohesion: 0.17
Nodes (6): chara_knrao_dasa(), chara_parasara_dasa(), _co_lord(), drig_dasa(), _lord(), _steps_sub()

### Community 179 - "sahams.rs"
Cohesion: 0.18
Nodes (7): LORDS, NO_SWAP, saham_longitude(), saham_longitudes(), SAHAMA_NAMES, SAHAMS, sign_of()

### Community 180 - "tajika.rs"
Cohesion: 0.17
Nodes (12): DEBIL, EXALT, HADDA_ENDS, hadda_lord(), HADDA_LORDS, HARSHA_CLASS, HARSHA_HOUSE, HOUSE_LORDS (+4 more)

### Community 181 - "R"
Cohesion: 0.31
Nodes (13): extra_bodies(), houses(), iching(), input(), lalkitab(), norm(), num(), numerology() (+5 more)

### Community 182 - "src-tauri/src/lib.rs"
Cohesion: 0.27
Nodes (3): app_url(), dirs_downloads(), run()

### Community 183 - "dasa/mod.rs"
Cohesion: 0.20
Nodes (8): PADA, NAK, nakshatra_progression_arc(), PLANET_ABBR, Rule, SIGN_ABBR, Sub, sub_periods()

### Community 184 - "arc_span"
Cohesion: 0.21
Nodes (9): arc_span(), arc_years(), lagna_years(), navamsa_years(), Reduced, Span, SpanRow, Spans (+1 more)

### Community 186 - "ashtakavarga.rs"
Cohesion: 0.25
Nodes (10): ashtakavarga_tables(), BINDUS, ekadhipatya_pair(), EKADHIPATYA_PAIRS, GRAHA_MULT, PARASARA_CELLS, prastara_tables(), RASI_MULT (+2 more)

### Community 188 - "norm360"
Cohesion: 0.14
Nodes (25): aprakash_grahas(), bhava_lagna(), bhrigu_bindu(), ghati_lagna(), hora_lagna(), indu_lagna(), indu_lagna_longitude(), indu_rays() (+17 more)

### Community 189 - "Card"
Cohesion: 0.22
Nodes (11): cap(), Card(), facts(), fmtYear(), money(), num(), outcomeOf(), Overview() (+3 more)

### Community 190 - "sudarshana-engine"
Cohesion: 0.47
Nodes (6): sudarshana-engine, jpl-kernel, sudarshana, sudarshana-desktop, swisseph, traditions

### Community 191 - "c_int"
Cohesion: 0.20
Nodes (9): day_of_week(), julday(), julday_round_trips(), revjul(), swe_day_of_week(), swe_houses(), swe_houses_armc(), swe_julday() (+1 more)

### Community 192 - "DateTime"
Cohesion: 0.05
Nodes (37): weekday(), at(), DIVISIONS, KINDS, NAK_FAMILY, SEED_OF_POINT, when(), Dasas (+29 more)

### Community 193 - "py.rs"
Cohesion: 0.22
Nodes (3): parse_float(), strip(), sum()

### Community 194 - "with"
Cohesion: 0.20
Nodes (10): with, draft, enableCrossOsArchive, files, if-no-files-found, key, name, node-version (+2 more)

### Community 195 - "lock"
Cohesion: 0.22
Nodes (9): cstring(), ephe_flag(), jpl_span(), lock(), moshier_sun_without_files(), swe_set_delta_t_userdef(), swe_set_ephe_path(), swe_set_jpl_file() (+1 more)

### Community 200 - "_timing"
Cohesion: 0.31
Nodes (4): _timing(), next_md(), now(), _when()

### Community 203 - "share_chart"
Cohesion: 0.22
Nodes (6): FeedbackIn, rename_chart(), RenameIn, send_feedback(), share_chart(), ShareIn

### Community 205 - "desktop.yml"
Cohesion: 0.25
Nodes (7): jobs, name, branches, tags, True, push, workflow_dispatch

### Community 206 - "ChartSpec"
Cohesion: 0.32
Nodes (4): ChartSpec, relationships(), _friends(), view()

### Community 207 - "part"
Cohesion: 0.39
Nodes (3): birth(), part(), TestTraditions

### Community 208 - "steps"
Cohesion: 0.29
Nodes (7): steps, if, name, run, shell, uses, working-directory

### Community 209 - "include"
Cohesion: 0.29
Nodes (7): strategy, os, rust_targets, target, include, fail-fast, matrix

### Community 211 - "Paths"
Cohesion: 0.60
Nodes (4): get(), init(), Paths, PATHS

### Community 212 - "Files"
Cohesion: 0.33
Nodes (5): Files, FILES, files(), init(), JPL_SPAN

### Community 213 - "marakas"
Cohesion: 0.33
Nodes (3): marakas(), _curl(), text()

### Community 214 - "special_tithis"
Cohesion: 0.33
Nodes (3): special_tithis(), tithi_lord(), tithi_name()

### Community 216 - "build"
Cohesion: 0.40
Nodes (5): env, runs-on, MAC_SIGNING, WIN_SIGNING, build

## Knowledge Gaps
- **57 isolated node(s):** `sudarshana-desktop`, `sudarshana-engine`, `Before`, `No`, `Planet` (+52 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 2804 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **36 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Value` connect `Value` to `calls.rs`, `json`, `Value`, `festivals.rs`, `timeline.rs`, `src/places.rs`, `events.rs`, `avasthas.rs`, `Result`, `api/mod.rs`, `domains.rs`, `conditional.rs`, `traditions/src/lib.rs`, `tajika.rs`, `api/transit.rs`, `R`, `longevity.rs`, `dasa/mod.rs`, `DateTime`, `Yogas`, `muhurta.rs`, `python/src/lib.rs`, `api/panchanga.rs`, `catalogue.rs`, `shadbala.rs`, `finance.rs`, `DasaChart`, `ephemeris/mod.rs`, `local.rs`?**
  _High betweenness centrality (0.031) - this node is a cross-community bridge._
- **Are the 78 inferred relationships involving `norm360()` (e.g. with `compute_aspect_details()` and `compute_parasara_drik_virupas()`) actually correct?**
  _`norm360()` has 78 INFERRED edges - model-reasoned connections that need verification._
- **What connects `sudarshana-desktop`, `sudarshana-engine`, `Before` to the rest of the system?**
  _57 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `useChart` be split into smaller, more focused modules?**
  _Cohesion score 0.04881244881244881 - nodes in this community are weakly interconnected._
- **Why does `Result` connect `Result` to `Value`, `json`, `Config`, `Value`, `festivals.rs`, `timeline.rs`, `src/places.rs`, `events.rs`, `graha.rs`, `kalachakra.rs`, `api/mod.rs`, `domains.rs`, `vargas.rs`, `api/transit.rs`, `longevity.rs`, `dasa/mod.rs`, `DateTime`, `muhurta.rs`, `api/panchanga.rs`, `Period`, `catalogue.rs`, `zones.rs`, `finance.rs`, `DasaChart`, `ephemeris/mod.rs`?**
  _High betweenness centrality (0.023) - this node is a cross-community bridge._
- **Should `Value` be split into smaller, more focused modules?**
  _Cohesion score 0.0417195719209142 - nodes in this community are weakly interconnected._
- **Why does `TestJplKernel` connect `TestJplKernel` to `ephemeris/__init__.py`?**
  _High betweenness centrality (0.015) - this node is a cross-community bridge._