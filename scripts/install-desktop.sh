#!/bin/sh
# 安装系统桌面图标与启动器条目（Linux XDG）。
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
APP_ID=baguabazi
BIN="$ROOT/target/debug/baguabazi"
if [ -x "$ROOT/target/release/baguabazi" ]; then
    BIN="$ROOT/target/release/baguabazi"
fi
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON_ROOT="$DATA_HOME/icons/hicolor"

for size in 16 24 32 48 64 128 256 512; do
    dest="$ICON_ROOT/${size}x${size}/apps"
    mkdir -p "$dest"
    cp "$ROOT/assets/icons/${size}x${size}.png" "$dest/$APP_ID.png"
done
mkdir -p "$ICON_ROOT/scalable/apps"
cp "$ROOT/assets/icon.svg" "$ICON_ROOT/scalable/apps/$APP_ID.svg"

mkdir -p "$DATA_HOME/applications"
cat > "$DATA_HOME/applications/$APP_ID.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=八卦八字
Name[en]=Bagua Bazi
Comment=八字排盘引擎与传统文化批语库
Exec=$BIN gui
Path=$ROOT
Icon=$APP_ID
Terminal=false
Categories=Utility;
StartupWMClass=$APP_ID
StartupNotify=true
EOF

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$DATA_HOME/applications" >/dev/null 2>&1 || true
fi
echo "已安装系统图标与桌面入口：$DATA_HOME/applications/$APP_ID.desktop"
