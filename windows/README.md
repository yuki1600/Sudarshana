# windows/: what only the Windows app needs

The app itself is [../desktop/](../desktop/); `desktop/src-tauri/tauri.windows.conf.json` holds the installer's settings
([PLATFORM_PLAN.md](../PLATFORM_PLAN.md) §6).

| File | What it is |
|---|---|
| `sign.ps1` | Signs the app and its installer with Azure Artifact Signing; CI passes it to the build only when the secrets below are set |

Targets: Windows 10 and 11, x64 and ARM64, as an NSIS installer (`.exe`) per user, no administrator needed. The
installer fetches Microsoft's WebView2 runtime if the machine lacks it (Windows 11 and updated Windows 10 have it).

## Signing

Without it the installer is unsigned, and SmartScreen warns ("Windows protected your PC") until the user clicks More
info > Run anyway. Signing names the publisher; since 2024 even signed apps build SmartScreen reputation over the first
weeks of downloads. The Microsoft Store would re-sign the app and skip the warning (an open decision, PLATFORM_PLAN.md §9).

Azure Artifact Signing (formerly Trusted Signing) is the cheapest route: a monthly subscription, identity validated by
Microsoft, no hardware token. Set these in GitHub > Settings > Secrets and variables > Actions:

| Secret | What it is |
|---|---|
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | An app registration with the "Artifact Signing Certificate Profile Signer" role on the account |
| `AZURE_SIGNING_ENDPOINT` | The account's region endpoint, e.g. `https://eus.codesigning.azure.net` |
| `AZURE_SIGNING_ACCOUNT` | The Artifact Signing account's name |
| `AZURE_CERTIFICATE_PROFILE` | Its certificate profile's name |
