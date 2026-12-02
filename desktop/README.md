# desktop/: Sudarshana for macOS and Windows

One Tauri project builds both apps ([PLATFORM_PLAN.md](../PLATFORM_PLAN.md) §3). Nothing here is a copy of the web app:

- **The UI** is the web app's own build, `webos/web/dist`, embedded in the app.
- **The calculations** are the engine every platform shares, [../engine/sudarshana](../engine/sudarshana), linked into
  the app. It answers the UI's `/api` requests with the same code the web server uses.
- **This folder** adds only what a desktop app needs: the window, the app's origin, the local profile and saved charts,
  and the installers' settings.

So a change to the UI or to the engine reaches the web app and both desktop apps from one commit.

## How it works

| Part | File | What it does |
|---|---|---|
| The app's origin | `src-tauri/src/serve.rs` | `sudarshana://localhost` (`http://sudarshana.localhost` on Windows) serves the UI's files and its `/api`, in this process, with the web server's security headers. The page fetches `/api/...` exactly as on the web |
| The local profile | `src-tauri/src/local.rs` | Answers `/api/auth/*` from files in the app's data folder: the kept screen (`state.json`, through the UI's own `kept.ts`), saved charts (`charts/*.vs`), life facts, name, picture and themes. No sign-in; sharing and feedback say they need the web app |
| The engine | `../engine/sudarshana` | Every other `/api` request |
| Development bridge | `src-tauri/src/bridge.rs` | **Development builds only.** What the engine doesn't answer yet goes to the web app's Python, run as a child process over pipes (`webos/server/bridge.py`): no port, no sign-in. Release builds have no bridge |
| The window | `src-tauri/src/lib.rs` | One window; links to other sites open in the browser; downloads go to Downloads |
| Settings | `src-tauri/tauri.conf.json` | Shared; `tauri.macos.conf.json` and `tauri.windows.conf.json` are merged over it and point at [../macos/](../macos/) and [../windows/](../windows/) |

The page gets **no Tauri API**: no commands, no plugins reachable from JavaScript. It can reach only its own origin,
as on the web.

## Running it

```bash
cd desktop
npm install          # once: the Tauri CLI
npm run dev          # builds webos/web, then the app, and opens it
```

Needs Rust ([rustup.rs](https://rustup.rs)) and, for the bridge, the web app's `.venv` (`webos/start.sh` makes it). Data is
in `~/Library/Application Support/com.sudarshana.app/` (macOS) or `%APPDATA%\com.sudarshana.app\` (Windows).

`npm run build` makes the release app and its installer for this machine (`.app` and `.dmg` on a Mac, `.exe` on
Windows) in `src-tauri/target/release/bundle/`. CI builds both platforms on every push to `dev` and `main`
(`.github/workflows/desktop.yml`); the installers are the run's artifacts.

## What works offline today

Every request the engine answers ([../engine/README.md](../engine/README.md) lists them) and everything in the local
profile. A release build answers the rest "use the web app for it" until the port reaches it (PLATFORM_PLAN.md §8); a
development build answers it through the bridge. The ported share of `/api` grows with each subsystem.

`npm run icons` remakes the icons from `icon.svg` (the chakra of `webos/docs/assets/sudarshana-chakra.svg` on black).
