#!/usr/bin/env bash
# Installe Trophy Loader pour l'utilisateur courant (Linux, sans sudo).
#   ./install.sh              compile et installe / met à jour
#   ./install.sh --uninstall  désinstalle (les mods et réglages sont conservés)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

id=trophy-loader
bin="$HOME/.local/bin/$id"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
desktop="$data/applications/$id.desktop"
png="$data/icons/hicolor/512x512/apps/$id.png"
svg="$data/icons/hicolor/scalable/apps/$id.svg"

refresh() {
    update-desktop-database "$data/applications" 2>/dev/null || true
    gtk-update-icon-cache -qtf "$data/icons/hicolor" 2>/dev/null || true
}

case "${1:-}" in
    --uninstall)
        rm -f "$bin" "$desktop" "$png" "$svg"
        refresh
        echo "Trophy Loader désinstallé."
        exit ;;
    "") ;;
    *) echo "Usage : $0 [--uninstall]" >&2; exit 2 ;;
esac

cargo build --release --locked
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/$id" "$bin"
install -Dm644 assets/icon.png "$png"
install -Dm644 assets/icon.svg "$svg"
install -Dm644 "assets/$id.desktop" "$desktop"
# Chemin absolu : le lanceur n'a pas forcément ~/.local/bin dans son PATH.
sed -i "s|^Exec=.*|Exec=\"$bin\"|" "$desktop"
refresh
echo "Trophy Loader installé : $bin"
