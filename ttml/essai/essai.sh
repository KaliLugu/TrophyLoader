#!/usr/bin/env bash
# Essai du modloader sous wine, sans le jeu : faux TT3.exe (jeu.c) et deux mods d'essai.
#   bash ttml/essai/essai.sh        (après ttml/construire.sh)
# Demande wine et mingw-w64 (MINGW : dossier d'une installation extraite, comme out/outils/mingw).
set -euo pipefail
D=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
W=${TMPDIR:-/tmp}/ttml-essai
CC=x86_64-w64-mingw32-gcc
if ! command -v $CC >/dev/null; then
    [ -n "${MINGW:-}" ] || { echo "mingw-w64 introuvable : MINGW=/chemin/vers/mingw" >&2; exit 1; }
    export PATH="$MINGW/usr/bin:$PATH" LD_LIBRARY_PATH="$MINGW/usr/lib/x86_64-linux-gnu"
    CC=x86_64-w64-mingw32-gcc-win32
fi
rm -rf "$W"; mkdir -p "$W/ttml/mods/essai/natif" "$W/ttml/mods/echec/natif" "$W/ttml/mods/autre_build/natif"
$CC -O1 -o "$W/jeu.exe" "$D/jeu.c" -ld3d11
$CC -O1 -shared -o "$W/ttml/mods/essai/natif/essai.dll" "$D/mod_essai.c"
$CC -O1 -shared -o "$W/ttml/mods/echec/natif/echec.dll" "$D/mod_echec.c"
cp "$D/../dinput8.dll" "$W/"
cat > "$W/ttml/mods.txt" <<'TXT'
ttml 1
mod essai
format 2
modifie jeu.exe
dll 1 0 natif/essai.dll
option vitesse 90
option texte deux mots\net une ligne
fin
mod echec
format 2
modifie jeu.exe
dll 1 0 natif/echec.dll
fin
mod autre_build
format 2
build 12345678-1000
dll 1 0 natif/absente.dll
fin
TXT
export WINEPREFIX=${WINEPREFIX:-$W/prefixe} WINEDEBUG=-all WINEDLLOVERRIDES="dinput8=n,b"
(cd "$W" && wine jeu.exe)
echo "--- ttml/ttml.log"
cat "$W/ttml/ttml.log"
