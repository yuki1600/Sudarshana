# macos/: what only the Mac app needs

The app itself is [../desktop/](../desktop/). This folder holds the Mac-only files it points to
([PLATFORM_PLAN.md](../PLATFORM_PLAN.md) §6):

- `entitlements.plist`: Hardened Runtime, with only the entitlements the app needs
- `Info.plist` additions, and the icon set (`.icns`)
- the signing (Developer ID) and notarization scripts that CI runs on a macOS runner
- the `.dmg` layout

Targets: a universal binary (Apple Silicon and Intel), macOS 13 or later. Empty until phase 1 starts.
