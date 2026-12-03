# Sudarshana on Web, macOS and Windows: the plan

How Sudarshana becomes an offline desktop app for macOS and Windows while the web app keeps running. The goals are
**fast**, **secure**, **hard to reverse-engineer**, and **one change, every platform**: a feature is written once and
reaches the web app and both desktop apps from the same commit. Written 2026-12-02; revised the same day as phases 0
and 1 were built (§10 says what changed and why, §8 what is done).

## 1. What "hard to reverse-engineer" can mean

- **Web:** the engine runs on a server we control. A user only ever receives results, never the code. This is the
  strongest protection there is, and the web app already has it.
- **Offline desktop:** the engine is on the user's machine. Anything on their machine can eventually be taken apart
  by someone skilled with a disassembler (Ghidra, IDA). The aim is to make that **slow, expensive and not worth it**,
  and to make casual copying (unzip, decompile, read) impossible.

So the choice of language matters a great deal. Some formats come apart in minutes, others take months:

| Format | What a decompiler gets back |
|---|---|
| Python, even bundled (PyInstaller) | Near-original source, in minutes |
| JavaScript (Electron, browser) | The source, minified but readable |
| .NET / Java (default builds) | Near-original source with names |
| Go | Machine code, but with every function name and type kept |
| **Rust / C++ (release, stripped)** | **Optimised machine code only: no names, no types, inlined and reordered** |

## 2. What there is today (measured 2026-12-02)

| Part | Size | Notes |
|---|---|---|
| `webos/core_logic/` (Python) | ~20,000 lines | The engine. Largest parts: compatibility, dasa_systems, shadbala, ephemeris (~1,600 lines each), natal_chart, yoga_engine, plus 40 single modules |
| `webos/server/` (Python, FastAPI) | ~10,500 lines | Routes plus shaping of results. Some real calculation lives here (finance, transits, muhurta, tables) |
| `webos/web/src` (React, TypeScript) | ~25,000 lines | The UI. Only ~700 lines of display arithmetic (`calcMath`, `muhurtaMath`, `mundaneMath`, `traditionsMath`) |
| `engine/` (Rust, PyO3; was `native/`) | ~650 lines | **Already the pattern this plan needs.** `jpl_kernel` (DE442 positions) and `traditions` are Rust modules the Python server imports. Since built on (§8): one workspace with the Swiss Ephemeris compiled in, the ported ephemeris and the `/api` router |
| Ephemeris files | ~306 MB | DE442 (`.bsp` 120 MB + `.eph` 102 MB), Swiss Ephemeris data 94 MB |
| Databases | ~152 MB | `rodden.db` 132 MB, `places.db` 20 MB, `accounts.db` (web only) |
| `data/` | ~18 MB | Mostly `data/mundane` |

Parts that **need the internet** and cannot be fully offline:
- **Finance:** Yahoo charts and crypto data through ccxt.
- **Sign-in:** OAuth through Google, Facebook, LinkedIn and Microsoft.
- **Fonts:** Google Fonts, which will be bundled instead.

How the UI talks to the engine:
- `webos/web/src/api.ts` makes every request through **one `fetch`**.
- `webos/web/src/kept.ts` syncs saved state with `/api/auth/state`.

That keeps the change of transport for desktop small.

## 3. The recommendation

**One Rust engine that owns the API, one React UI, thin shells.**

```mermaid
flowchart TB
  UI["React UI (webos/web/dist) — the same build everywhere"]
  subgraph Web
    FA["FastAPI: sign-in, limits, headers"] -->|"PyO3: api::handle"| E1["Rust engine + /api router"]
    FA -. "routes not ported yet" .-> PY["Python core_logic (reference, shrinking)"]
  end
  subgraph "macOS and Windows (Tauri)"
    T["sudarshana:// origin: UI files + /api"] -->|"api::handle, in-process"| E2["Rust engine + /api router"]
    T --> L["Local profile: charts, kept screen (files)"]
  end
  UI -->|"HTTPS /api"| FA
  UI -->|"fetch /api, same origin, no network"| T
```

- **The engine owns the API.** `sudarshana::api::handle(method, path, query, body)` answers the UI's requests: the same
  routes, bodies and answers as the Python's. The web server sends every request there first (`webos/server/engine.py`,
  innermost, after the sign-in gate) and the desktop app sends all of them. A feature is a change to the engine and the
  UI, never to a platform: this is what makes "one change, every platform" true (§10.1).

- **Engine in Rust.** It compiles to stripped machine code (the hardest form to read in §1), runs at C++ speed, is
  memory-safe, and Swiss Ephemeris (C) links straight in. The repo already builds Rust modules for Python
  (`engine/`), so every port can land in the web app first and be tested there.
- **Desktop window in Tauri.** It uses the operating system's own webview, so the existing React UI runs unchanged.
  The engine is compiled into the same executable. One project builds both the macOS and the Windows app: Tauri
  merges `tauri.macos.conf.json` and `tauri.windows.conf.json` over a shared config.
- **Web stays on its server.** FastAPI keeps serving the same React build. Its Python shrinks to routes that call the
  Rust engine. Do **not** move calculations into the browser (WebAssembly): that would hand the engine to every
  visitor and give up the web's one big advantage.

## 4. Alternatives considered, and why not

| Option | Protection | Speed | Effort | Why not chosen |
|---|---|---|---|---|
| **Tauri + Rust engine** | High | Very fast | Large: port of the engine | **Chosen.** Downsides in §5 |
| Tauri + current Python server as a hidden helper (Nuitka/PyInstaller) | Low | As today | Small | The Python comes back out almost as source. Worth it only as an internal test build (phase 1b) |
| Electron + Python or Node | Very low | Medium | Small | The whole app ships as readable code, and it is ~150 MB heavier |
| Separate native apps (Swift for Mac, C#/WinUI for Windows) | High | Very fast | Very large | Rewrites the 25,000-line UI twice and keeps two codebases in step forever |
| C++ engine + Qt UI | High | Fastest | Very large | Rewrites the UI. C++ is less safe than Rust and slower to write |
| .NET NativeAOT + Avalonia | Medium-high | Fast | Very large | Rewrites the UI. Reflection-heavy libraries fight AOT |
| Flutter (Dart) | Medium | Fast | Very large | Rewrites the UI. The engine would still be wanted in Rust or C++ |
| Rust engine compiled to WebAssembly, in the browser | Low-medium | Fast | Medium | WebAssembly decompiles more readily than native code, and on the web it gives up server-side secrecy |

## 5. Downsides of the recommendation, and how each is handled

| Downside | How serious | What we do |
|---|---|---|
| **The port is the bulk of the work.** ~20,000 lines of tested numerical Python (plus the calculating parts of `server/`) into Rust | High: most of the effort | Port one subsystem at a time behind PyO3. The Python stays the reference until the Rust matches it on every existing suite. Nothing is ever rewritten in one go |
| **Results can drift during the port** (rounding, root finders, Delta-T) | High | A parity harness runs Python and Rust on the same charts and settings and compares every number. The tolerances are the ones accepted today (arc seconds, seconds of a dasa date) |
| **Each OS has a different webview.** WebView2 (Chromium) on Windows, WKWebView (Safari's engine) on macOS. CSS, SVG, file pickers and fonts can differ, and a Mac's WebKit is as old as its macOS | Medium | Set a minimum macOS (13+) and Windows 10 with WebView2. Test both. The web app already has to work in Safari, so most gaps are already found |
| **The UI's JavaScript is still readable** inside the app | Low | The UI is not the secret. Anything valuable that the UI currently works out moves into the engine. Production builds ship without source maps |
| **Offline means the binary is in the user's hands.** A skilled person can still trace it, and a licence check can be patched out | Medium (inherent) | Layered hardening (§6). Accept that it is a cost barrier, not a wall. Keep anything that must stay secret (paid data, account features) online |
| **Data files are big and extractable.** ~470 MB of ephemerides and databases. If they are encrypted, the key has to be inside the binary | Medium | Decide the base install (Swiss Ephemeris files only? DE442 as an optional download?). Encrypt `rodden.db` and the lore with a key built at run time. Expect an installer of ~150–300 MB |
| **Saved charts don't carry over automatically.** The web keeps charts in 127.0.0.1's localStorage and syncs state via `/api/auth/state`. The desktop app's webview is a different origin | Medium | **Done:** the desktop app answers the UI's own `/api/auth/*` from files in its data folder (`desktop/src-tauri/src/local.rs`): `kept.ts` keeps the screen there unchanged, saved charts are `.vs` files, `/api/desktop/export` gives everything as one file. Import, and an optional sign-in to the web account to sync, are still to come |
| **Sign-in and Finance need the network** | Low | The desktop app has a local profile instead of an account. Finance works when online and shows when it isn't |
| **Signing costs and warnings.** Apple Developer Program (yearly) plus notarization on each release. On Windows a signing certificate or Azure Artifact Signing. Since 2024 even EV certificates no longer skip SmartScreen, so a new app shows warnings for several weeks while it builds reputation | Medium | Sign from the first public build. Consider the Microsoft Store and the Mac App Store, which re-sign the app and skip the warnings |
| **Two languages during the transition** (Python and Rust), and Rust's slower compiles | Low-medium | Temporary. The end state is Rust for the engine, a thin Python layer (or none: FastAPI can later give way to a Rust server), and TypeScript for the UI |
| **Builds per platform.** A Mac build needs a Mac (notarization does too). Windows builds best on Windows | Low | CI: GitHub Actions macOS and Windows runners build, sign and attach installers. A universal Mac binary (Apple Silicon + Intel) and Windows x64 + ARM64 |
| **Swiss Ephemeris state is process-wide** (CLAUDE.md: `_SWE_LOCK`) | Low | **Done:** `engine/swisseph` compiles the library with its state process-wide on every OS and every call goes through one lock; a panic resets the Delta-T it may have left |
| **Each route would be written twice** (the first draft of this plan: FastAPI's and the desktop shell's) | High: every feature twice, forever | **Avoided:** the engine owns the API (§3, §10.1) |

Verdict: **no option is both protected and cheap.** Every option that protects the engine better than today means
rewriting it in a compiled language. Of those, Rust plus Tauri is the only one that keeps the existing UI and builds
on code the repo already has. That makes it the best route.

## 6. Hardening, per platform

| Measure | Web | macOS | Windows |
|---|---|---|---|
| Engine where the user can't reach it | ✔ server only | — | — |
| Release build: `strip = true`, `lto = true`, `codegen-units = 1`, no debug info, `--remap-path-prefix` (no file paths). Panics unwind, not abort: the API boundary catches one and answers 500 (abort would take the web server down with it) | — | ✔ in place | ✔ in place |
| The page gets no native API: no Tauri commands or plugins reachable from JavaScript; it fetches its own origin, as on the web | — | ✔ in place | ✔ in place |
| The web app's Content-Security-Policy, the same string on every platform (a test keeps them equal); fonts come with the build, so nothing loads from another site | ✔ in place | ✔ in place | ✔ in place |
| Strings and tables encrypted in the binary (e.g. `obfstr`), data files AES-GCM with a run-time-derived key | — | ✔ | ✔ |
| Integrity self-check of the executable and data | — | ✔ | ✔ |
| Commercial protector, optional (VMProtect supports both) | — | optional | optional |
| Code signing | TLS certificate | Developer ID + Hardened Runtime (blocks injected libraries and debuggers) + notarization: CI does it once the secrets are set (`macos/README.md`) | Authenticode via Azure Artifact Signing: CI does it once the secrets are set (`windows/README.md`) |
| Licence | Accounts (today) | Offline licence file signed with Ed25519, tied to the machine | Same |
| Against rebuilding the engine by querying it | Rate limits, no bulk export | — | — |
| Already in place | CSP, sign-in gate (`docs/SECURITY.md`) | — | — |

## 7. Folder layout (in place since 2026-12-02)

The repo has a web folder, a macOS folder and a Windows folder. The engine and the desktop shell are **shared** by
macOS and Windows (and the engine by the web too). So they sit beside the OS folders, not inside each one, and the OS
folders hold only what is truly per-OS:

```
engine/       Rust: every calculation (today's jpl_kernel and traditions; grows as core_logic is ported)
webos/        The web app: server/, core_logic/ (until ported), web/, data/, databases/, ephemeris/, docs/, tools/,
              start.sh, host.sh, refresh.sh, Dockerfile
desktop/      One Tauri app for both OSes: window, menus, local storage, licence, updater
macos/        Mac only: entitlements, Info.plist additions, notarization script, .dmg design, icon set
windows/      Windows only: installer (.msi / .exe) templates, signing script, WebView2 install mode, icon set
mobile app/   The phone plan (Capacitor over the same UI), a platform of its own
```

Two full copies of the app (one under `macos/` and one under `windows/`) would mean porting and fixing everything
twice, which is why the shared parts get their own folders.

The move kept every path inside `webos/` as it was. The code finds its data relative to its own files, so
`core_logic`, `server`, `data` and the rest moved together and nothing in them changed. Only references across folders
changed:
- `start.sh` builds `../engine/<crate>`.
- `webos/Dockerfile` builds from the repo root (`docker build -f webos/Dockerfile .`), with
  `webos/Dockerfile.dockerignore`.
- CI runs in `webos/`.

## 8. Phases

Each phase leaves the web app working, with all suites green.

**Phase 0: groundwork**
1. ~~The folder layout (§7), with every script and doc updated.~~ Done 2026-12-02.
2. ~~Profile the slow requests~~ so the port starts where speed matters: `webos/tools/profile_routes.py`, results in §11.
3. ~~A parity harness~~: the same charts × settings through the Python and the Rust, compared to the last bit
   (`webos/server/tests/test_engine.py`; the ephemeris: 2,730 cases, every one identical). Done 2026-12-02.
4. ~~A transport switch in `api.ts` and `kept.ts`~~: **not needed**. The desktop app serves the UI and its `/api` from
   one origin, so the UI's `fetch("/api/...")` is unchanged and the same build runs everywhere (§10.2). Done 2026-12-02.

**Phase 1: desktop shell**
- ~~1a. Tauri app in `desktop/` that loads the React build, the fonts bundled, the CSP carried over.~~ Done 2026-12-02:
  one origin for the UI and `/api`, no native API in the page, the local profile and saved charts, links to the
  browser, downloads to Downloads, the chakra as its icon. `cd desktop && npm run dev` opens it.
- ~~1b. The Python server bundled with Nuitka as a hidden helper~~: **replaced** by a development bridge (§10.3).
  Development builds send what the engine doesn't answer yet to the web app's Python over pipes; release builds
  cannot contain it. The whole app can be used on the desktop today, in a development build.

**Phase 2: the engine, subsystem by subsystem** (each one lands in the web app through PyO3 first)

Done so far (2026-12-02): the Swiss Ephemeris compiled in (`engine/swisseph`, the exact 2.10.03 sources pyswisseph
uses), Delta-T as Swiss Ephemeris 2.02 has it, the 22 ayanamsas, the grahas' positions under every setting (both
engines, topocentric, refraction, mean or true nodes, Swiss Ephemeris 2.02), the 11 bhava systems and the lagna,
sunrise, sunset and the transits (the midnight Sun and the polar night too), the day or night of a moment, the special
lagnas, shadow points, kalavelas and sphutas, **the chart itself** (`build_chart`: 18 sample charts x 10 settings, every
value identical), the settings table, the request models (pydantic's own coercions), chart files, the divisional
charts, the sign-strength rules, the ashtakavarga, Shadbala, vimsopaka, vaiseshikamsa, the avasthas, the yoga engine,
Tajaka's balas, the 49 dasas (their year clocks, options, typed strengths and every level below the mahadasas), the
places database and the IANA zones, and these routes: `/api/sky`, `/api/settings/schema`,
`/api/chart`, `/api/jhd/parse`, `/api/jhd/export`, `/api/samples`, `/api/panel`, `/api/key_info`, `/api/ashtakavarga`,
`/api/countries`, `/api/states`, `/api/places`, `/api/zone`, `/api/timezone`, `/api/step`, `/api/strengths`,
`/api/bars`, `/api/aspect_table`, `/api/yogas`, `/api/yogas/list`, `/api/dasas`, `/api/dasa` and its commands, `/api/dasa/best`, `/api/modes/progression`, `/api/longevity`, each of them for a mode's moved chart too (`adjust`) (engine/README.md keeps
the list). Each is identical to the Python, not merely close.
Then (2026-12-03) the searches: time_search whole (`search.rs`), the eclipses and a civil day's panchanga, and on them the Calendar
tab (`/api/timeline`, 0.07 s for the Python's 0.30), the Muhurta tab (`/api/muhurta/day`, `/api/muhurta/find`, 0.1 s for 0.6), the
Panchanga tab and its texts (`/api/panchanga`, `/api/panchanga/text`), the festivals (`/api/festivals`, 0.5 s for 1.5), every mode
that finds a chart (`/api/modes/*`: the Mundane form, returns, the Special Search, Tajaka, the Pravesha charts, Prasna, Nisheka,
Lifecycle), the Transits tab (its views, calendar, correlation and the domains of life), Finance's events, Laghu Parasari, the
pinda transits, the user's special lagna and point in Key Info and the chart panes, and a bhava chart's houses from a graha's
moment. The searches run 4 to 6 times faster than the Python's.
Then (step 8, 2026-12-03) the chart's own pages: the Report (`/api/report`, the slowest page), the Basics page (`/api/basics`,
`/api/amsa`, `/api/houses`, `/api/kp`), every
Key Info mode and Strengths list (`/api/table`), a chart pane's menu (`/api/chart/ask`), Jamakkol, the Chakras wheels, the
Vimsottari seeds, Starlight's Planets tab (`/api/graha_insights`) and its bhava readings, horoscope matching whole (`compat.rs`, `/api/matching/compare`),
the Astrocartography tab, and the files the desktop app needs offline: the lore pop-ups, the remedies, the Calculations tab, the colours.
Then (2026-12-03) the last of the routes: the Rodden library, preferences `.ini` files, the Mundane tab's Research
databases with their patterns and control samples (Python's `random.Random`, seeded as Python seeds it), and the
Traditions tab (the Chinese lunar date, and the `traditions` crate now linked into the engine). Every `/api` route is the
engine's but Finance's prices and symbol search, which need the network (online-only), and the sign-in (each platform's own).
Then (2026-12-04) the Surya Siddhanta model (its planets, lagna, houses and sunrise, and the SSS ayanamsa) and a mode's
moved charts in the clock buttons and the Transit mode. Not yet: inputs no form sends (digits of other scripts, numbers
past 64 bits), each `Error::NotPorted`.

The zones: the server's zoneinfo and the engine both read one copy of the IANA files, `webos/data/zoneinfo` (refreshed
from the tzdata package by `webos/tools/zoneinfo.py`), so a birth's zone is the same on the web, on macOS and on
Windows (which has no system copy), whatever the computer's own tz files say.

| Order | Subsystem | Python lines (approx.) | Why this order |
|---|---|---|---|
| 1 | ephemeris, time, Delta-T, ayanamsa | 1,600 | Everything depends on it. **Done** (with the day lords, the panchanga, the eclipses and the Surya Siddhanta model) |
| 2 | natal_chart, varga_charts, house_systems, special lagnas, upagrahas | 2,600 | The chart itself |
| 3 | panchanga, daily_panchanga, tithi_pravesha | 1,400 | Small, widely used. **Done** but for tithi_pravesha: the Panchanga and Muhurta tabs, the festivals |
| 4 | dasa_systems, dashas, conditional_dasas | 2,600 | Large, heavy on dates. **Done** for the Dasas tab: the 49 dasas, a derived chart's dasa fitted to its span, the commands, the best dasa. The progressions and the Longevity tab done too (`/api/modes/progression`, `/api/longevity`) |
| 5 | shadbala, ashtakavarga, sign_strength, avasthas, kakshyas | 2,900 | Numerical loops: big speed gain |
| 6 | time_search, transits, muhurta | 1,300+ | Searches: the biggest speed gain. **Done** (2026-12-03): time_search whole, the eclipses, the Calendar, Muhurta and Panchanga tabs, the festivals, the modes, the Transits tab with its domains, Finance's events, Laghu Parasari, the pinda transits |
| 7 | yoga_engine, compatibility, tajika, KP, ayurdaya | 4,000 | Rule tables. **Done:** the yoga engine, Tajaka's balas, ayurdaya, KP, horoscope matching (the score, the Ashta Kuta, two charts compared) |
| 8 | the rest, and the calculating parts of `server/` | the remainder | Leaves Python as routes only. **Done** (2026-12-03): every route but Finance's prices (online-only) |

The routes that only read files (chart files, samples, places, lore, remedies, festivals, the lists) are ported as
the desktop app needs them; they protect nothing, but an offline app can't do without them.

**Phase 3: desktop release**
- ~~Local storage~~ (done) and export (done: `/api/desktop/export`) / import (to do).
- Local profile (done) and licence (to do).
- Finance online-only.
- Hardening (§6): the release profile, the page's isolation and the CSP are in place; data-file encryption to do.
- ~~Signed and notarized installers from CI~~: `.github/workflows/desktop.yml` builds the universal Mac app and Windows
  x64 and ARM64 on every push to `dev` and `main`, signs when the secrets are set, and attaches them to a draft
  release for a `v*` tag. First run 2026-12-02: all three built (macOS 10 min, Windows 6-8 min); the installers are
  109 MB (.dmg) and 95 MB (.exe), most of it the Swiss Ephemeris' files. Unsigned until the secrets are set.
- The Tauri updater, with signed updates.

**Phase 4 (optional): one language on the server**
- FastAPI gives way to a Rust web server (axum) over the same engine. The web then runs no Python at all. With the
  router already in the engine (§10.1), this is the sign-in, the limits and the headers, not the routes.

## 9. Open decisions

- The base install's data: which ephemerides, and whether `rodden.db` ships or downloads. **For now** the app carries
  the Swiss Ephemeris' files (94 MB, all its years) and `webos/data`; without JPL's DE442 file the Swiss Ephemeris
  answers from its own DE441 files, which differ by milliarc seconds. DE442 (216 MB) as an optional download.
- The minimum OS versions (set: macOS 13, Windows 10 with WebView2).
- Store distribution (Mac App Store / Microsoft Store) or direct download only.
- The app's identifier, `com.sudarshana.app` for now: it names the data folder and the signing, so change it before the
  first release or not at all.
- Whether the owner's admin views (the Windows layout, Praajna) belong in the desktop app; its local profile is not admin.
- Whether phase 4 happens.

## 10. What changed in the plan, and why (2026-12-02)

1. **The engine owns the API.** The first draft had the Python server keep its routes and the desktop shell answer the
   same `/api` in Rust: every route twice, and every new feature a change in two places for good. Now the router is in
   the engine (`engine/sudarshana/src/api`) and both platforms call it, so a feature is written once. During the port
   the web server asks the engine first and the Python answers whatever the engine declines, request by request.
2. **No transport switch in the UI.** The desktop app serves the UI's files and its `/api` from one origin
   (`sudarshana://localhost`), so `api.ts` and `kept.ts` work unchanged, and the one `web/dist` runs on every platform.
   The UI only learns it is on the desktop from `local: true` in `/api/auth/me` (it then hides sign-out, password and
   account deletion).
3. **A development bridge instead of a Nuitka build.** Bundling the Python as a hidden helper (1b) would have been a
   second build to maintain, and readable code one mistake away from shipping. The bridge gives the same test value
   (the whole app on the desktop now) with no bundling; release builds can't contain it.
4. **Parity to the last bit, not a tolerance.** The Rust compiles the same Swiss Ephemeris sources pyswisseph uses and
   ports Python's float rules (`%`, `//`, `**` through the same libm), so results are identical, not merely close, and
   the existing suites guard the engine as they guard the Python.
5. **One settings table.** `data/settings_schema.json`, written from `server/settings.py`, is what both engines validate
   requests against (the engine embeds it); a test fails when it falls behind.
6. **Fonts with the build.** The page loaded its fonts from Google, which fails offline and which the desktop's CSP
   rightly refuses; they now come with the build, on the web too, and the web's CSP no longer names Google.
7. **Panics unwind.** `panic = "abort"` hardens a binary a little but lets one bad request kill the web server; the
   engine catches a panic per request instead.

## 11. Where the time goes (profiled 2026-12-02)

`webos/tools/profile_routes.py`: 30 routes of the main pages on three sample charts (Gandhi, Ramana Maharshi,
B. V. Raman), each route's first answer, in-process on this Mac (Apple Silicon). The chart itself is built once and
shared by every route that reads it (the server's cache), in about 20 ms.

| Route | Page | Median (s) | Slowest (s) |
|---|---|---|---|
| `/api/report` | Report | 0.77 | 0.82 |
| `/api/muhurta/find` | Muhurta | 0.56 | 0.57 |
| `/api/longevity` | Longevity | 0.45 | 0.47 |
| `/api/timeline` | Calendar | 0.30 | 0.33 |
| `/api/transit` | Transits | 0.19 | 0.20 |
| `/api/dasa` | Dasas | 0.07 | 0.07 |
| `/api/finance/events` | Finance | 0.06 | 3.86 (the first, cold) |
| `/api/matching/compare` | Matching | 0.05 | 0.12 |
| `/api/modes/special_search` | Transits | 0.05 | 0.07 |
| `/api/festivals` | Muhurta | 0.02 | 1.45 (the first, cold) |
| the other 20 (basics, key info, vargas, strengths, ashtakavarga, yogas ...) | | ≤ 0.02 | ≤ 0.09 |

What it means for the order: the chart-level calculations are already fast in Python; the time is in the **searches**
(muhurta, the calendar year, transits, Finance's events, festivals) and in what runs many of them (the report,
longevity). Phase 2's order stands: the foundations first because every route needs them, then the searches (6), where
the engine will be felt. The cold first answers (Finance 3.9 s, festivals 1.5 s) are files and tables loaded once.
