#!/usr/bin/env bash
# Usage : restauration.sh <sauvegarde.gpg> <nouveau fichier> <fichier de phrase secrète>
set -euo pipefail
source=$1; cible=$2; secret=$3
[ ! -e "$cible" ] || { echo "Le fichier cible existe déjà" >&2; exit 1; }
sha256sum -c "$source.sha256" --quiet
umask 077
gpg --batch --quiet --pinentry-mode loopback --passphrase-file "$secret" -d -o "$cible" "$source"
[ "$(sqlite3 "$cible" 'PRAGMA integrity_check')" = ok ]
sqlite3 "$cible" "SELECT count(*) || ' dons, ' || coalesce(sum(CASE WHEN state='recu' THEN amount END),0) || ' FCFA reçus' FROM don"
