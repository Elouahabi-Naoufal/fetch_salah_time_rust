#!/usr/bin/env bash
# Build a self-contained AppImage for Salah Times (Rust).
# Requires: cargo, appimagetool (or appimagetool-x86_64.AppImage next to this script).
set -euo pipefail

cd "$(dirname "$(readlink -f "${0}")")"

APP_NAME="SalahTimes"
BIN_NAME="fetch_salah_time"
APP_DIR="dist/${APP_NAME}.AppDir"
OUT="dist/${APP_NAME}-x86_64.AppImage"

echo "==> Building release binary..."
cargo build --release

echo "==> Preparing AppDir..."
rm -rf "${APP_DIR}" "${OUT}"
mkdir -p "${APP_DIR}/usr/bin"
mkdir -p "${APP_DIR}/usr/share/applications"
mkdir -p "${APP_DIR}/usr/share/icons/hicolor/256x256/apps"
mkdir -p "${APP_DIR}/usr/share/icons/hicolor/512x512/apps"

cp "target/release/${BIN_NAME}" "${APP_DIR}/usr/bin/${APP_NAME}"
chmod 755 "${APP_DIR}/usr/bin/${APP_NAME}"

cp assets/salah-times.png "${APP_DIR}/salah-times.png"
cp assets/salah-times.png "${APP_DIR}/usr/share/icons/hicolor/512x512/apps/salah-times.png"
cp assets/salah-times-256.png "${APP_DIR}/usr/share/icons/hicolor/256x256/apps/salah-times.png"
ln -sf salah-times.png "${APP_DIR}/.DirIcon"

cat > "${APP_DIR}/salah-times.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Salah Times
Comment=Modern Prayer Times App
Exec=SalahTimes
Icon=salah-times
Categories=Utility;
Keywords=prayer;islam;salah;times;
StartupNotify=true
DESKTOP
cp "${APP_DIR}/salah-times.desktop" "${APP_DIR}/usr/share/applications/"
desktop-file-validate "${APP_DIR}/salah-times.desktop"

cat > "${APP_DIR}/AppRun" <<'APPRUN'
#!/bin/bash
HERE="$(dirname "$(readlink -f "${0}")")"
exec "${HERE}/usr/bin/SalahTimes" "$@"
APPRUN
chmod 755 "${APP_DIR}/AppRun"

TOOL="appimagetool"
if [ -x "./appimagetool-x86_64.AppImage" ]; then
    TOOL="./appimagetool-x86_64.AppImage"
elif [ -x "/usr/bin/appimagetool" ]; then
    TOOL="/usr/bin/appimagetool"
elif ! command -v appimagetool >/dev/null 2>&1; then
    echo "appimagetool not found" >&2
    exit 1
fi

echo "==> Packaging AppImage..."
if [ "${TOOL}" = "./appimagetool-x86_64.AppImage" ]; then
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "${TOOL}" "${APP_DIR}" "${OUT}"
else
    ARCH=x86_64 "${TOOL}" "${APP_DIR}" "${OUT}"
fi

echo "==> Done: ${OUT}"
ls -lh "${OUT}"
