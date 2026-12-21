# Signs Rusty Island with a code-signing certificate, so SmartScreen and the administrator prompt of
# "Device off" show a publisher instead of "Unknown publisher".
#
# With a certificate installed in your Windows certificate store (most common: a USB token or a cloud HSM):
#   powershell -ExecutionPolicy Bypass -File installer\sign.ps1 -Thumbprint <certificate thumbprint>
# With a .pfx file:
#   powershell -ExecutionPolicy Bypass -File installer\sign.ps1 -Pfx C:\path\cert.pfx -Password <password>
#
# Order for a release: cargo build --release, sign.ps1 (signs the app), ISCC (builds the installer),
# then sign.ps1 -Files ilot-setup-x64.exe (signs the installer).

param(
    [string] $Thumbprint,
    [string] $Pfx,
    [string] $Password,
    [string[]] $Files = @("target\release\ilot.exe"),
    [string] $Timestamp = "http://timestamp.digicert.com"
)

$ErrorActionPreference = "Stop"
if (-not $Thumbprint -and -not $Pfx) { throw "Give -Thumbprint (certificate store) or -Pfx (certificate file)." }

$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
    Sort-Object FullName -Descending | Select-Object -First 1
if (-not $signtool) { throw "signtool.exe not found: install the Windows SDK (winget install Microsoft.WindowsSDK.10.0.26100)." }

foreach ($file in $Files) {
    if (-not (Test-Path -LiteralPath $file)) { throw "Missing file: $file" }
    $how = if ($Thumbprint) { @("/sha1", $Thumbprint) } else { @("/f", $Pfx, "/p", $Password) }
    & $signtool.FullName sign @how /fd SHA256 /tr $Timestamp /td SHA256 /d "Rusty Island" $file
    if ($LASTEXITCODE -ne 0) { throw "Signing failed for $file" }
    & $signtool.FullName verify /pa $file
    if ($LASTEXITCODE -ne 0) { throw "The signature of $file does not verify" }
}
"Signed: $($Files -join ', ')"
