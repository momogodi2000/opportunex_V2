#!/usr/bin/env bash
# Usage : sauvegarde.sh <base dons.db> <dossier> <fichier de phrase secrète>
set -euo pipefail
base=$1; dossier=$2; secret=$3
umask 077
mkdir -p "$dossier"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
sqlite3 "$base" ".backup '$tmp/dons.db'"
[ "$(sqlite3 "$tmp/dons.db" 'PRAGMA integrity_check')" = ok ]
sortie="$dossier/dons-$(date -u +%Y%m%dT%H%M%SZ).db.gpg"
gpg --batch --quiet --pinentry-mode loopback --passphrase-file "$secret" --symmetric --cipher-algo AES256 -o "$sortie" "$tmp/dons.db"
sha256sum "$sortie" > "$sortie.sha256"
find "$dossier" -name 'dons-*.gpg*' -mtime +30 -delete
echo "$sortie"
