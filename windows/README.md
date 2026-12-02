# windows/: what only the Windows app needs

The app itself is [../desktop/](../desktop/). This folder holds the Windows-only files it points to
([PLATFORM_PLAN.md](../PLATFORM_PLAN.md) §6):

- the installer templates (`.msi` through WiX, `.exe` through NSIS)
- the WebView2 install mode (bootstrapper, or the runtime bundled for offline installs)
- the Authenticode signing script (Azure Artifact Signing or an OV certificate) that CI runs on a Windows runner
- the icon set (`.ico`)

Targets: Windows 10 and 11, x64 and ARM64. Empty until phase 1 starts.
