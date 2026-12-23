# Redstone NBT

<div align="center">

<img src="assets/redstone-nbt-256.png" alt="Redstone NBT Icon" width="128" height="128" />

### Native, High-Performance Minecraft NBT & World Editor

[![GitHub Release](https://img.shields.io/github/v/release/Raul1x9/RedstoneNBT?color=brightgreen)](https://github.com/Raul1x9/RedstoneNBT/releases)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
[![Core: Rust](https://img.shields.io/badge/Core-Rust-DEA584.svg)](https://www.rust-lang.org/)
[![UI: Qt6 | Swift | WinUI 3](https://img.shields.io/badge/Native%20UI-Qt6%20%7C%20Swift%20%7C%20WinUI%203-0078D4.svg)](#architecture)

</div>

---

## 📖 Overview

**Redstone NBT** is a native, desktop-grade Minecraft NBT and world editor inspired by Justin Aquadro's classic **NBTExplorer**. Powered by a shared **Rust** core engine paired with true native OS interfaces—**Qt6** on Linux, **Swift / AppKit** on macOS, and **WinUI 3** on Windows—it starts almost instantly, uses minimal RAM, and requires no external `.NET` or JVM runtime.

Full-era Minecraft format support:
- **Java Edition:** Alpha / Beta / McRegion through **26.4.1** (`.mca`, `.mcr`, `.mcc` external chunks, LZ4 compression type 4, `.dat`, `.nbt`, `.schematic`, `.schem`, `.litematic`, Cubic Chunks).
- **Bedrock Edition:** Legacy Pocket Edition through **26.70 / 26.71** (`level.dat` with lossless 8-byte header preservation, `.mcstructure`, and **LevelDB `db/`** world editing).

---

## 📸 Screenshots

<div align="center">

### Multi-View Editing: NBT Tags, Region Chunks (.mca), and World Folders
<img src="docs/images/screenshot_multiview.png" alt="Redstone NBT Multi-view Editing" width="95%" />

<br/><br/>

### Sleek Dark Theme & Drag-and-Drop Drop Zone
<img src="docs/images/screenshot_empty_dropzone.png" alt="Redstone NBT Drag and Drop Zone" width="95%" />

</div>

---

## ✨ Key Features

- ⚡ **Native Rust Core:** Instant cold start, tiny executables (~2.3 MB), atomic saves (prevents `level.dat` corruption), and streaming search that scans entire Anvil/Bedrock worlds without expanding every chunk into RAM.
- 🖥️ **True Native UI per OS:** Qt6 Widgets on Linux (`x64` & `arm64`, Wayland & X11), Swift + AppKit on macOS (separate Apple Silicon `arm64` & Intel `x64` builds, macOS 12 Monterey through Tahoe 26 / 27), and C++/WinRT WinUI 3 on Windows 10/11 (`x64` & `ARM64`).
- 🗂️ **4 Sort Modes:** *Group Containers First* (classic NBTExplorer default: Compounds → Lists → Scalars → Arrays), *Alphabetical (Natural Sort)*, *By Tag Type*, and *File Order* — re-sorting in place without losing unsaved edits.
- ✏️ **In-Place Inline Value Editing:** Click any scalar value (or press `Enter` / `Ctrl+E`) to edit directly inline; dedicated array editor for Byte (with `0xNN` hex), Int, Long, and Short arrays.
- 📋 **Cross-Window Clipboard & Reordering:** Full Cut/Copy/Paste with automatic `(Copy N)` deduplication and list reordering (`Ctrl+Up` / `Ctrl+Down`).
- 📥 **Drag & Drop + Double-Click Associations:** Drop single or multiple files/folders anywhere on the window, or open directly from your OS file manager.
- 🔍 **Streaming Search:** Case-insensitive search across open files, `.mca` chunks, and Bedrock LevelDB databases with an on-demand results panel that auto-expands straight to the match.

---

## 🗂️ Supported Data Formats

| Format | Extensions / Folder | Description |
|---|---|---|
| **Java Region Files** | `.mca`, `.mcr`, `.mcc` | Anvil & McRegion chunks (`region/`, `entities/`, `poi/`), GZip (1), Zlib (2), Uncompressed (3), **LZ4 (4)**, external `.mcc` overflow chunks |
| **Cubic Chunks Regions** | `r2.<x>.<y>.<z>.mca`/`.mcr` | Legacy modded Cubic Chunks region files |
| **Java NBT Data Files** | `.dat`, `.dat_old`, `.dat_mcr` | `level.dat`, player data, maps, scoreboards, raids, Java Modified UTF-8 strings |
| **Structures & Schematics** | `.nbt`, `.schematic`, `.schem`, `.litematic` | Vanilla structures, MCEdit, WorldEdit, Sponge v1–v3, Litematica |
| **Bedrock Structures & Data** | `.mcstructure`, `level.dat`, `level.dat_old` | Little-Endian NBT with lossless 8-byte `level.dat` header preservation |
| **Bedrock World Databases** | `db/` (LevelDB) | Direct editing of `~local_player`, `player_server_*`, `actorprefix*`, `scoreboard`, `map_*`, and chunk BlockEntities (Zlib / ZlibRaw / Snappy) |

---

## ⌨️ Keyboard Shortcuts

| Shortcut (Linux / Windows) | macOS | Action |
|---|---|---|
| `Ctrl + N` | `⌘ + N` | **New NBT File** |
| `Ctrl + O` | `⌘ + O` | **Open File** |
| `Ctrl + Shift + O` | `⇧ + ⌘ + O` | **Open Folder** |
| `Ctrl + W` | `⌘ + W` | **Close Selected Root** |
| `Ctrl + S` | `⌘ + S` | **Save All** |
| `Ctrl + Shift + S` | `⇧ + ⌘ + S` | **Save As** |
| `F5` | `⇧ + ⌘ + R` | **Refresh** |
| `Ctrl + E` / `Enter` | `⌘ + E` / `Return` | **Edit Value** |
| `Ctrl + R` / `F2` | `⌘ + R` | **Rename** |
| `Delete` | `⌫` | **Delete** |
| `Ctrl + X` / `C` / `V` | `⌘ + X` / `C` / `V` | **Cut / Copy / Paste** |
| `Ctrl + Up` / `Down` | `⌘ + ↑` / `↓` | **Reorder List Item** |
| `Ctrl + F` | `⌘ + F` | **Find** |
| `F3` | `⌘ + G` | **Find Next** |

---

## 🏗️ Architecture

```text
RedstoneNBT/
├── core/             # Shared Rust engine (NBT BE/LE/MUTF-8, LZ4, Anvil/McRegion/.mcc, Bedrock LevelDB, Tree, Search)
├── core-ffi/         # Safe Rust↔C++ CXX bridge (Linux Qt6)
├── core-capi/        # C ABI staticlib bridge (macOS Swift & Windows WinUI 3)
├── linux-qt/         # Native Linux UI (C++20 + Qt6 Widgets)
├── macos-swift/      # Native macOS 12+ UI (Swift + AppKit, separate arm64 & x64 builds)
├── windows-winui/    # Native Windows UI (C++20 + WinUI 3 + Inno Setup installer)
├── assets/           # Shared icons (.png, .ico, .icns)
└── net.old/          # Archived legacy .NET 10 + Avalonia v1.0.2 implementation
```

---

## 🚀 Installation & Downloads

Pre-built native packages are available on the [GitHub Releases Page](https://github.com/Raul1x9/RedstoneNBT/releases) and via [GitHub Actions Artifacts](https://github.com/Raul1x9/RedstoneNBT/actions).

### 🐧 Linux (Qt6 — x64 & ARM64)
Download `redstone-nbt-2.0.0-linux-x64-qt6.tar.gz` (or `linux-arm64-qt6.tar.gz`), extract, and run:
```bash
tar -xzf redstone-nbt-2.0.0-linux-x64-qt6.tar.gz
./redstone-nbt
```
*(Requires system `qt6-base` / `libqt6widgets6`.)*

### 🍎 macOS (Apple Silicon `arm64` & Intel `x64`, macOS 12+)
Download the build for your Mac:
- **Apple Silicon (M1 / M2 / M3 / M4):** `redstone-nbt-2.0.0-macos-arm64.tar.gz` (or `.zip`)
- **Intel Mac:** `redstone-nbt-2.0.0-macos-x64.tar.gz` (or `.zip`)

Extract `Redstone NBT.app` and drag it to `/Applications`.

> [!NOTE]
> **First-Time Launch on macOS (Gatekeeper):**
> Because Redstone NBT is open-source and not signed with a paid Apple Developer ID, run once in Terminal after moving to `/Applications`:
> ```bash
> xattr -dr com.apple.quarantine "/Applications/Redstone NBT.app"
> ```
> Or **Control-click** `Redstone NBT.app` → **Open**.

### 🪟 Windows (10 / 11 — x64 & ARM64)
- **Installer (Recommended):** Run `redstone-nbt-2.0.0-win-x64-setup.exe` (or `arm64-setup.exe`). Supports per-user installation with no admin rights required and optional file associations for `.nbt`, `.mca`, `.mcr`, `.schematic`, `.schem`, `.litematic`, `.mcstructure`, and `.dat`.
- **Portable:** Extract `redstone-nbt-2.0.0-win-x64-portable.zip` and run `RedstoneNBT.exe`.

---

## 🛠️ Building from Source

### Rust Core Tests (All Platforms)
```bash
cargo test -p redstone-nbt-core
```

### Linux (Qt6 + CMake)
```bash
cmake -S linux-qt -B linux-qt/build -DCMAKE_BUILD_TYPE=Release
cmake --build linux-qt/build -j$(nproc)
./linux-qt/build/redstone-nbt-qt
```

### macOS (Swift + AppKit, macOS 12+)
Requires Xcode Command Line Tools and the Rust target (`aarch64-apple-darwin` or `x86_64-apple-darwin`):
```bash
./macos-swift/build_macos_app.sh --arch arm64   # Apple Silicon
./macos-swift/build_macos_app.sh --arch x64     # Intel
open "macos-swift/build/arm64/Redstone NBT.app"
```

### Windows (WinUI 3 + Inno Setup)
Requires Visual Studio Build Tools (C++ Desktop + Windows App SDK), Rust, and Inno Setup 6:
```powershell
.\windows-winui\build_windows_winui.ps1 -Platform x64 -Configuration Release -BuildInstaller
```

*(The archived legacy `.NET 10` / Avalonia v1.0.2 source remains preserved in [`net.old/`](net.old/).)*

---

## 📜 License & Credits

- **Author & Maintainer:** Raul1x9 ([@Raul1x9](https://github.com/Raul1x9)) & Redstone NBT Contributors.
- **Contributing:** See [CONTRIBUTING.md](CONTRIBUTING.md).
- **Original Upstream Author:** Justin Aquadro ([@jaquadro](https://github.com/jaquadro)), creator of [NBTExplorer](https://github.com/jaquadro/NBTExplorer) and [Substrate](https://github.com/jaquadro/Substrate) (MIT).
- **License:** [GNU General Public License v3.0 (GPLv3)](LICENSE).
