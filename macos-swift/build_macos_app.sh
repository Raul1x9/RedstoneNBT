#!/usr/bin/env bash
set -euo pipefail

# Builds native Universal 2 (arm64 + x86_64) Redstone NBT.app targeting macOS 12.0+ (Monterey -> Tahoe 26 / 27)
# Requires only macOS Command Line Tools (swiftc, lipo, codesign) + rustup (x86_64-apple-darwin & aarch64-apple-darwin).

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
NATIVE_DIR="${REPO_ROOT}"
VERSION="2.0.0"

export PATH="$HOME/.cargo/bin:$PATH"
export MACOSX_DEPLOYMENT_TARGET="12.0"

echo "=== [1/4] Building Rust redstone-nbt-capi for x86_64 and arm64 ==="
cd "${NATIVE_DIR}"
cargo build --release -p redstone-nbt-capi --target x86_64-apple-darwin
cargo build --release -p redstone-nbt-capi --target aarch64-apple-darwin

OUT_BUILD="${SCRIPT_DIR}/build"
mkdir -p "${OUT_BUILD}"

SWIFT_SOURCES=(
    "${SCRIPT_DIR}/Sources/RedstoneNBT/RustBridge.swift"
    "${SCRIPT_DIR}/Sources/RedstoneNBT/Icons.swift"
    "${SCRIPT_DIR}/Sources/RedstoneNBT/Dialogs.swift"
    "${SCRIPT_DIR}/Sources/RedstoneNBT/MainWindowController.swift"
    "${SCRIPT_DIR}/Sources/RedstoneNBT/main.swift"
)
HEADER="${NATIVE_DIR}/core-capi/include/redstone_nbt_capi.h"

echo "=== [2/4] Compiling Swift + AppKit for x86_64-apple-macos12.0 ==="
swiftc -O -whole-module-optimization \
    -target x86_64-apple-macos12.0 \
    -import-objc-header "${HEADER}" \
    "${SWIFT_SOURCES[@]}" \
    -L"${NATIVE_DIR}/target/x86_64-apple-darwin/release" \
    -lredstone_nbt_capi \
    -framework AppKit -framework Foundation \
    -o "${OUT_BUILD}/RedstoneNBT-x86_64"

echo "=== [3/4] Compiling Swift + AppKit for arm64-apple-macos12.0 ==="
swiftc -O -whole-module-optimization \
    -target arm64-apple-macos12.0 \
    -import-objc-header "${HEADER}" \
    "${SWIFT_SOURCES[@]}" \
    -L"${NATIVE_DIR}/target/aarch64-apple-darwin/release" \
    -lredstone_nbt_capi \
    -framework AppKit -framework Foundation \
    -o "${OUT_BUILD}/RedstoneNBT-arm64"

echo "=== [4/4] Assembling Universal 2 Redstone NBT.app Bundle ==="
APP_DIR="${OUT_BUILD}/Redstone NBT.app"
rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS"
mkdir -p "${APP_DIR}/Contents/Resources/Icons"

lipo -create \
    "${OUT_BUILD}/RedstoneNBT-x86_64" \
    "${OUT_BUILD}/RedstoneNBT-arm64" \
    -output "${APP_DIR}/Contents/MacOS/RedstoneNBT"
chmod +x "${APP_DIR}/Contents/MacOS/RedstoneNBT"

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

echo "=== Build Complete ==="
file "${APP_DIR}/Contents/MacOS/RedstoneNBT"
du -sh "${APP_DIR}"
ls -lh "${OUT_BUILD}/RedstoneNBT-x86_64" "${OUT_BUILD}/RedstoneNBT-arm64" "${APP_DIR}/Contents/MacOS/RedstoneNBT"
