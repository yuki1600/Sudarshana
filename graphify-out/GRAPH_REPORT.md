# Graph Report - Sudarshana-Revamped  (2026-12-02)

## Corpus Check
- 280 files · ~443,142 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 18 file(s) not represented in the graph (top: .css 12, (none) 5, .example 1)

## Summary
- 5738 nodes · 15527 edges · 181 communities (158 shown, 23 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 459 edges (avg confidence: 0.86)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `161517af`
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
- core_logic/chakras.py
- shadbala/__init__.py
- App.tsx
- time_search.py
- SouthGrid.tsx
- re
- BirthDialog.tsx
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
- useChart
- components.py
- _Yogas
- muhurta.py
- MatchingCompare.tsx
- login
- Traditions.tsx
- parse_jhd_file
- longevity.py
- report.py
- mundane_ncei.py
- test_pending_options.py
- Astrocartography.tsx
- json
- App.tsx
- sign
- periods
- ChartReq
- TestAuth
- view_routes.py
- server/__init__.py
- mundane_data.py
- Predictions.tsx
- Mundane.tsx
- _tables
- _db
- Timeline.tsx
- ref_react
- translate.ts
- ayurdaya.py
- auth.py
- core_logic/transits.py
- events.py
- build_places_db.py
- muhurtaMath.ts
- zones.ts
- basics.py
- BaseModel
- Finance.tsx
- MatchingRank.tsx
- _dasa_any
- ashtakavarga.py
- lore.py
- core_logic/jamakkol.py
- kp_astrology.py
- charts.py
- remedies.py
- house_systems.py
- festivals.py
- Intro.tsx
- Panels.tsx
- TestEphemerisAdditions
- varga_longitude
- test_finance.py
- TestAstrocartography
- language.ts
- Sky
- house_systems.py
- kept.ts
- chinese_calendar.py
- traditionsMath.ts
- MuhurtaFind.tsx
- steps
- TestOAuth
- server/transits.py
- death_circumstances
- chart_routes.py
- TestTier8GapAudits
- to_birth_data
- dasas.py
- JChart
- yoga_engine/__init__.py
- TestTier6GapFixes
- build_world_map.py
- Festivals
- civil_day_panchanga
- mundaneMath.test.ts
- mundaneMath.ts
- place
- TestTier7Engines
- ref_node_assert
- test_mundane_data.py
- _forward_from
- test_astrocartography.py
- put_chart
- PyResult
- kalachakra_dasa
- mundane_finance.py
- longitude_sums.py
- TestVimshottari
- host.sh
- pinda_transits
- test_muhurta.py
- MatchingDasas.tsx
- file_routes.py
- Places
- karakas.py
- Jamakkol.tsx
- Research
- jamakkol
- bhava_chart_sign
- calc
- .sees
- TestJplKernel
- deltat.py
- _bisect
- BirthIn
- rodden.py
- TestWorkflows
- parse_jhd
- main
- Detail
- crossings
- core-logic
- _gzipped
- compute_chara_dasa
- Filters
- _star_planet
- _crossing
- ecliptic_rise_set
- dasa_routes.py
- yearOf
- traditions
- refresh.sh
- traditions
- shift_dasa_timeline
- special_point
- jpl-kernel
- jpl-kernel
- server/chakras.py

## God Nodes (most connected - your core abstractions)
1. `useChart` - 198 edges
2. `norm360()` - 166 edges
3. `useKept()` - 111 edges
4. `Loaded()` - 98 edges
5. `to_jsonable()` - 66 edges
6. `supOrd()` - 66 edges
7. `JChart` - 65 edges
8. `ChartReq` - 61 edges
9. `_raw()` - 61 edges
10. `_key()` - 58 edges

## Surprising Connections (you probably didn't know these)
- `at()` --calls--> `bhavas_at()`  [INFERRED]
  core_logic/astrocartography.py → server/astrocarto.py
- `edge()` --calls--> `inside()`  [INFERRED]
  server/strengths.py → core_logic/tests/test_astrocartography.py
- `aspect_evaluation()` --indirect_call--> `label()`  [INFERRED]
  server/tables.py → core_logic/longitude_sums.py
- `edge()` --indirect_call--> `inside()`  [INFERRED]
  server/transits.py → core_logic/tests/test_astrocartography.py
- `hidden()` --calls--> `wrap()`  [INFERRED]
  core_logic/time_search.py → server/tests/test_astrocarto.py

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

## Communities (181 total, 23 thin omitted)

### Community 0 - "factors.py"
Cohesion: 0.08
Nodes (43): _apart(), mars(), relation(), _house(), _sign(), _sign_dignity(), ab(), alone() (+35 more)

### Community 1 - "norm360"
Cohesion: 0.04
Nodes (46): compute_all_graha_arudhas(), compute_arudha_pada(), compute_graha_arudha(), compute_22nd_drekkana(), compute_64th_navamsha(), compute_all_malicious_divisions(), compute_drekkana(), detect_marana_karaka_sthana() (+38 more)

### Community 3 - "service.py"
Cohesion: 0.08
Nodes (62): to_jsonable(), amsa(), ashtakavarga(), aspect_table(), astrocartography(), bars(), basics(), best_dasa() (+54 more)

### Community 4 - "Strengths.tsx"
Cohesion: 0.04
Nodes (98): DasaPeriod, PindaTransits, TransitVisit, YogaBasis, YogaListRow, YogaRow, pageScale(), Meter() (+90 more)

### Community 5 - "useChart"
Cohesion: 0.05
Nodes (98): AheadEvent, api, CalendarRow, CorrelationRow, DomainAhead, LoreNote, timeLeft(), castName() (+90 more)

### Community 6 - "Longevity.tsx"
Cohesion: 0.11
Nodes (38): ageAt(), ages(), at(), AvYears(), band(), bandOfYears(), BANDS, Body() (+30 more)

### Community 7 - "rasi.py"
Cohesion: 0.06
Nodes (32): chara_knrao_dasa(), chara_parasara_dasa(), chara_rangacharya_dasa(), _co_lord(), _direction(), drig_dasa(), _from_lord_of_stronger(), sub() (+24 more)

### Community 8 - "windows.py"
Cohesion: 0.07
Nodes (20): _bhavas(), _bodies(), house_type(), houses(), kp(), mars_bhavas(), _dignity(), graha_insights() (+12 more)

### Community 9 - "typing"
Cohesion: 0.05
Nodes (31): get_natural_relationship(), compute_ancillary_kootas(), compute_dashakoota(), compare_charts(), side(), _place_class(), _who(), compute_bhakoota_kuta() (+23 more)

### Community 10 - "Calculations.tsx"
Cohesion: 0.08
Nodes (77): ABBR, Angle(), Antardasa(), Aprakasha(), arcGap(), Argala(), Arudha(), at() (+69 more)

### Community 11 - "Natal"
Cohesion: 0.12
Nodes (6): amsayu(), _hurt(), Natal, _reductions(), _short_kendra(), spans()

### Community 12 - "tajika.py"
Cohesion: 0.06
Nodes (21): compute_all_50_sahams(), compute_single_saham(), resolve_body_coord(), saham_coverage(), saham_longitude(), saham_longitudes(), check_ithasala_ishrafa_yoga(), check_tajika_aspect() (+13 more)

### Community 13 - "core_logic/chakras.py"
Cohesion: 0.07
Nodes (17): compute_chandra_kalanal_chakra(), compute_kalachakra_directional_wheel(), compute_kota_chakra_structure(), compute_kurma_chakra(), compute_lagna_navatara_and_special_nakshatras(), compute_sarvatobhadra_vedhas(), compute_shoola_chakra(), compute_sudarshana_chakra() (+9 more)

### Community 14 - "shadbala/__init__.py"
Cohesion: 0.05
Nodes (23): graha_avasthas(), _jh_owns(), evaluate_kuja_dosha(), by_sign(), is_combust(), get_graha_dignity(), compute_bhava_bala(), generate_bhava_bala_ascii_graph() (+15 more)

### Community 15 - "App.tsx"
Cohesion: 0.05
Nodes (85): About(), BestDasa, Chakras, ChartFormat, onSettings(), App(), Astrocartography, BACK_FROM_SOCIAL (+77 more)

### Community 16 - "time_search.py"
Cohesion: 0.11
Nodes (19): body_longitude(), cusps_by_reference(), event_period(), fortnight(), half_cycle_period(), longitude_event(), lunar_day(), lunar_month() (+11 more)

### Community 17 - "SouthGrid.tsx"
Cohesion: 0.10
Nodes (53): ChartPanel, bhavaOfBox(), bodyKind(), bodySizes, Box, columns(), degOf(), degText() (+45 more)

### Community 18 - "re"
Cohesion: 0.09
Nodes (27): asc_off(), born(), chart(), coord(), event(), facts(), fields(), main() (+19 more)

### Community 19 - "BirthDialog.tsx"
Cohesion: 0.13
Nodes (25): Home, Place, PlaceSearch(), BirthDialog(), blankFields(), Clock, clockFields(), CoordFmt (+17 more)

### Community 20 - "api.ts"
Cohesion: 0.03
Nodes (76): Ages, AmsaRow, AskResult, Astro, auth, authPost(), AvakahadaReading, BarPanel (+68 more)

### Community 21 - "calcMath.ts"
Cohesion: 0.07
Nodes (46): antardasas(), aprakasha(), arcYears(), ascendant(), charaKarakas(), clockHours(), d12Sign(), DEEP_EXALT (+38 more)

### Community 22 - "server/tables.py"
Cohesion: 0.06
Nodes (48): _points(), ChartSpec, relationships(), anga_grahas(), aspect_evaluation(), avasthas(), _avasthas(), avasthas_parashara() (+40 more)

### Community 23 - "key_info.py"
Cohesion: 0.07
Nodes (23): anga_graha(), aspect_evaluation_row(), aspected_stars(), brahma_rudra_maheswara(), drekkana_labels(), latta_star(), _lord28(), lords_of_sign() (+15 more)

### Community 24 - "MatchingKutas.tsx"
Cohesion: 0.13
Nodes (24): MatchDetail, graveDoshas(), kujaOwn(), kutaTone(), Score(), Shortlist(), upFirst(), ASHTA_ABOUT (+16 more)

### Community 25 - "avasthas.py"
Cohesion: 0.06
Nodes (25): compute_baalaadi_avastha(), compute_comprehensive_planetary_avasthas(), compute_deeptaadi_avastha(), compute_jagrataadi_avastha(), compute_lajjitadi_avastha(), compare_vimshottari_seeds(), compute_whole_sign_houses(), compute_all_special_lagnas_and_upagrahas() (+17 more)

### Community 26 - "dashas.py"
Cohesion: 0.14
Nodes (12): compute_narayana_dasa_timeline(), compute_narayana_dasa_years(), compute_narayana_sign_order(), compute_vimshottari_balance(), compute_vimshottari_tree(), node(), compute_yogini_dasa(), get_active_vimshottari_subperiod() (+4 more)

### Community 27 - "math"
Cohesion: 0.11
Nodes (19): _angdist(), _ascension(), _asin(), ayanamsa(), chart(), _day_arc(), _equation_of_time(), _horizon_point() (+11 more)

### Community 28 - "finance.py"
Cohesion: 0.07
Nodes (32): _bar_ends(), blocks_events(), ccxt_ohlc(), check_span(), _conjunctions(), _eclipses(), events(), _events() (+24 more)

### Community 29 - "chart"
Cohesion: 0.06
Nodes (8): chart(), row(), TestMarakas, TestPlacement, TestReductions, TestRules, TestThreePairs, TestYears

### Community 30 - "app/__init__.py"
Cohesion: 0.08
Nodes (40): AheadReq, AskReq, astrocartography(), AstroReq, chart_ask(), DomainReq, festival_calendars(), festivals() (+32 more)

### Community 31 - "jpl_kernel/src/lib.rs"
Cohesion: 0.08
Nodes (17): AU_KM, C, frames(), GMB, J2000, KERNEL, M3, MEAN_NODE_DIST (+9 more)

### Community 32 - "panchanga.py"
Cohesion: 0.08
Nodes (18): evaluate_maraka_grahas(), find_laghu_parasari_raja_yogas(), get_houses_owned_by_planet(), compute_bhava_tithis(), compute_durmuhurta_timings(), compute_full_panchanga(), compute_gowri_panchangam(), compute_karana() (+10 more)

### Community 33 - "test_advanced_calculations.py"
Cohesion: 0.04
Nodes (37): compute_angular_separation_return(), separation(), compute_bhrigu_pada_progression(), compute_choghadiya_muhurta(), compute_kalachakra_progression(), compute_planetary_return(), compute_prashna_sphutas(), compute_secondary_progression() (+29 more)

### Community 34 - "store.ts"
Cohesion: 0.10
Nodes (29): Birth, DasaEvent, Meta, Recast, BarOrder, SaveTo, Item, BAR_HIDDEN (+21 more)

### Community 35 - "Matching.tsx"
Cohesion: 0.15
Nodes (24): chartName(), MatchPart, Matching(), sameSide(), FactorTable(), toneWord(), PartnerActions(), PartnerBrief() (+16 more)

### Community 36 - "modes.py"
Cohesion: 0.06
Nodes (28): add_months(), angular_return(), _at(), _body(), _chart(), _eclipse(), entry_chart(), lifecycle() (+20 more)

### Community 37 - "Chakras.tsx"
Cohesion: 0.04
Nodes (106): ChakraOptions, SpecialPoint, WheelSlot, ABBR27, ABBR28, ASPECT, BASE_POINTS, BENEFICS (+98 more)

### Community 38 - "varga_charts.py"
Cohesion: 0.16
Nodes (30): _cn_le(), custom_varga(), d10(), d108(), d11(), d12(), d144(), d16() (+22 more)

### Community 39 - "Remedies.tsx"
Cohesion: 0.07
Nodes (60): RemediesChartFlags, RemedyBphsEntry, RemedyVaishnavaTopic, CHAPTERS, FACTS, Graha(), Level, LEVELS (+52 more)

### Community 40 - "Muhurta.tsx"
Cohesion: 0.09
Nodes (37): FestivalCalendar, Festivals, LunarSystem, MuhurtaDay, calLabel(), calTip(), DayView(), iso() (+29 more)

### Community 41 - "Lore.tsx"
Cohesion: 0.06
Nodes (74): BhavaLore, BhavaReading, GrahaLore, JivaAjiva, LoreFacts, LoreLink, LoreQuote, LoreSide (+66 more)

### Community 42 - "dasa_systems/__init__.py"
Cohesion: 0.13
Nodes (17): _by_lord(), _conditional(), _cycle(), dasa_seed(), _elongation(), _forward_subs(), group_dasa(), karana_chaturaseeti_dasa() (+9 more)

### Community 43 - "traditions/src/lib.rs"
Cohesion: 0.04
Nodes (4): ALL_ASPECTS, CLASSICAL, HOUSES, month_stem()

### Community 44 - "places.py"
Cohesion: 0.14
Nodes (12): list_countries(), list_states(), search_places(), _connect(), countries(), _db_path(), _elevation_sql(), _place_dict() (+4 more)

### Community 45 - "strengths.py"
Cohesion: 0.12
Nodes (15): ashtakavarga_tables(), _ekadhipatya_pair(), prastara_tables(), ashtakavarga_of(), ashtakavarga_view(), bar_group(), bars_of(), cusp_bala_of() (+7 more)

### Community 46 - "workflows.py"
Cohesion: 0.10
Nodes (17): angular_return(), ardra_pravesha(), chart_at_jd(), dasa_transit_correlation(), entry_chart(), find_transit(), lagna_sign_change(), lifecycle_moment() (+9 more)

### Community 47 - "astrocartography.py"
Cohesion: 0.15
Nodes (11): armc_curves(), band_areas(), bands(), ecliptic_poles(), _equatorial(), frame(), Frame, lagna_curve() (+3 more)

### Community 48 - "sign_strength.py"
Cohesion: 0.06
Nodes (20): _aspect_score(), dasa_sign_lord(), _deg(), direction_override(), graha_arudha(), longitude_bhava_arudhas(), owns_sign(), planets_in_sign() (+12 more)

### Community 49 - "useChart"
Cohesion: 0.05
Nodes (111): AccountPanel(), BUILT_IN, shrink(), themeNow(), AspectTable, Choice, currentSettings(), SavedTheme (+103 more)

### Community 50 - "components.py"
Cohesion: 0.05
Nodes (24): compute_all_planetary_friendships(), compute_aspect_details(), compute_panchadha_maitri(), compute_parasara_drik_virupas(), compute_rasi_drishti(), compute_tatkalika_relationship(), evaluate_planetary_sambandha(), compute_ayana_bala() (+16 more)

### Community 51 - "_Yogas"
Cohesion: 0.18
Nodes (3): owns(), rasi_drishti(), _Yogas

### Community 52 - "muhurta.py"
Cohesion: 0.09
Nodes (21): rows(), _at(), chandra_house(), _combust(), day(), events(), find(), intersect() (+13 more)

### Community 53 - "MatchingCompare.tsx"
Cohesion: 0.06
Nodes (63): MatchCompare, MatchKuja, MatchSide, arudha(), gocara, house(), natural, temporary() (+55 more)

### Community 54 - "login"
Cohesion: 0.18
Nodes (8): _account(), check_password(), _client(), _guard(), login(), _own_password(), SignIn, _theme_now()

### Community 55 - "Traditions.tsx"
Cohesion: 0.09
Nodes (51): TraditionExtra, TraditionPart, labels(), shown(), ABBR, BA_ZHAI, bodyLabel(), Box() (+43 more)

### Community 56 - "parse_jhd_file"
Cohesion: 0.13
Nodes (7): decode_hm(), encode_hm(), parse_jhd_file(), parse_jhd_string(), serialize_to_jhd(), TestHouseSystemsAgainstSwe, TestJhdIo

### Community 57 - "longevity.py"
Cohesion: 0.14
Nodes (32): _ad_item(), _age(), _amsa_table(), _arc_table(), ashtakavarga_section(), _body(), _chip(), _date() (+24 more)

### Community 58 - "report.py"
Cohesion: 0.28
Nodes (12): _av(), basic(), chart_box(), complete(), dasa_block(), header(), kalachakra_title(), _lon() (+4 more)

### Community 59 - "mundane_ncei.py"
Cohesion: 0.31
Nodes (7): build(), country_table(), fetch(), iso_codes(), main(), moment(), place()

### Community 60 - "test_pending_options.py"
Cohesion: 0.13
Nodes (11): kp_period_date(), AmsaBala, vaiseshikamsa_counts(), bhava_arudhas(), _amsa(), TestAvasthaCompound, TestEventYearDefinition, TestKpPeriodDate (+3 more)

### Community 61 - "Astrocartography.tsx"
Cohesion: 0.08
Nodes (43): AstroBand, AstroLine, AREAS, Astrocartography(), Bands(), bandSpots(), cityMarks(), COPIES (+35 more)

### Community 62 - "json"
Cohesion: 0.17
Nodes (20): available(), chinese(), compute(), _date(), _declination(), _house_of(), iching(), lalkitab() (+12 more)

### Community 63 - "App.tsx"
Cohesion: 0.07
Nodes (48): CHART_FILES, CloudChart, FeedbackAccount, FeedbackItem, FeedbackStatus, RoddenChart, SharedChart, Access (+40 more)

### Community 64 - "sign"
Cohesion: 0.18
Nodes (7): chart(), result(), row(), sign(), TestConditions, TestSelection, TestStrength

### Community 65 - "periods"
Cohesion: 0.11
Nodes (12): _ak_graha_years(), ak_kendradi_graha_dasa(), buddhi_gati_dasa(), _count_to(), _graha_order(), karakas(), moola_dasa(), _moola_years() (+4 more)

### Community 66 - "ChartReq"
Cohesion: 0.13
Nodes (33): ChartReq, _found(), longevity(), AngularReq, CalendarReq, change_timezone(), CorrelationReq, LifecycleReq (+25 more)

### Community 67 - "TestAuth"
Cohesion: 0.09
Nodes (3): hash_password(), reset_password(), TestAuth

### Community 68 - "view_routes.py"
Cohesion: 0.10
Nodes (40): export_jhd(), ExportReq, sahams(), amsa(), AmsaReq, ashtakavarga(), AshtakavargaReq, aspect_table() (+32 more)

### Community 69 - "server/__init__.py"
Cohesion: 0.09
Nodes (8): BodyLimit, ephemeris_unavailable(), healthz(), host_ok(), signed_in_only(), swiss_ephemeris_error(), client(), TestSecurity

### Community 70 - "mundane_data.py"
Cohesion: 0.05
Nodes (24): mundane_summary(), birth_of(), dataset(), dropped(), _eclipses(), _event_factors(), _factors(), _file() (+16 more)

### Community 71 - "Predictions.tsx"
Cohesion: 0.13
Nodes (27): Answer, Answers, answerText(), chartKey(), COUNTS, EMPTY, EVENT_KINDS, Facts (+19 more)

### Community 72 - "Mundane.tsx"
Cohesion: 0.10
Nodes (21): ABOUT, cap(), Card(), COLS, DATE, facts(), fmtYear(), KIND (+13 more)

### Community 73 - "_tables"
Cohesion: 0.11
Nodes (16): _tables(), _aspects(), _clock(), _dp_line(), _entries(), _ephemeris(), laghu_parasari(), monthly_text() (+8 more)

### Community 74 - "_db"
Cohesion: 0.12
Nodes (25): colors(), _db(), delete_account(), delete_chart(), delete_feedback(), delete_shared(), find_users(), get_chart() (+17 more)

### Community 75 - "Timeline.tsx"
Cohesion: 0.14
Nodes (27): SkyPlace, TimelineYear, TimeSpan, ab(), ABBR, Conjunctions(), date(), dms() (+19 more)

### Community 76 - "ref_react"
Cohesion: 0.15
Nodes (17): CREDITS, Emblem(), Account, backdropClose(), ART, Login(), SOCIAL, Tab (+9 more)

### Community 77 - "translate.ts"
Cohesion: 0.07
Nodes (46): GRAMMAR, loaded, PAKSHA, SIGN_ABBR, SIGN_KEYS, wordsFor(), CHART_LABELS, KEYS (+38 more)

### Community 78 - "ayurdaya.py"
Cohesion: 0.08
Nodes (14): _arc_span(), arc_years(), ashtakavarga_years(), class_of_years(), _degrees(), _lagna_cut(), lagna_years(), maraka_stars() (+6 more)

### Community 79 - "auth.py"
Cohesion: 0.09
Nodes (23): AccountIn, _back(), _check_names(), _check_terms(), _creds(), _digest(), _fetch(), _first_name_username() (+15 more)

### Community 80 - "core_logic/transits.py"
Cohesion: 0.11
Nodes (13): check_sade_sati(), compute_anga_graha_transits(), compute_latta_afflictions(), compute_murthi_nirnaya(), evaluate_gochara_transit(), _fold(), gochara_row(), gochara_vedha() (+5 more)

### Community 81 - "events.py"
Cohesion: 0.09
Nodes (14): _builder_key(), event_dasa(), event_year_definition(), event_years(), fitted_to_span(), locate_event(), nakshatra_progression_arc(), sub_periods() (+6 more)

### Community 82 - "build_places_db.py"
Cohesion: 0.29
Nodes (11): build_fts(), download(), ensure(), iter_dump(), load_admin1(), load_countries(), load_places(), log() (+3 more)

### Community 83 - "muhurtaMath.ts"
Cohesion: 0.10
Nodes (35): AVOID_BAND, bandsOf(), Dial(), GOOD_BAND, Hit, Pick, PLANET, PopInfo (+27 more)

### Community 84 - "zones.ts"
Cohesion: 0.21
Nodes (18): place(), ZoneInput(), ZONE_COUNTRY, browserZone(), countryOf(), guessZone(), HALF_HOURS, offsetOf() (+10 more)

### Community 85 - "basics.py"
Cohesion: 0.09
Nodes (19): amsa_rulers(), basics(), body_group(), core_info(), _dms(), extra_points(), _hms(), _hms12() (+11 more)

### Community 86 - "BaseModel"
Cohesion: 0.11
Nodes (15): AvatarIn, change_password(), DeleteIn, FactsIn, FeedbackIn, FeedbackStatusIn, Home, HomeIn (+7 more)

### Community 87 - "Finance.tsx"
Cohesion: 0.05
Nodes (81): FinanceBar, FinanceEvent, FinanceEventKind, FinanceOhlc, FinanceSuggest, aspectSide(), aspectW(), bandColor() (+73 more)

### Community 88 - "MatchingRank.tsx"
Cohesion: 0.22
Nodes (15): MatchMatrix, Bitmap, copyBitmap(), CSS_VARS, downloadBlob(), inline(), sharePng(), toClipboard() (+7 more)

### Community 89 - "_dasa_any"
Cohesion: 0.12
Nodes (13): fit_dasa(), dasa(), _dasa(), _dasa_any(), dasa_transit(), entry_chart(), _event_dasa(), locate_event() (+5 more)

### Community 90 - "ashtakavarga.py"
Cohesion: 0.13
Nodes (10): compute_ashtakavarga_ayurdaya(), compute_bav_and_sav(), compute_bhava_driven_sav(), compute_eight_contributor_sav(), compute_prastara_ashtakavarga(), compute_shodhya_pinda(), compute_shodhya_pinda_sensitive_points(), ekadhipatya_sodhana() (+2 more)

### Community 91 - "lore.py"
Cohesion: 0.06
Nodes (21): lore_bhava(), lore_graha(), lore_nakshatra(), lore_rashi(), bhava(), bhava_reading(), _dignities(), graha() (+13 more)

### Community 92 - "core_logic/jamakkol.py"
Cohesion: 0.09
Nodes (9): aarudam(), jama_grahas(), jamam(), kalam_points(), kavippu(), points(), udayam(), veethi() (+1 more)

### Community 93 - "kp_astrology.py"
Cohesion: 0.16
Nodes (8): _build_249_sub_table(), compute_cuspal_sub_lords(), compute_kp_significators(), get_kp_ruling_planets(), get_kp_sub_levels(), get_kp_sub_lords(), resolve_kp_horary_number(), TestKpLevels

### Community 94 - "charts.py"
Cohesion: 0.08
Nodes (28): argala_signs(), _arudhas(), bodies(), _boxed(), _check(), _duration(), highlight(), marana() (+20 more)

### Community 95 - "remedies.py"
Cohesion: 0.15
Nodes (11): calculations_topics(), remedies_topics(), _abhukta_mula(), calculation_topics(), chart_flags(), _jyeshtha_gandanta(), _load(), _moon_gandanta() (+3 more)

### Community 96 - "house_systems.py"
Cohesion: 0.12
Nodes (9): bhava_spans(), compute_dinamana_ratrimana(), compute_equal_houses(), compute_ishta_kala(), compute_trikuta_sandhyas(), astrocartography(), _bhavas(), bhavas_at() (+1 more)

### Community 97 - "festivals.py"
Cohesion: 0.16
Nodes (9): calendars(), criteria(), data(), _month_name(), _sign(), _solar_name(), tithi_text(), view() (+1 more)

### Community 98 - "Intro.tsx"
Cohesion: 0.19
Nodes (18): around(), circle(), design(), petal(), polar(), Pt, quad(), R (+10 more)

### Community 99 - "Panels.tsx"
Cohesion: 0.04
Nodes (100): AvView, ChartSpec, GrahaInsight, nowMoment(), Strengths, Table, lordsOf(), tr() (+92 more)

### Community 101 - "varga_longitude"
Cohesion: 0.12
Nodes (10): longitude_correlation(), amsa_ruler(), d150(), d30_unequal_longitude(), _nadi_index(), _reversing(), sub_varga(), varga_longitude() (+2 more)

### Community 102 - "test_finance.py"
Cohesion: 0.21
Nodes (5): FinanceApi, FinanceEvents, mercury(), ms(), post()

### Community 103 - "TestAstrocartography"
Cohesion: 0.22
Nodes (5): house_with(), lon_at(), post(), TestAstrocartography, wrap()

### Community 104 - "language.ts"
Cohesion: 0.19
Nodes (16): attr(), ATTRS, back, cache, listen(), listeners, observer, ordinals() (+8 more)

### Community 105 - "Sky"
Cohesion: 0.15
Nodes (6): _calendar(), _days(), _eclipses(), _entry(), _parana(), Sky

### Community 106 - "house_systems.py"
Cohesion: 0.15
Nodes (12): _armc_from_mc(), _asc1(), _asc_from_armc(), _check_latitude(), compute_campanus_houses(), compute_house_cusps(), compute_koch_houses(), compute_placidus_houses() (+4 more)

### Community 107 - "kept.ts"
Cohesion: 0.18
Nodes (12): chain, Changes, flush(), leave(), pending, pull(), send(), watch() (+4 more)

### Community 108 - "chinese_calendar.py"
Cohesion: 0.19
Nodes (6): _day(), _end(), lunar_date(), new_moon_by(), next_new_moon(), TestChineseCalendar

### Community 109 - "traditionsMath.ts"
Cohesion: 0.11
Nodes (22): AZTEC_SIGNS, BRANCH_ANIMALS, BRANCH_HANZI, BRANCHES, branchIndex(), FLIGHT, flyStars(), LO_SHU (+14 more)

### Community 110 - "MuhurtaFind.tsx"
Cohesion: 0.11
Nodes (39): Festival, FestivalDate, FestivalDay, FestivalTime, MuhurtaEvent, MuhurtaFind, MuhurtaJudged, MuhurtaWindow (+31 more)

### Community 111 - "steps"
Cohesion: 0.13
Nodes (14): jobs, unittest, python, name, name, run, uses, with (+6 more)

### Community 113 - "server/transits.py"
Cohesion: 0.06
Nodes (38): in_gandanta(), _iso(), samvatsaras(), year(), at(), combust(), refine(), spans() (+30 more)

### Community 114 - "death_circumstances"
Cohesion: 0.16
Nodes (5): _clean(), death_circumstances(), _lagna_lord_with(), marakas(), placement()

### Community 115 - "chart_routes.py"
Cohesion: 0.16
Nodes (12): basics(), BhavaReadingReq, chart(), graha_insights(), GrahaInsightsReq, houses(), HousesReq, kp() (+4 more)

### Community 117 - "to_birth_data"
Cohesion: 0.24
Nodes (3): to_birth_data(), diff(), TestEphemerisOracle

### Community 118 - "dasas.py"
Cohesion: 0.20
Nodes (6): dasa_list(), Dasa, level(), listing(), options(), _options()

### Community 119 - "JChart"
Cohesion: 0.17
Nodes (7): best_dasa(), _conditions(), _dignity(), _house(), _lord(), _strength(), JChart

### Community 122 - "build_world_map.py"
Cohesion: 0.39
Nodes (6): area(), load(), main(), parts(), path(), simplify()

### Community 123 - "Festivals"
Cohesion: 0.27
Nodes (3): dates(), Festivals, items()

### Community 124 - "civil_day_panchanga"
Cohesion: 0.18
Nodes (5): civil_day_panchanga(), part(), _ends(), yogini_mrityu(), place()

### Community 125 - "mundaneMath.test.ts"
Cohesion: 0.14
Nodes (14): categories(), categoryOf(), chiSquareP(), compare(), FactorRow, NO_FILTER, normalCdf(), bce (+6 more)

### Community 126 - "mundaneMath.ts"
Cohesion: 0.11
Nodes (18): Col, Cell, Confidence, DatasetName, DATASETS, Factor, Filter, GRAHAS (+10 more)

### Community 127 - "place"
Cohesion: 0.31
Nodes (18): aberrate(), add(), at(), cross(), deflect(), dot(), from_ecliptic(), moon() (+10 more)

### Community 129 - "ref_node_assert"
Cohesion: 0.27
Nodes (4): def, plan, nameAnka(), SYLLABLES

### Community 130 - "test_mundane_data.py"
Cohesion: 0.08
Nodes (11): Patterns, Records, home(), listings(), reference(), yahoo_day(), iso_day(), norm_ticker() (+3 more)

### Community 131 - "_forward_from"
Cohesion: 0.15
Nodes (8): sudarsana_chakra_dasa(), brahma_dasa(), brahma_planet(), chakra_dasa(), _forward_from(), navamsa_dasa(), shoola_dasa(), start()

### Community 132 - "test_astrocartography.py"
Cohesion: 0.21
Nodes (5): inside(), lon_at(), off(), TestAstrocartography, edge()

### Community 133 - "put_chart"
Cohesion: 0.14
Nodes (8): ChartIn, _check_room(), _keep_category(), put_chart(), rename_chart(), RenameIn, share_chart(), ShareIn

### Community 134 - "PyResult"
Cohesion: 0.21
Nodes (14): chinese(), extra_bodies(), houses(), iching(), input(), lalkitab(), norm(), num() (+6 more)

### Community 135 - "kalachakra_dasa"
Cohesion: 0.11
Nodes (10): _md(), periods(), karaka_dasa(), kalachakra_dasa(), kalachakra_pada(), kalachakra_row(), kalachakra_rule(), _kc_table_row() (+2 more)

### Community 136 - "mundane_finance.py"
Cohesion: 0.07
Nodes (34): big_companies(), build(), trusted(), cached(), calibrate(), _cap(), _clean(), companyish() (+26 more)

### Community 137 - "longitude_sums.py"
Cohesion: 0.25
Nodes (3): label(), part_in_division(), rows()

### Community 139 - "host.sh"
Cohesion: 0.52
Nodes (5): admin(), alive(), halt(), keep(), host.sh script

### Community 140 - "pinda_transits"
Cohesion: 0.23
Nodes (9): _motion(), pinda_transits(), dasa_at(), local(), text(), visit(), _samples(), _visits() (+1 more)

### Community 141 - "test_muhurta.py"
Cohesion: 0.11
Nodes (6): Bala, day(), Eras, find(), FindMuhurta, MuhurtaDay

### Community 142 - "MatchingDasas.tsx"
Cohesion: 0.26
Nodes (12): formatDuration(), units(), DasaList(), day(), graha(), GRAHAS, Level(), MatchDasaLists() (+4 more)

### Community 143 - "file_routes.py"
Cohesion: 0.04
Nodes (15): TestPointNames, sample(), samples(), sky(), _add(), _ch(), config(), _degrees() (+7 more)

### Community 144 - "Places"
Cohesion: 0.13
Nodes (10): aliases(), founding(), match(), moment_of_listing(), norm_name(), Places, rodden_listing(), rodden_of() (+2 more)

### Community 145 - "karakas.py"
Cohesion: 0.18
Nodes (4): chara_karaka_slots(), compute_chara_karakas(), is_combust_by_orbs(), planetary_war()

### Community 146 - "Jamakkol.tsx"
Cohesion: 0.15
Nodes (21): Basics, Jamakkol, JamakkolPoint, Moment, Inspector(), formatLon(), SIGNS, at() (+13 more)

### Community 147 - "Research"
Cohesion: 0.27
Nodes (10): cellText(), colActive(), ColMenu(), Database(), DataTable(), needs(), Overview(), Research() (+2 more)

### Community 148 - "jamakkol"
Cohesion: 0.29
Nodes (4): chart_ask(), jamakkol(), panel(), _with_houses()

### Community 150 - "calc"
Cohesion: 0.32
Nodes (5): calc(), jpl_kernel(), kernel(), load(), naif()

### Community 152 - "TestJplKernel"
Cohesion: 0.12
Nodes (4): arcsec(), TestJplKernel, TestSwissIsTheDefault, TestSwissOnDE442

### Community 153 - "deltat.py"
Cohesion: 0.22
Nodes (3): deltat_se202(), _tidal(), TestDeltaT

### Community 156 - "BirthIn"
Cohesion: 0.13
Nodes (11): AdjustIn, angular_return(), BirthIn, calendar(), chakras(), correlation(), EventIn, _mode() (+3 more)

### Community 157 - "rodden.py"
Cohesion: 0.14
Nodes (7): rodden_chart(), chart(), facts(), listing(), _query(), with_death(), Rodden

### Community 159 - "parse_jhd"
Cohesion: 0.09
Nodes (14): JhdReq, ini_export(), ini_parse(), IniExportReq, IniReq, mundane_patterns(), parse_jhd(), PatternsReq (+6 more)

### Community 161 - "Detail"
Cohesion: 0.33
Nodes (9): Badge(), Detail(), fmtTime(), shortName(), useAdd(), useOpen(), foundingOf(), titleOf() (+1 more)

### Community 162 - "crossings"
Cohesion: 0.32
Nodes (5): crossings(), at(), edge(), arc_contains(), house_of()

### Community 165 - "_gzipped"
Cohesion: 0.32
Nodes (3): _gzipped(), mundane_dataset(), rodden_charts()

### Community 166 - "compute_chara_dasa"
Cohesion: 0.43
Nodes (3): chara_sign_years(), compute_chara_dasa(), TestBphsDashas

### Community 167 - "Filters"
Cohesion: 0.38
Nodes (7): byKind(), Filters(), MultiPick(), applyFilter(), countBy(), indicesOf(), kindOf()

### Community 168 - "_star_planet"
Cohesion: 0.33
Nodes (3): _fold(), _sighra_like(), _star_planet()

### Community 169 - "_crossing"
Cohesion: 0.33
Nodes (3): _crossing(), hidden(), part_entries()

### Community 170 - "ecliptic_rise_set"
Cohesion: 0.33
Nodes (3): ecliptic_rise_set(), semi_diameter(), special_lagna()

### Community 171 - "dasa_routes.py"
Cohesion: 0.30
Nodes (10): best_dasa(), dasa(), dasa_transit(), DasaReq, entry_chart(), locate_event(), LocateReq, _on_dasa() (+2 more)

### Community 172 - "yearOf"
Cohesion: 0.40
Nodes (5): fmtDate(), useRecords(), when(), yearBins(), yearOf()

### Community 203 - "server/chakras.py"
Cohesion: 0.11
Nodes (9): eras(), lunar_month(), avakahada(), _base_star(), _bodies(), ghataka_day(), _natal_point(), special_point() (+1 more)

## Knowledge Gaps
- **6 isolated node(s):** `jpl-kernel`, `jpl-kernel`, `traditions`, `traditions`, `core-logic` (+1 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 1966 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **23 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `norm360()` connect `norm360` to `factors.py`, `rasi.py`, `typing`, `tajika.py`, `core_logic/chakras.py`, `shadbala/__init__.py`, `file_routes.py`, `avasthas.py`, `dashas.py`, `math`, `panchanga.py`, `test_advanced_calculations.py`, `_star_planet`, `dasa_systems/__init__.py`, `workflows.py`, `components.py`, `core_logic/transits.py`, `kp_astrology.py`, `house_systems.py`, `house_systems.py`, `to_birth_data`?**
  _High betweenness centrality (0.017) - this node is a cross-community bridge._
- **Are the 78 inferred relationships involving `norm360()` (e.g. with `compute_aspect_details()` and `compute_parasara_drik_virupas()`) actually correct?**
  _`norm360()` has 78 INFERRED edges - model-reasoned connections that need verification._
- **What connects `jpl-kernel`, `jpl-kernel`, `traditions` to the rest of the system?**
  _6 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `factors.py` be split into smaller, more focused modules?**
  _Cohesion score 0.0762739370334307 - nodes in this community are weakly interconnected._
- **Why does `useChart` connect `useChart` to `Strengths.tsx`, `useChart`, `Longevity.tsx`, `Calculations.tsx`, `App.tsx`, `SouthGrid.tsx`, `Jamakkol.tsx`, `BirthDialog.tsx`, `api.ts`, `Research`, `MatchingKutas.tsx`, `Detail`, `store.ts`, `Matching.tsx`, `Chakras.tsx`, `Remedies.tsx`, `Muhurta.tsx`, `Lore.tsx`, `MatchingCompare.tsx`, `Traditions.tsx`, `Astrocartography.tsx`, `App.tsx`, `Predictions.tsx`, `Mundane.tsx`, `Timeline.tsx`, `Finance.tsx`, `MatchingRank.tsx`, `Panels.tsx`, `language.ts`, `MuhurtaFind.tsx`?**
  _High betweenness centrality (0.011) - this node is a cross-community bridge._
- **Should `norm360` be split into smaller, more focused modules?**
  _Cohesion score 0.039866555462885735 - nodes in this community are weakly interconnected._
- **Why does `_Yogas` connect `_Yogas` to `yoga_engine/__init__.py`?**
  _High betweenness centrality (0.009) - this node is a cross-community bridge._