# macos/: what only the Mac app needs

The app itself is [../desktop/](../desktop/); `desktop/src-tauri/tauri.macos.conf.json` points here
([PLATFORM_PLAN.md](../PLATFORM_PLAN.md) §6).

| File | What it is |
|---|---|
| `entitlements.plist` | The Hardened Runtime's exceptions, only two: network client (Finance, updates) and WebKit's JIT. No library injection, no debugger attaching, no unsigned memory |
| `Info.plist` | Merged into the app's: category, copyright, why it may ask for the location |
| `import-certificate.sh` | CI only: the Developer ID certificate into a keychain of its own for the run |

Targets: one universal app (Apple Silicon and Intel), macOS 13 or later, as a `.dmg`.

## Signing and notarization

Without these the CI build is unsigned (fine for testing on this Mac; other Macs refuse it until right-click > Open).
With them every build is signed with Developer ID, uses the Hardened Runtime and is notarized by Apple, so it opens
anywhere without a warning. Set them in GitHub > Settings > Secrets and variables > Actions:

| Secret | What it is |
|---|---|
| `APPLE_CERTIFICATE` | The Developer ID Application certificate and key, exported from Keychain Access as .p12, then `base64 -i cert.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | The .p12's password |
| `KEYCHAIN_PASSWORD` | Any random string (the run's own keychain) |
| `APPLE_SIGNING_IDENTITY` | "Developer ID Application: Name (TEAMID)", as `security find-identity -v -p codesigning` prints it |
| `APPLE_API_ISSUER`, `APPLE_API_KEY` | An App Store Connect API key's issuer ID and key ID (Users and Access > Integrations), for notarization |
| `APPLE_API_KEY_CONTENT` | That key's .p8 file, as text |

They need an Apple Developer Program membership (yearly).
