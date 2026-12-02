# engine/: the Rust engine

Every platform's calculations, in Rust ([PLATFORM_PLAN.md](../PLATFORM_PLAN.md) §3). The web server imports each crate
as a Python module (PyO3); the desktop app links them in directly.

| Crate | What it does |
|---|---|
| `jpl_kernel/` | Graha positions from NASA JPL's DE442 kernel (Settings > Ephemeris "XALEN"); `webos/core_logic/ephemeris/jpl.py` calls it |
| `traditions/` | The Traditions tab's Western, Chinese and world traditions; `webos/server/traditions.py` calls it |

`webos/start.sh` rebuilds a crate into the web app's `.venv` whenever its source changes; by hand,
`webos/.venv/bin/pip install engine/<crate>`. Needs Rust ([rustup.rs](https://rustup.rs)).

`webos/core_logic` (Python) stays the reference until each subsystem ported here matches it on the existing suites,
in the order of PLATFORM_PLAN.md §8.
