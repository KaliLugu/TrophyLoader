#!/usr/bin/env bash
# Construit ttml/dinput8.dll, le modloader en jeu, que Trophy Loader intègre et pose à côté de TT3.exe.
#   bash ttml/construire.sh
# Demande rust-src (pacman -S rust-src, même version que rustc) et lld-link (paquet lld).
set -euo pipefail
D=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
(cd "$D" && RUSTC_BOOTSTRAP=1 cargo build --release)
cp "$D/target/x86_64-pc-windows-msvc/release/ttml.dll" "$D/dinput8.dll"
ls -l "$D/dinput8.dll"
