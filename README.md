# Sudarshana

A Vedic astrology workstation: Parashari, Jaimini, Tajaka, KP and Muhurta, on the web today and as an offline app for
macOS and Windows next. [PLATFORM_PLAN.md](PLATFORM_PLAN.md) is how it gets there and why.

| Folder | What it is |
|---|---|
| [webos/](webos/) | The web app: the calculation engines (`core_logic/`, Python), the FastAPI server, the React UI, its data. [webos/README.md](webos/README.md) has the full map and how to run it |
| [engine/](engine/) | The Rust engine, shared by every platform. Today the DE442 positions and the Traditions tab; `core_logic` moves here subsystem by subsystem |
| [desktop/](desktop/) | The offline app for macOS and Windows: one Tauri project around the same React UI and the Rust engine |
| [macos/](macos/) | What only the Mac app needs: signing, notarization, entitlements, the .dmg |
| [windows/](windows/) | What only the Windows app needs: the installer, signing, WebView2 |
| [mobile app/](mobile%20app/) | The plan and wireframes for iOS and Android |

```bash
cd webos && ./start.sh      # the web app on http://127.0.0.1:8000
```
