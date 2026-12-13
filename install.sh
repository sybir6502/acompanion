#!/bin/sh
# Builds acompanion and adds it to the desktop's menu for the current user.
set -e
cd "$(dirname "$0")"
cargo build --release
data=${XDG_DATA_HOME:-$HOME/.local/share}
bin="$HOME/.local/bin"
install -Dm755 target/release/acompanion "$bin/acompanion"
install -Dm644 assets/acompanion.svg "$data/icons/hicolor/scalable/apps/acompanion.svg"
mkdir -p "$data/applications"
cat > "$data/applications/acompanion.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=acompanion
Comment=Dołącz do sesji nagraniowej recordera w sieci
Icon=acompanion
Exec=pw-jack $bin/acompanion
Terminal=false
Categories=AudioVideo;Audio;
StartupWMClass=acompanion
DESKTOP
gtk-update-icon-cache -q "$data/icons/hicolor" 2>/dev/null || true
update-desktop-database -q "$data/applications" 2>/dev/null || true
echo "Gotowe: acompanion jest w menu programów ($bin/acompanion)."
