param(
    [Parameter(Mandatory = $true)] [string] $Repository,
    [Parameter(Mandatory = $true)] [string] $CurrentVersion,
    [Parameter(Mandatory = $true)] [string] $AppPath
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms

$caption = 'Îlot — mises à jour'

try {
    $headers = @{
        'User-Agent' = 'Ilot-Updater'
        'Accept'     = 'application/vnd.github+json'
    }
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repository/releases/latest" -Headers $headers -TimeoutSec 20
    $tagName = [string]$release.tag_name
    if ($tagName -notmatch '^v(\d+\.\d+\.\d+)(?:-[0-9A-Za-z.-]+)?$') {
        throw 'La dernière version a un tag invalide.'
    }
    $tag = $Matches[1]
    $latest = [version]$tag
    $current = [version]$CurrentVersion

    if ($latest -le $current) {
        [void][System.Windows.Forms.MessageBox]::Show("Îlot est à jour (version $CurrentVersion).", $caption, 'OK', 'Information')
        exit 0
    }

    $asset = $release.assets | Where-Object { $_.name -eq 'ilot-setup-x64.exe' } | Select-Object -First 1
    if (-not $asset) {
        throw 'La dernière version ne contient pas l’installateur Windows attendu.'
    }

    $answer = [System.Windows.Forms.MessageBox]::Show(
        "La version $tag est disponible (tu as la version $CurrentVersion).`n`nTélécharger et installer la mise à jour ?",
        $caption,
        'YesNo',
        'Information'
    )
    if ($answer -ne [System.Windows.Forms.DialogResult]::Yes) {
        exit 0
    }

    $installer = Join-Path $env:TEMP "ilot-update-$tag.exe"
    Invoke-WebRequest -Uri $asset.browser_download_url -Headers $headers -OutFile $installer -TimeoutSec 180

    if ($asset.digest -and $asset.digest -match '^sha256:(.+)$') {
        $expected = $Matches[1].ToLowerInvariant()
        $actual = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($actual -ne $expected) {
            throw 'La vérification de sécurité du fichier téléchargé a échoué.'
        }
    }

    $setup = Start-Process -FilePath $installer -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS') -Wait -PassThru
    if ($setup.ExitCode -ne 0) {
        throw "L’installation de la mise à jour a échoué (code $($setup.ExitCode))."
    }

    if (Test-Path -LiteralPath $AppPath) {
        Start-Process -FilePath $AppPath
    }
} catch {
    [void][System.Windows.Forms.MessageBox]::Show("La mise à jour a échoué :`n$($_.Exception.Message)", $caption, 'OK', 'Error')
    exit 1
}
