# Sudarshana on Web, macOS and Windows: the plan

How Sudarshana becomes an offline desktop app for macOS and Windows while the web app keeps running. The goals are
**fast**, **secure**, and **hard to reverse-engineer**. Written 2026-12-02.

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
| `engine/` (Rust, PyO3; was `native/`) | ~650 lines | **Already the pattern this plan needs.** `jpl_kernel` (DE442 positions) and `traditions` are Rust modules the Python server imports |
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

**One Rust engine, one React UI, three shells.**

```mermaid
flowchart TB
  UI["React UI (webos/web/src) — same code everywhere"]
  subgraph Web
    FA["FastAPI server (Python, thin)"] -->|PyO3| E1["Rust engine"]
  end
  subgraph "macOS and Windows (Tauri)"
    T["Tauri shell (Rust)"] --> E2["Rust engine, linked in"]
  end
  UI -->|HTTPS /api| FA
  UI -->|"sudarshana:// in-process, no network"| T
```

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
| **Saved charts don't carry over automatically.** The web keeps charts in 127.0.0.1's localStorage and syncs state via `/api/auth/state`. The desktop app's webview is a different origin | Medium | The desktop app saves to files in the app's data folder through the same `kept.ts` interface. Add "export all / import all" so users can move their charts across |
| **Sign-in and Finance need the network** | Low | The desktop app has a local profile instead of an account. Finance works when online and shows when it isn't |
| **Signing costs and warnings.** Apple Developer Program (yearly) plus notarization on each release. On Windows a signing certificate or Azure Artifact Signing. Since 2024 even EV certificates no longer skip SmartScreen, so a new app shows warnings for several weeks while it builds reputation | Medium | Sign from the first public build. Consider the Microsoft Store and the Mac App Store, which re-sign the app and skip the warnings |
| **Two languages during the transition** (Python and Rust), and Rust's slower compiles | Low-medium | Temporary. The end state is Rust for the engine, a thin Python layer (or none: FastAPI can later give way to a Rust server), and TypeScript for the UI |
| **Builds per platform.** A Mac build needs a Mac (notarization does too). Windows builds best on Windows | Low | CI: GitHub Actions macOS and Windows runners build, sign and attach installers. A universal Mac binary (Apple Silicon + Intel) and Windows x64 + ARM64 |
| **Swiss Ephemeris state is process-wide** (CLAUDE.md: `_SWE_LOCK`) | Low | The Rust wrapper keeps one lock around it, as today. Or the engine moves wholly onto the pure-Rust DE442 path (`engine/jpl_kernel`), which has no global state |

Verdict: **no option is both protected and cheap.** Every option that protects the engine better than today means
rewriting it in a compiled language. Of those, Rust plus Tauri is the only one that keeps the existing UI and builds
on code the repo already has. That makes it the best route.

## 6. Hardening, per platform

| Measure | Web | macOS | Windows |
|---|---|---|---|
| Engine where the user can't reach it | ✔ server only | — | — |
| Release build: `strip = true`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, no debug info, `--remap-path-prefix` (no file paths) | — | ✔ | ✔ |
| Strings and tables encrypted in the binary (e.g. `obfstr`), data files AES-GCM with a run-time-derived key | — | ✔ | ✔ |
| Integrity self-check of the executable and data | — | ✔ | ✔ |
| Commercial protector, optional (VMProtect supports both) | — | optional | optional |
| Code signing | TLS certificate | Developer ID + Hardened Runtime (blocks injected libraries and debuggers) + notarization | Authenticode via Azure Artifact Signing or an OV certificate |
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
2. Profile the slow requests (searches, transits, muhurta, Finance events) so the port starts where speed matters.
3. A parity harness: the same charts × settings through Python and through Rust, compared number by number.
4. A transport switch in `api.ts` and `kept.ts`: `fetch` on the web, `sudarshana://` (handled in Rust) on desktop.

**Phase 1: desktop shell**
- 1a. Tauri app in `desktop/` that loads the React build, the fonts bundled, the CSP carried over.
- 1b (optional, internal only). The Python server bundled with Nuitka as a hidden helper. A working offline app for
  testing the webviews, installers and signing pipeline while the engine is ported. **Never distributed**: its code
  can be read.

**Phase 2: the engine, subsystem by subsystem** (each one lands in the web app through PyO3 first)

| Order | Subsystem | Python lines (approx.) | Why this order |
|---|---|---|---|
| 1 | ephemeris, time, Delta-T, ayanamsa | 1,600 | Everything depends on it. `jpl_kernel` is half done |
| 2 | natal_chart, varga_charts, house_systems, special lagnas, upagrahas | 2,600 | The chart itself |
| 3 | panchanga, daily_panchanga, tithi_pravesha | 1,400 | Small, widely used |
| 4 | dasa_systems, dashas, conditional_dasas | 2,600 | Large, heavy on dates |
| 5 | shadbala, ashtakavarga, sign_strength, avasthas, kakshyas | 2,900 | Numerical loops: big speed gain |
| 6 | time_search, transits, muhurta | 1,300+ | Searches: the biggest speed gain |
| 7 | yoga_engine, compatibility, tajika, KP, ayurdaya | 4,000 | Rule tables |
| 8 | the rest, and the calculating parts of `server/` | the remainder | Leaves Python as routes only |

**Phase 3: desktop release**
- Local storage and export/import.
- Local profile and licence.
- Finance online-only.
- Hardening (§6).
- Signed and notarized installers from CI.
- The Tauri updater, with signed updates.

**Phase 4 (optional): one language on the server**
- FastAPI gives way to a Rust web server (axum) over the same engine. The web then runs no Python at all.

## 9. Open decisions

- The base install's data: which ephemerides, and whether `rodden.db` ships or downloads.
- The minimum OS versions (proposed: macOS 13, Windows 10 with WebView2).
- Store distribution (Mac App Store / Microsoft Store) or direct download only.
- Whether phase 4 happens.
