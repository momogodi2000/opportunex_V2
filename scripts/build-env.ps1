# Dot-source before building on Windows:  . .\scripts\build-env.ps1
# Puts cargo on PATH and checks for the native Perl that the vendored OpenSSL
# (SQLCipher) needs. Git's own Perl does not work: it writes Unix-style paths.
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

if (-not (Get-Command perl -ErrorAction SilentlyContinue)) {
    $strawberry = 'C:\Strawberry\perl\bin'
    if (-not (Test-Path "$strawberry\perl.exe")) {
        throw 'Perl not found. Install it with: winget install StrawberryPerl.StrawberryPerl'
    }
    $env:PATH = "$strawberry;$env:PATH"
}
