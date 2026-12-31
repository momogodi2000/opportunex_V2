# Construit l'installateur Windows. Il n'est signé que si un certificat est configuré
# (voir docs/install/signing.md) ; sinon il sort non signé, et le script le dit.
#   OPX_SIGN_COMMAND              JSON {"cmd": "...", "args": ["...", "%1"]} (jeton ou service en ligne)
#   OPX_SIGN_THUMBPRINT           empreinte d'un certificat du magasin Windows de l'utilisateur
#   WINDOWS_CERTIFICATE           fichier .pfx en base64, avec WINDOWS_CERTIFICATE_PASSWORD
#   OPX_SIGN_TIMESTAMP_URL        horodatage RFC 3161 (obligatoire avec les deux derniers modes)
# -DryRun affiche le réglage de signature retenu sans rien construire.
param([switch]$DryRun)
$ErrorActionPreference = 'Stop'
$app = Join-Path $PSScriptRoot '..\apps\bureau-mobile'
$windows = $null
$imported = $null

if ($env:OPX_SIGN_COMMAND) {
    $command = $env:OPX_SIGN_COMMAND | ConvertFrom-Json
    if (-not $command.cmd -or $command.args -notcontains '%1') { throw 'OPX_SIGN_COMMAND doit contenir cmd et un argument %1.' }
    $windows = @{ signCommand = @{ cmd = $command.cmd; args = @($command.args) } }
} elseif ($env:OPX_SIGN_THUMBPRINT -or $env:WINDOWS_CERTIFICATE) {
    if (-not $env:OPX_SIGN_TIMESTAMP_URL) { throw 'OPX_SIGN_TIMESTAMP_URL manque.' }
    $thumbprint = $env:OPX_SIGN_THUMBPRINT
    if (-not $thumbprint -and -not $DryRun) {
        $pfx = Join-Path ([IO.Path]::GetTempPath()) "opx-$([guid]::NewGuid()).pfx"
        try {
            [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:WINDOWS_CERTIFICATE))
            $password = ConvertTo-SecureString $env:WINDOWS_CERTIFICATE_PASSWORD -AsPlainText -Force
            $imported = Import-PfxCertificate -FilePath $pfx -CertStoreLocation Cert:\CurrentUser\My -Password $password |
                Where-Object HasPrivateKey | Select-Object -First 1
        } finally {
            if (Test-Path $pfx) { Remove-Item $pfx -Force }
        }
        $thumbprint = $imported.Thumbprint
    }
    $windows = @{ certificateThumbprint = "$thumbprint"; digestAlgorithm = 'sha256'; timestampUrl = $env:OPX_SIGN_TIMESTAMP_URL; tsp = $true }
}

$arguments = @('tauri', 'build', '--bundles', 'nsis')
$config = $null
if ($windows) {
    $json = @{ bundle = @{ windows = $windows } } | ConvertTo-Json -Depth 6
    if ($DryRun) { $json; return }
    $config = Join-Path ([IO.Path]::GetTempPath()) "opx-sign-$([guid]::NewGuid()).json"
    [IO.File]::WriteAllText($config, $json)
    $arguments += @('--config', $config)
} else {
    Write-Host 'Aucun certificat configuré : installateur NON SIGNÉ.'
    if ($DryRun) { return }
}

try {
    Push-Location $app
    # Windows PowerShell prend la sortie d'erreur normale de cargo pour une erreur :
    # seul le code de retour compte ici.
    $ErrorActionPreference = 'Continue'
    & npx @arguments
    $ErrorActionPreference = 'Stop'
    if ($LASTEXITCODE -ne 0) { throw "tauri build a échoué ($LASTEXITCODE)." }
    if ($windows) {
        $setup = Get-ChildItem (Join-Path $PSScriptRoot '..\target\release\bundle\nsis\*-setup.exe') |
            Sort-Object LastWriteTime | Select-Object -Last 1
        $status = (Get-AuthenticodeSignature $setup.FullName).Status
        if ($status -ne 'Valid') { throw "Signature de l'installateur non valide : $status" }
        Write-Host "Installateur signé et vérifié : $($setup.Name)"
    }
} finally {
    Pop-Location
    if ($config -and (Test-Path $config)) { Remove-Item $config -Force }
    if ($imported) { Remove-Item "Cert:\CurrentUser\My\$($imported.Thumbprint)" -Force }
}
