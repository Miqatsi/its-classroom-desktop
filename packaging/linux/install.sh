#!/usr/bin/env sh
# Pasang ITS Classroom untuk user ini (tanpa sudo):
#   binary  -> ~/.local/bin/its-classroom
#   ikon    -> ~/.local/share/icons/hicolor/512x512/apps/its-classroom.png
#   menu    -> ~/.local/share/applications/its-classroom.desktop
# Hapus lagi dengan: ./install.sh --uninstall
set -e
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
icons="$HOME/.local/share/icons/hicolor/512x512/apps"
apps="$HOME/.local/share/applications"

if [ "$1" = "--uninstall" ]; then
    rm -f "$bin/its-classroom" "$icons/its-classroom.png" "$apps/its-classroom.desktop"
    echo "ITS Classroom dihapus. Data di ~/.config/its-classroom dan ~/.local/share/its-classroom tidak disentuh."
    exit 0
fi

mkdir -p "$bin" "$icons" "$apps"
install -m 755 "$here/its-classroom" "$bin/its-classroom"
install -m 644 "$here/its-classroom.png" "$icons/its-classroom.png"
install -m 644 "$here/its-classroom.desktop" "$apps/its-classroom.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true

echo "ITS Classroom terpasang. Buka dari menu aplikasi, atau jalankan: its-classroom"
case ":$PATH:" in *":$bin:"*) ;; *) echo "Catatan: $bin belum ada di PATH." ;; esac
