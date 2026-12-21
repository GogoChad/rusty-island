param(
    [Parameter(Mandatory = $true)] [string] $Repository,
    [Parameter(Mandatory = $true)] [string] $CurrentVersion,
    [Parameter(Mandatory = $true)] [string] $AppPath,
    # A switch: Windows PowerShell -File cannot turn the text 'true' into a [bool] (the old parameter always failed).
    [switch] $English
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms

$caption = if ($English) { 'Rusty Island — updates' } else { 'Rusty Island — mises à jour' }

try {
    $headers = @{
        'User-Agent' = 'Rusty Island-Updater'
        'Accept'     = 'application/vnd.github+json'
    }
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repository/releases/latest" -Headers $headers -TimeoutSec 20
    $tag = ([string]$release.tag_name).TrimStart('v')
    $latest = [version]$tag
    $current = [version]$CurrentVersion

    if ($latest -le $current) {
        $message = if ($English) { "Rusty Island is up to date (version $CurrentVersion)." } else { "Rusty Island est à jour (version $CurrentVersion)." }
        [void][System.Windows.Forms.MessageBox]::Show($message, $caption, 'OK', 'Information')
        exit 0
    }

    $asset = $release.assets | Where-Object { $_.name -eq 'ilot-setup-x64.exe' } | Select-Object -First 1
    if (-not $asset) {
        if ($English) { throw 'The latest release does not include the expected Windows installer.' }
        throw 'La dernière version ne contient pas l’installateur Windows attendu.'
    }

    if ($English) {
        $prompt = "Version $tag is available (you have $CurrentVersion).`n`nDownload and install it now?"
    } else {
        $prompt = "La version $tag est disponible (tu as la version $CurrentVersion).`n`nTélécharger et installer la mise à jour ?"
    }
    $answer = [System.Windows.Forms.MessageBox]::Show(
        $prompt,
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
            if ($English) { throw 'The downloaded installer failed its security check.' }
            throw 'La vérification de sécurité du fichier téléchargé a échoué.'
        }
    }

    $setup = Start-Process -FilePath $installer -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS') -Wait -PassThru
    if ($setup.ExitCode -ne 0) {
        if ($English) { throw "The update installer failed (code $($setup.ExitCode))." }
        throw "L’installation de la mise à jour a échoué (code $($setup.ExitCode))."
    }

    if (Test-Path -LiteralPath $AppPath) {
        Start-Process -FilePath $AppPath
    }
} catch {
    $status = 0
    try { $status = [int]$_.Exception.Response.StatusCode } catch { }
    if ($status -eq 404) {
        if ($English) {
            $message = "No public release was found for $Repository.`n`nCheck that the repository is public and that a release has been published (not left as a draft)."
        } else {
            $message = "Aucune version publique n’a été trouvée pour $Repository.`n`nVérifie que le dépôt est public et qu’une release est publiée (pas en brouillon)."
        }
    } elseif ($English) {
        $message = "The update check failed:`n$($_.Exception.Message)"
    } else {
        $message = "La recherche de mise à jour a échoué :`n$($_.Exception.Message)"
    }
    [void][System.Windows.Forms.MessageBox]::Show($message, $caption, 'OK', 'Error')
    exit 1
}
