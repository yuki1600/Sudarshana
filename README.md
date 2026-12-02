# Sudarshana

A Vedic astrology workstation: Parashari, Jaimini, Tajaka, KP and Muhurta, on the web today and as an offline app for
macOS and Windows next. [PLATFORM_PLAN.md](PLATFORM_PLAN.md) is how it gets there and why.

| Folder | What it is |
|---|---|
| [webos/](webos/) | The web app: the calculation engines (`core_logic/`, Python), the FastAPI server, the React UI, its data. [webos/README.md](webos/README.md) has the full map and how to run it |
| [engine/](engine/) | The Rust engine, shared by every platform: the calculations and the `/api` router both platforms answer with. Today the Swiss Ephemeris, the grahas' positions and ayanamsas, DE442, the Traditions tab and the first routes; `core_logic` moves here subsystem by subsystem |
| [desktop/](desktop/) | The offline app for macOS and Windows: one Tauri project around the same React UI and the Rust engine |
| [macos/](macos/) | What only the Mac app needs: signing, notarization, entitlements, the .dmg |
| [windows/](windows/) | What only the Windows app needs: the installer, signing, WebView2 |
| [mobile app/](mobile%20app/) | The plan and wireframes for iOS and Android |

```bash
cd webos && ./start.sh      # the web app on http://127.0.0.1:8000
cd desktop && npm run dev   # the desktop app (a development build: what the engine can't answer yet, the Python does)
```

A change to the UI (`webos/web`) or to the engine (`engine/`) reaches the web app and both desktop apps from one commit:
the desktop app is the web app's own UI build around the same engine, and CI builds the macOS and Windows installers on
every push.
