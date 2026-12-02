# desktop/: the offline app for macOS and Windows

One Tauri project builds both apps ([PLATFORM_PLAN.md](../PLATFORM_PLAN.md) §3, phase 1). It will hold:

- the window, menus and app lifecycle (Rust, `src-tauri/`)
- the `sudarshana://` handler that answers the UI's `/api` requests in-process from [../engine/](../engine/)
- local storage of charts and settings in the app's data folder, with export/import
- the licence check and the signed updater

The UI is not copied here: the build takes `webos/web/`. Per-OS settings are `tauri.macos.conf.json` and
`tauri.windows.conf.json` beside the shared config. Their files (icons, entitlements, installer templates) live in
[../macos/](../macos/) and [../windows/](../windows/).

Empty until phase 1 starts.
