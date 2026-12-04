# engine/: the Rust engine

Every platform's calculations, and the `/api` the UI calls, in Rust ([PLATFORM_PLAN.md](../PLATFORM_PLAN.md) §3). The web
server imports it as a Python module; the desktop app links it in. Both answer the UI's requests with
`sudarshana::api::handle`, so a feature written here is on every platform at once.

| Crate | What it does |
|---|---|
| `sudarshana/` | The engine: the ported calculations (`ephemeris/`, `deltat.rs`, `settings.rs` ...) and the `/api` router (`api/`) |
| `python/` | `sudarshana_engine`, the web server's module: `handle()` for the router (`webos/server/engine.py`), and the `jpl_kernel` and `traditions` submodules core_logic calls |
| `swisseph/` | The Swiss Ephemeris 2.10.03, the version pyswisseph 2.10.3.2 bundles, compiled in from `csrc/` (unchanged), behind one lock |
| `jpl_kernel/` | Positions from NASA JPL's DE442 kernel (Settings > Ephemeris "XALEN") |
| `traditions/` | The Traditions tab's Western, Chinese and world traditions |

One workspace, one `Cargo.lock`, one version (`Cargo.toml`) for the web module and the desktop app. Release builds are
optimised, stripped and carry no source paths (§6).

```bash
cargo test --workspace --exclude sudarshana-engine    # the engine's own tests
webos/.venv/bin/pip install engine/python             # the web server's module (webos/start.sh does this when anything here changes)
```

Needs Rust ([rustup.rs](https://rustup.rs)) and a C compiler (Xcode's command line tools, or Visual Studio's on Windows).

## What the engine answers

| Route | Since |
|---|---|
| `GET /api/sky` | 2026-12-02 |
| `GET /api/settings/schema` | 2026-12-02 |
| `POST /api/jhd/parse`, `POST /api/jhd/export` (chart files, .jhd and .vs) | 2026-12-02 |
| `GET /api/samples`, `GET /api/samples/{name}` | 2026-12-02 |
| `POST /api/chart` (the chart itself: positions, houses, sunrise, special lagnas, upagrahas, sphutas) | 2026-12-02 |
| `POST /api/panel` (every chart pane: each view, division and chart kind, the bhava charts) | 2026-12-02 |
| `POST /api/key_info` (every point in any division) | 2026-12-02 |
| `POST /api/ashtakavarga` | 2026-12-02 |
| `GET /api/countries`, `GET /api/states`, `GET /api/places`, `POST /api/zone` (the birth form's place search and zones) | 2026-12-02 |
| `POST /api/timezone`, `POST /api/step` (moving a chart's clock) | 2026-12-02 |
| `POST /api/strengths`, `POST /api/bars` (shadbala, bhava bala, vimsopaka, vaiseshikamsa, the yogas, Tajaka's balas) | 2026-12-02 |
| `POST /api/aspect_table` | 2026-12-02 |
| `POST /api/yogas`, `GET /api/yogas/list` (the Yogas tab: any division or group, house placements by bhava) | 2026-12-02 |
| `POST /api/dasa/best` (which nakshatra dasa suits the chart) | 2026-12-02 |
| `POST /api/dasa/locate`, `/api/dasa/entry_chart`, `/api/dasa/transit_correlation`, `/api/dasa/sum_of_longitudes` (the dasa commands) | 2026-12-02 |
| `POST /api/modes/progression` (solar, nakshatra dasa, Sudarsana and Bhrigu progressions) | 2026-12-02 |
| `POST /api/longevity` (the Longevity tab: the three pairs, the spans, the marakas, Rudra and the Shoola dasas, the 8th bhava, the ashtakavarga, the yogas) | 2026-12-03 |
| `GET /api/dasas`, `POST /api/dasa` (the 49 dasas, every level, each year definition and option; a derived chart's dasa fitted to its span, a Tajaka chart's seeds; a natal dasa kept once built, 128 of them as the Python's `_dasa` keeps them, for the Dasas tab's levels, Matching, Longevity and the pinda transits: `natal_dasa`) | 2026-12-02 |
| `POST /api/timeline` (the Calendar tab's year: signs, retrogressions, gandanta, combustion, conjunctions, eclipses, samvatsaras) | 2026-12-03 |
| `GET /api/muhurta/events`, `POST /api/muhurta/day`, `POST /api/muhurta/find` (the Muhurta tab: a day's panchang and muhurtas, the month's search for an event) | 2026-12-03 |
| `POST /api/panchanga`, `POST /api/panchanga/text` (the Panchanga tab and its Copy menu: the monthly panchanga, the DP format, the ephemeris at 5:30 am, the movements) | 2026-12-03 |
| `GET /api/festivals/calendars`, `POST /api/festivals` (every regional calendar's observances of a year at a place; the year kept for the next calendar, as the Python keeps it) | 2026-12-03 |
| `POST /api/modes/mundane`, `/angular_return`, `/special_search`, `/transit`, `/prasna`, `/nisheka`, `/lifecycle`, `/tajaka`, `/tithi_pravesha` (and `/months`), `/pravesha`, `GET /api/sahams`, `POST /api/chart/move_lagna` (every mode that finds or marks a chart; the lagna moved to its next or previous sign) | 2026-12-03 |
| `POST /api/transit`, `/api/transit/calendar`, `/api/transit/correlation`, `/api/transit/domains`, `/api/transit/domain`, `/api/transit/ahead` (the Transits tab's views, the Transit Calendar, Longitude Correlation, Starlight's transits by domain of life with the lore's texts) | 2026-12-03 |
| `POST /api/laghu_parasari`, `POST /api/pinda-transits` (longitude sums and their ages; Jupiter's and Saturn's visits with the Vimsottari periods then) | 2026-12-03 |
| `POST /api/finance/events` (the Finance tab's overlays, found a 60-day block at a time and kept as the Python keeps them; 0.35 s for a cold year, the Python's 2 s) | 2026-12-03 |
| `POST /api/basics`, `POST /api/amsa`, `POST /api/houses`, `POST /api/kp`, `POST /api/vargas` (the Basics page: Key Info, Core Info, the small ashtakavarga, the rasi and navamsa; the amsa rulers; the bhavas and their occupants; KP's star and sub lords; Chakras > Many Vargas) | 2026-12-03 |
| `POST /api/table`, `GET /api/tables` (every Key Info mode and Strengths list: latitudes, the aspect evaluation, the divisional longitudes and rasis, taras, latta, yogi, pushkaras, special tithis, karakas, combustion, war, Brahma-Rudra-Maheswara, mrityu bhaga, drekkanas, the malicious divisions, sahamas, friendships, Shadbala's parts, rashmis, vaiseshikamsas, the avasthas, Tajaka's balas, murthis, anga grahas, kakshyas) | 2026-12-03 |
| `POST /api/jamakkol`, `POST /api/chakras`, `POST /api/chakras/special_point`, `POST /api/seeds`, `POST /api/graha_insights`, `POST /api/chart/ask` (Jamakkol Prasanam; every Chakras wheel and the Sarvatobhadra's special points; the Vimsottari seed comparison; Starlight's Planets tab; a chart pane's menu: highlights, relationships, when a body changes sign, marana karaka sthana, Pachakadi, the chart as text) | 2026-12-03 |
| `POST /api/astrocartography` (the sign and bhava bands and the grahas' lines over the world map; a graha's bands in the quadrant systems traced by latitude) | 2026-12-03 |
| `POST /api/report` (Copy basic and complete calculations: Core Info, the Key Info list, the charts as text, the karakas, the ashtakavarga, the strengths, the avasthas, six dasas with their antardasas) | 2026-12-03 |
| `POST /api/matching`, `GET /api/matching/matrix`, `POST /api/matching/detail`, `POST /api/matching/compare` (the Horoscope Matching Score, the pada table, the Ashta Kuta with the ancillary kutas, Dasa Kuta and Kuja dosha: `compat.rs`; two charts compared by area, their grid, cross aspects, the factors by area of life and the marriage dasas) | 2026-12-03 |
| `GET /api/rodden`, `GET /api/rodden/{id}` (the Rodden library from databases/rodden.db: the list Open chart shows, kept once made, and each chart as a .vs file's text) | 2026-12-03 |
| `POST /api/ini/parse`, `POST /api/ini/export` (preferences .ini files: the options one sets, read as Python's `int()` and `float()` read them; the default ini with the current options written over it) | 2026-12-03 |
| `GET /api/mundane/data/{name}`, `GET /api/mundane/summary`, `POST /api/mundane/patterns` (the Mundane tab's Research databases from data/mundane, cleaned as the Python cleans them and kept as their JSON text; the Overview's cards; the chosen events' factors and the control sample, drawn with Python's `random.Random` as the Python seeds it: `pyrandom.rs`) | 2026-12-03 |
| `POST /api/traditions` (the Traditions tab: Western, Chinese with the lunar date (`chinese_calendar.rs`), world, I Ching, numerology and Lal Kitab, the `traditions` crate's techniques on the app's own positions; "now" by the clock each time, where the Python keeps an answer for its request) | 2026-12-03 |
| `GET /api/lore/nakshatra/{n}`, `/graha/{ab}`, `/rashi/{n}`, `/bhava/{n}`, `POST /api/lore/bhava_reading`, `GET /api/remedies/topics`, `POST /api/remedies/chart`, `GET /api/calculations/topics`, `GET /api/colors` (the lore pop-ups from data/lore and a bhava read for the chart with BPHS 11's tests; the remedies, BPHS 85-96's birth conditions; the reference pages) | 2026-12-03 |

Ported and proved identical: the grahas' positions and the 22 ayanamsas, Delta-T, the 11 bhava systems and the lagna,
sunrise, sunset and the transits, the day or night of a moment, the special lagnas, the shadow points and kalavelas,
the Prashna sphutas, the chart they make (`ephemeris::build_chart`, the base of every other route), the day's
weekday, hora and Kaala lords under each day definition, the panchanga, the divisional charts in every scheme, the
sign-strength rules, the ashtakavarga, Shadbala and Bhava Bala, vimsopaka and vaiseshikamsa, the avasthas, the yoga
engine, Tajaka's balas, the dasas and their year clocks, longevity (`ayurdaya.rs`), the places database and the IANA zones as Python's zoneinfo reads them (`zones.rs`),
Python's datetime arithmetic where an answer carries a date (`pydt.rs`), the time searches (`search.rs`, core_logic/time_search: a
longitude, difference, sum or midpoint reaching a value, sign and nakshatra entries, stations, the event spans, rising by the
ecliptic, houses from a graha's moment, the user's special lagna and point, the calendar charts), the eclipses, a civil day's
panchanga (`panchanga.rs`, core_logic/daily_panchanga), the 36 sahamas (`sahams.rs`) and horoscope matching's tables, kutas and Kuja
dosha (`compat.rs`, core_logic/compatibility), and the Sri Surya Siddhanta model (`surya_siddhanta.rs`: its planets, lagna, houses and
sunrise, and the SSS ayanamsa, its apsides in exact arithmetic as the Python's Fraction keeps them).

A search reads many moments, so the positions are split (`ephemeris::Frame`): a moment's ayanamsa once for every body read then,
and its rate a day only when a speed is wanted. A star's ayanamsa (True Lahiri, Pushya Paksha) costs a star's position each
time, three of them for a body's place; a longitude needs one. The numbers are the Python's to the last bit.

The places come from `webos/databases/places.db` (GeoNames; built by `databases/build_places_db.py`, bundled in the
desktop app) and the zones from `webos/data/zoneinfo` (the IANA files, which the server's zoneinfo reads too:
`webos/tools/zoneinfo.py` refreshes them from the tzdata package), so a place's zone is the same on every platform.

A mode's chart that is not a moment (a birth's `adjust`: a progression's arc or moved grahas, a Prasna lagna, a Tajaka
chart's Muntha) goes through every route the engine serves, as `server/basics.py` `adjusted` moves it (`api/ctx.rs`).

The web server's Python (`webos/server/app`) still answers Finance's prices and symbol search (`/api/finance/ohlc`,
`/api/finance/search`: they need the network, so they stay online-only) and the sign-in. A request the engine can't
answer yet (one of the inputs no form sends: digits of other scripts, numbers past 64 bits) comes back `None` from
`handle`, and the Python answers it.

## Porting a part of webos/core_logic

The Python stays the reference until the Rust matches it; nothing is rewritten in one go (PLATFORM_PLAN.md §8).

1. **Port the calculation** into `sudarshana/src/`, statement by statement, citing the same verses. Use `py::rem`,
   `py::floordiv` and `f64::powf` where the Python has `%`, `//` and `**`, `py::sum` where it has `sum()` of floats
   (CPython's is a compensated sum: a plain `+=` loop differs in the last bit), `py::round` for `round(x, n)`,
   `py::sin` and `py::cos` for `math.sin` and `math.cos` (optimized Rust on a Mac merges a sine and a cosine of one angle
   into a call that rounds differently about 1 time in 100) and `pydt` for its datetimes: they keep Python's results to
   the last bit; `pyrandom` for `random.Random`, seeded as Python seeds it.
   What isn't ported returns `Error::NotPorted`.
2. **Prove it equal.** Expose it in `python/src/lib.rs` and compare it with the Python over many charts and settings in
   `webos/server/tests/test_engine.py`: the ephemeris matches to the last bit (2,730 cases of every ayanamsa, both
   engines, Swiss Ephemeris 2.02, topocentric, refraction, over five millennia).
3. **Take over the route** in `sudarshana/src/api/mod.rs` once everything it calls is ported. The web server then
   answers it with the engine (and `SUDARSHANA_ENGINE=off` sends it back to the Python), and the desktop app has it.
   An answer made once and megabytes long goes in `TEXT_ROUTES`, kept as its JSON text; the web server gzips an answer
   over 1 MB once and keeps it (`server/engine.py`), as the Python routes kept theirs. Where the Python keeps a slow
   part between requests (an `lru_cache`), the engine keeps it too, keyed by everything it reads (the chart, the
   settings with their defaults, any state the request changed), or a page is slower on its second visit than the
   Python's: `dasa.rs` `natal_dasa`, `festivals.rs`, `finance.rs`. Below the routes, what a request computes many
   times over is kept too, keyed by all it reads: a day's sunrise (`sun.rs` `sunrise_sunset`: the date, the place and
   its air, the settings) and a star's position for the star ayanamsas (`ephemeris/mod.rs` `star_lon`: the star, the
   moment, the flags, Delta-T's choice). A search that reads only longitudes takes them without the ayanamsa's rate
   (`search::longitude_func`), which only the speeds need.
4. **Retire the Python** for that route once it has run in the web app without a difference: one place to change.

Settings come from `webos/data/settings_schema.json`, which the Python writes from `server/settings.py`
(`python -m server.settings`) and the engine embeds: both validate a request against one table.
