# Builds ilot-x64.msix, the package for the Microsoft Store.
#
# For the Store, use the identity Partner Center gives you (Product management > Product identity):
#   powershell -ExecutionPolicy Bypass -File installer\msix\build-msix.ps1 `
#     -IdentityName "12345YourName.RustyIsland" -Publisher "CN=XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX" -PublisherName "Your name"
# Then upload ilot-x64.msix in Partner Center. The Store signs it: no certificate is needed.
#
# To install it on this PC without the Store, it must be signed with a certificate whose subject equals -Publisher
# and that this PC trusts: add -Thumbprint <certificate thumbprint> (see installer\sign.ps1).
#
# Needs: cargo build --release first, and the Windows SDK (makeappx.exe).

param(
    [string] $IdentityName = "RustyIsland",
    [string] $Publisher = "CN=Rusty Island",
    [string] $PublisherName = "Rusty Island",
    [string] $Version,
    [string] $Exe = "target\release\ilot.exe",
    [string] $Out = "ilot-x64.msix",
    [string] $Thumbprint
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent

if (-not $Version) {
    $cargo = Get-Content (Join-Path $root "Cargo.toml") -Raw
    $Version = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value + ".0"
}
if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') { throw "Version must have four numbers, e.g. 0.11.0.0 (got $Version)." }

$exePath = if ([IO.Path]::IsPathRooted($Exe)) { $Exe } else { Join-Path $root $Exe }
if (-not (Test-Path -LiteralPath $exePath)) { throw "Missing $exePath : run cargo build --release first." }

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
    Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeappx) { throw "makeappx.exe not found: install the Windows SDK (winget install Microsoft.WindowsSDK.10.0.26100)." }

# Package layout in a temporary folder.
$layout = Join-Path ([IO.Path]::GetTempPath()) ("rusty-island-msix-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path (Join-Path $layout "Assets") | Out-Null
try {
    Copy-Item -LiteralPath $exePath -Destination (Join-Path $layout "ilot.exe")

    # Store logos from the 256 px logo: the picture centred on a transparent canvas of each size.
    $logo = [System.Drawing.Image]::FromFile((Join-Path $root "assets\rusty-island-menu.png"))
    $sizes = @(
        @("Square44x44Logo.png", 44, 44, 44),
        @("Square150x150Logo.png", 150, 150, 120),
        @("StoreLogo.png", 50, 50, 50),
        @("Wide310x150Logo.png", 310, 150, 120)
    )
    foreach ($s in $sizes) {
        $bmp = New-Object System.Drawing.Bitmap $s[1], $s[2]
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.Clear([System.Drawing.Color]::Transparent)
        $side = $s[3]
        $g.DrawImage($logo, [int](($s[1] - $side) / 2), [int](($s[2] - $side) / 2), $side, $side)
        $g.Dispose()
        $bmp.Save((Join-Path $layout "Assets\$($s[0])"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()
    }
    $logo.Dispose()

    $manifest = Get-Content (Join-Path $PSScriptRoot "AppxManifest.xml") -Raw
    $esc = { param($t) [System.Security.SecurityElement]::Escape($t) }
    $manifest = $manifest.Replace("{IDENTITY}", (& $esc $IdentityName)).Replace("{PUBLISHER}", (& $esc $Publisher)).
        Replace("{PUBLISHER_NAME}", (& $esc $PublisherName)).Replace("{VERSION}", $Version)
    [IO.File]::WriteAllText((Join-Path $layout "AppxManifest.xml"), $manifest, (New-Object Text.UTF8Encoding $false))

    $outPath = if ([IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path $root $Out }
    & $makeappx.FullName pack /d $layout /p $outPath /o
    if ($LASTEXITCODE -ne 0) { throw "makeappx failed." }

    if ($Thumbprint) {
        & (Join-Path $root "installer\sign.ps1") -Thumbprint $Thumbprint -Files $outPath
    }
    "Built $outPath (version $Version, identity $IdentityName)."
} finally {
    Remove-Item -LiteralPath $layout -Recurse -Force -ErrorAction SilentlyContinue
}
