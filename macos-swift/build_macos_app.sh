#!/usr/bin/env bash
set -euo pipefail

# Builds a single-architecture native Redstone NBT.app targeting macOS 12.0+ (Monterey -> Tahoe 26 / 27).
# Usage:
#   ./macos-swift/build_macos_app.sh --arch arm64   # Apple Silicon (M1/M2/M3/M4)
#   ./macos-swift/build_macos_app.sh --arch x64     # Intel (x86_64)
# Requires only macOS Command Line Tools (swiftc, codesign) + rustup.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
NATIVE_DIR="${REPO_ROOT}"
VERSION="2.0.0"

HOST_ARCH="$(uname -m)"
ARCH=""
if [[ "${1:-}" == "--arch" && -n "${2:-}" ]]; then
    ARCH="$2"
elif [[ -n "${1:-}" && "${1:-}" != "--arch" ]]; then
    ARCH="$1"
else
    if [[ "${HOST_ARCH}" == "arm64" ]]; then
        ARCH="arm64"
    else
        ARCH="x64"
    fi
fi

case "${ARCH}" in
    arm64|aarch64)
        ARCH="arm64"
        RUST_TARGET="aarch64-apple-darwin"
        SWIFT_TARGET="arm64-apple-macos12.0"
        ;;
    x64|x86_64)
        ARCH="x64"
        RUST_TARGET="x86_64-apple-darwin"
        SWIFT_TARGET="x86_64-apple-macos12.0"
        ;;
    *)
        echo "Unsupported arch '${ARCH}'. Use 'arm64' (Apple Silicon) or 'x64' (Intel)." >&2
        exit 1
        ;;
esac

export PATH="$HOME/.cargo/bin:$PATH"
export MACOSX_DEPLOYMENT_TARGET="12.0"

echo "=== [1/3] Building Rust redstone-nbt-capi (${RUST_TARGET}) ==="
cd "${NATIVE_DIR}"
cargo build --release -p redstone-nbt-capi --target "${RUST_TARGET}"

OUT_BUILD="${SCRIPT_DIR}/build/${ARCH}"
APP_DIR="${OUT_BUILD}/Redstone NBT.app"
rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS"
mkdir -p "${APP_DIR}/Contents/Resources/Icons"

SWIFT_SOURCES=(
    "${SCRIPT_DIR}/Sources/RedstoneNBT/RustBridge.swift"
    "${SCRIPT_DIR}/Sources/RedstoneNBT/Icons.swift"
    "${SCRIPT_DIR}/Sources/RedstoneNBT/Dialogs.swift"
    "${SCRIPT_DIR}/Sources/RedstoneNBT/MainWindowController.swift"
    "${SCRIPT_DIR}/Sources/RedstoneNBT/main.swift"
)
HEADER="${NATIVE_DIR}/core-capi/include/redstone_nbt_capi.h"

echo "=== [2/3] Compiling Swift + AppKit (${SWIFT_TARGET}) ==="
swiftc -O -whole-module-optimization \
    -target "${SWIFT_TARGET}" \
    -import-objc-header "${HEADER}" \
    "${SWIFT_SOURCES[@]}" \
    -L"${NATIVE_DIR}/target/${RUST_TARGET}/release" \
    -lredstone_nbt_capi \
    -framework AppKit -framework Foundation \
    -o "${APP_DIR}/Contents/MacOS/RedstoneNBT"
chmod +x "${APP_DIR}/Contents/MacOS/RedstoneNBT"

echo "=== [3/3] Assembling Redstone NBT.app (${ARCH}) ==="
# Copy macOS .icns and all 16x16/256x256 pixel-art PNG icons
cp "${REPO_ROOT}/assets/redstone-nbt.icns" "${APP_DIR}/Contents/Resources/redstone-nbt.icns"
cp "${REPO_ROOT}/assets/"*.png "${APP_DIR}/Contents/Resources/Icons/"

cat <<EOF > "${APP_DIR}/Contents/Info.plist"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>RedstoneNBT</string>
    <key>CFBundleIdentifier</key>
    <string>io.github.raul1x9.redstonenbt</string>
    <key>CFBundleName</key>
    <string>Redstone NBT</string>
    <key>CFBundleDisplayName</key>
    <string>Redstone NBT</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleSignature</key>
    <string>????</string>
    <key>CFBundleIconFile</key>
    <string>redstone-nbt.icns</string>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key>
            <string>Minecraft NBT / Region File</string>
            <key>CFBundleTypeRole</key>
            <string>Editor</string>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>dat</string>
                <string>nbt</string>
                <string>mca</string>
                <string>mcr</string>
                <string>schematic</string>
                <string>schem</string>
                <string>litematic</string>
                <string>mcstructure</string>
            </array>
        </dict>
    </array>
</dict>
</plist>
EOF

# Ad-hoc sign so Apple Silicon (arm64) & modern macOS run cleanly after clearing quarantine
codesign --force --deep --sign - "${APP_DIR}"

echo "=== Build Complete (${ARCH}) ==="
file "${APP_DIR}/Contents/MacOS/RedstoneNBT"
du -sh "${APP_DIR}"
ls -lh "${APP_DIR}/Contents/MacOS/RedstoneNBT"
