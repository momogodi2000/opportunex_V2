# Essai des dons sur ce PC : démarre le service de dons avec opportunex-dons\.env et y
# relie l'application. Avec une clé sk_live_, un paiement validé sur la page GeniusPay
# débite réellement de l'argent. Sans adresse HTTPS publique, aucun webhook n'arrive :
# utilisez « Vérifier » dans l'écran Soutenir.
#   .\scripts\dons-local.ps1        (Ctrl+C pour arrêter le service)
$ErrorActionPreference = 'Stop'
$racine = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $racine 'target\debug\opportunex-dons.exe'
if (-not (Test-Path $exe)) { $exe = Join-Path $racine 'release\windows\opportunex-dons.exe' }
if (-not (Test-Path $exe)) { throw 'Service absent. Construisez-le : cargo build -p opportunex-dons' }

$dossier = Join-Path $racine 'opportunex-dons'
$graine = (Select-String -Path "$dossier\.env" -Pattern '^OPX_CLE_RECU=([0-9a-fA-F]{64})\s*$').Matches
if (-not $graine) { throw 'OPX_CLE_RECU absent de opportunex-dons\.env (64 caractères hexadécimaux).' }

$journal = Join-Path $env:TEMP 'opportunex-dons.log'
$service = Start-Process $exe -WorkingDirectory $dossier -PassThru -NoNewWindow -RedirectStandardOutput $journal
try {
    $cle = $null
    foreach ($essai in 1..50) {
        Start-Sleep -Milliseconds 200
        if ($service.HasExited) { throw 'Le service s''est arrêté au démarrage.' }
        $lue = Select-String -Path $journal -Pattern 'OPX_DONS_CLE_PUBLIQUE\)\s*:\s*([0-9a-f]{64})' -ErrorAction SilentlyContinue
        if ($lue) { $cle = $lue.Matches[0].Groups[1].Value; break }
    }
    if (-not $cle) { throw 'Clé publique des reçus introuvable.' }

    $donnees = Join-Path $env:LOCALAPPDATA 'com.monthenetwork.opportunex'
    New-Item -ItemType Directory -Force $donnees | Out-Null
    $reglages = Join-Path $donnees '.env'
    $lignes = @()
    if (Test-Path $reglages) { $lignes = @(Get-Content $reglages | Where-Object { $_ -notmatch '^\s*OPX_DONS_(URL|CLE_PUBLIQUE)\s*=' }) }
    $lignes += 'OPX_DONS_URL=http://127.0.0.1:8090', "OPX_DONS_CLE_PUBLIQUE=$cle"
    [IO.File]::WriteAllLines($reglages, $lignes)

    Write-Host "Service prêt. Application reliée par $reglages."
    Write-Host 'Ouvrez Opportunex, puis Soutenir. Laissez cette fenêtre ouverte.'
    Wait-Process -Id $service.Id
}
finally {
    if (-not $service.HasExited) { Stop-Process -Id $service.Id -Confirm:$false }
}
