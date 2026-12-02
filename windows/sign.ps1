# Signs one file of the Windows build with Azure Artifact Signing (PLATFORM_PLAN.md section 6). Tauri calls it for the
# app and its installer when CI passes it as the signCommand (.github/workflows/desktop.yml), which it does only when the
# AZURE_* secrets are set. Needs the Artifact Signing dlib and SignTool, both on GitHub's Windows runners once installed below.
param([Parameter(Mandatory = $true)][string]$File)
$ErrorActionPreference = "Stop"

foreach ($v in "AZURE_TENANT_ID", "AZURE_CLIENT_ID", "AZURE_CLIENT_SECRET", "AZURE_SIGNING_ENDPOINT", "AZURE_SIGNING_ACCOUNT", "AZURE_CERTIFICATE_PROFILE") {
    if (-not [Environment]::GetEnvironmentVariable($v)) { throw "$v is not set: see windows/README.md" }
}

# the Artifact Signing client (its dlib for SignTool), once a run
$tools = Join-Path $env:RUNNER_TEMP "artifact-signing"
if (-not (Test-Path $tools)) {
    nuget install Microsoft.ArtifactSigning.Client -OutputDirectory $tools -ExcludeVersion | Out-Null
}
$dlib = Get-ChildItem -Path $tools -Recurse -Filter "Azure.CodeSigning.Dlib.dll" | Where-Object { $_.FullName -match "x64" } | Select-Object -First 1
$meta = Join-Path $env:RUNNER_TEMP "artifact-signing.json"
@{ Endpoint = $env:AZURE_SIGNING_ENDPOINT; CodeSigningAccountName = $env:AZURE_SIGNING_ACCOUNT; CertificateProfileName = $env:AZURE_CERTIFICATE_PROFILE } |
    ConvertTo-Json | Set-Content -Path $meta -Encoding utf8

$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter signtool.exe | Where-Object { $_.FullName -match "x64" } |
    Sort-Object FullName -Descending | Select-Object -First 1
& $signtool.FullName sign /v /fd SHA256 /tr "http://timestamp.acs.microsoft.com" /td SHA256 /dlib $dlib.FullName /dmdf $meta $File
if ($LASTEXITCODE -ne 0) { throw "signtool failed on $File" }
