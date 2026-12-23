param(
    [ValidateSet("x64", "ARM64")]
    [string]$Platform = "x64",
    [ValidateSet("Release", "Debug")]
    [string]$Configuration = "Release",
    [string]$Version = "2.0.0",
    [switch]$BuildInstaller
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$NativeDir = Split-Path -Parent $ScriptDir
$RustTarget = if ($Platform -eq "ARM64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
$ArchSuffix = if ($Platform -eq "ARM64") { "arm64" } else { "x64" }

Write-Host "=== [1/4] Building Rust redstone-nbt-capi ($RustTarget) ==="
Push-Location $NativeDir
rustup target add $RustTarget
if ($LASTEXITCODE -ne 0) { throw "rustup target add failed with exit code $LASTEXITCODE" }
cargo build --release -p redstone-nbt-capi --target $RustTarget
if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
Pop-Location

Write-Host "=== [2/4] Restoring NuGet PackageReferences (Windows App SDK + C++/WinRT) ==="
Push-Location $ScriptDir
msbuild RedstoneNBT.vcxproj /t:Restore /p:Configuration=$Configuration /p:Platform=$Platform /p:RestorePackagesConfig=false
if ($LASTEXITCODE -ne 0) { throw "msbuild restore failed with exit code $LASTEXITCODE" }

Write-Host "=== [3/4] Building WinUI 3 Native App ($Configuration | $Platform) ==="
$SdkIncludeRoot = "${env:ProgramFiles(x86)}\Windows Kits\10\Include"
if (Test-Path $SdkIncludeRoot) {
    $Sdks = Get-ChildItem -Path $SdkIncludeRoot -Directory | Where-Object { $_.Name -like "10.*" } | Select-Object -ExpandProperty Name
    Write-Host "Detected Windows SDKs: $($Sdks -join ', ')"
}

msbuild RedstoneNBT.vcxproj /p:Configuration=$Configuration /p:Platform=$Platform /m
if ($LASTEXITCODE -ne 0) { throw "msbuild failed with exit code $LASTEXITCODE" }

$BuildBase = Join-Path $ScriptDir "$Platform\$Configuration"
$ExeFile = Get-ChildItem -Path $BuildBase -Filter "RedstoneNBT.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $ExeFile) {
    throw "MSBuild succeeded but RedstoneNBT.exe was not found under $BuildBase"
}
$OutDir = $ExeFile.DirectoryName
Write-Host "Located WinUI 3 output directory: $OutDir"

$DistDir = Join-Path $ScriptDir "dist"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

$ZipPath = Join-Path $DistDir "redstone-nbt-$Version-win-$ArchSuffix-portable.zip"
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
Compress-Archive -Path "$OutDir\*" -DestinationPath $ZipPath
Write-Host "Portable archive created: $ZipPath"

if ($BuildInstaller) {
    Write-Host "=== [4/4] Building Inno Setup Installer (.exe) ==="
    $Iscc = Get-Command iscc -ErrorAction SilentlyContinue
    if (-not $Iscc) {
        $DefaultIscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
        if (Test-Path $DefaultIscc) {
            $IsccPath = $DefaultIscc
        } else {
            throw "Inno Setup 6 (iscc.exe) not found. Install Inno Setup 6 or run on GitHub Actions windows-latest."
        }
    } else {
        $IsccPath = $Iscc.Source
    }

    & $IsccPath "/DAppVersion=$Version" "/DPlatform=$Platform" "/DSourceDir=$OutDir" "/DOutputDir=$DistDir" (Join-Path $ScriptDir "installer.iss")
    if ($LASTEXITCODE -ne 0) { throw "iscc failed with exit code $LASTEXITCODE" }
    Write-Host "Installer created in: $DistDir"
}

Pop-Location
Write-Host "Build complete!"
