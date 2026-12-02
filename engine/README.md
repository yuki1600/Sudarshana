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

Ported and proved identical: the grahas' positions and the 22 ayanamsas, Delta-T, the 11 bhava systems and the lagna,
sunrise, sunset and the transits, the day or night of a moment, the special lagnas, the shadow points and kalavelas,
the Prashna sphutas, the chart they make (`ephemeris::build_chart`, the base of every other route), the day's
weekday, hora and Kaala lords under each day definition, and the panchanga.

Every other route is still the web server's Python (`webos/server/app`). A request the engine can't answer yet (a
setting whose calculation isn't ported, such as the Surya Siddhanta model) comes back `None` from `handle`, and the
Python answers it.

## Porting a part of webos/core_logic

The Python stays the reference until the Rust matches it; nothing is rewritten in one go (PLATFORM_PLAN.md §8).

1. **Port the calculation** into `sudarshana/src/`, statement by statement, citing the same verses. Use `py::rem`,
   `py::floordiv` and `f64::powf` where the Python has `%`, `//` and `**`: they keep Python's results to the last bit.
   What isn't ported returns `Error::NotPorted`.
2. **Prove it equal.** Expose it in `python/src/lib.rs` and compare it with the Python over many charts and settings in
   `webos/server/tests/test_engine.py`: the ephemeris matches to the last bit (2,730 cases of every ayanamsa, both
   engines, Swiss Ephemeris 2.02, topocentric, refraction, over five millennia).
3. **Take over the route** in `sudarshana/src/api/mod.rs` once everything it calls is ported. The web server then
   answers it with the engine (and `SUDARSHANA_ENGINE=off` sends it back to the Python), and the desktop app has it.
4. **Retire the Python** for that route once it has run in the web app without a difference: one place to change.

Settings come from `webos/data/settings_schema.json`, which the Python writes from `server/settings.py`
(`python -m server.settings`) and the engine embeds: both validate a request against one table.
