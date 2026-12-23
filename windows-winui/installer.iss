; Redstone NBT — Inno Setup 6 Installer Script (Windows x64 & ARM64)
; Invoked via:
;   iscc /DAppVersion=2.0.0 /DPlatform=x64 /DSourceDir="x64\Release" /DOutputDir="dist" installer.iss

#ifndef AppVersion
  #define AppVersion "2.0.0"
#endif
#ifndef Platform
  #define Platform "x64"
#endif
#ifndef SourceDir
  #define SourceDir "x64\Release"
#endif
#ifndef OutputDir
  #define OutputDir "dist"
#endif

#if Platform == "ARM64"
  #define ArchAllowed "arm64"
  #define ArchSuffix "arm64"
#else
  #define ArchAllowed "x64compatible"
  #define ArchSuffix "x64"
#endif

#define AppName "Redstone NBT"
#define AppExeName "RedstoneNBT.exe"
#define AppPublisher "Raul1x9"
#define AppURL "https://github.com/Raul1x9/RedstoneNBT"

[Setup]
AppId={{8E3C6C2A-4A9F-4C7D-9B21-7D54E2A9B811}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename=redstone-nbt-{#AppVersion}-win-{#ArchSuffix}-setup
SetupIconFile=..\assets\redstone-nbt.ico
UninstallDisplayIcon={app}\Assets\redstone-nbt.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchAllowed}
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
ChangesAssociations=yes
MinVersion=10.0.17763

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "assocnbt"; Description: "Associate Minecraft NBT & Region files (.nbt, .mca, .mcr, .schematic, .schem, .litematic, .mcstructure)"; GroupDescription: "File Associations:"
Name: "assocdat"; Description: "Also associate .dat files (Minecraft level.dat / playerdata)"; GroupDescription: "File Associations:"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\Assets\redstone-nbt.ico"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\Assets\redstone-nbt.ico"; Tasks: desktopicon

[Registry]
; ProgID definition (HKA writes to HKCU for per-user installs, HKLM for all-users installs)
Root: HKA; Subkey: "Software\Classes\RedstoneNBT.File"; ValueType: string; ValueName: ""; ValueData: "Minecraft NBT / Region File"; Flags: uninsdeletekey; Tasks: assocnbt assocdat
Root: HKA; Subkey: "Software\Classes\RedstoneNBT.File\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Assets\redstone-nbt.ico,0"; Tasks: assocnbt assocdat
Root: HKA; Subkey: "Software\Classes\RedstoneNBT.File\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"" ""%1"""; Tasks: assocnbt assocdat

; Always register in OpenWithProgids for .dat so "Open with -> Redstone NBT" is available without hijacking .dat
Root: HKA; Subkey: "Software\Classes\.dat\OpenWithProgids"; ValueType: string; ValueName: "RedstoneNBT.File"; ValueData: ""; Flags: uninsdeletevalue

; Primary Minecraft extensions
Root: HKA; Subkey: "Software\Classes\.nbt"; ValueType: string; ValueName: ""; ValueData: "RedstoneNBT.File"; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.nbt\OpenWithProgids"; ValueType: string; ValueName: "RedstoneNBT.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.mca"; ValueType: string; ValueName: ""; ValueData: "RedstoneNBT.File"; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.mca\OpenWithProgids"; ValueType: string; ValueName: "RedstoneNBT.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.mcr"; ValueType: string; ValueName: ""; ValueData: "RedstoneNBT.File"; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.mcr\OpenWithProgids"; ValueType: string; ValueName: "RedstoneNBT.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.schematic"; ValueType: string; ValueName: ""; ValueData: "RedstoneNBT.File"; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.schematic\OpenWithProgids"; ValueType: string; ValueName: "RedstoneNBT.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.schem"; ValueType: string; ValueName: ""; ValueData: "RedstoneNBT.File"; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.schem\OpenWithProgids"; ValueType: string; ValueName: "RedstoneNBT.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.litematic"; ValueType: string; ValueName: ""; ValueData: "RedstoneNBT.File"; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.litematic\OpenWithProgids"; ValueType: string; ValueName: "RedstoneNBT.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.mcstructure"; ValueType: string; ValueName: ""; ValueData: "RedstoneNBT.File"; Flags: uninsdeletevalue; Tasks: assocnbt
Root: HKA; Subkey: "Software\Classes\.mcstructure\OpenWithProgids"; ValueType: string; ValueName: "RedstoneNBT.File"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assocnbt

; Optional direct .dat association
Root: HKA; Subkey: "Software\Classes\.dat"; ValueType: string; ValueName: ""; ValueData: "RedstoneNBT.File"; Flags: uninsdeletevalue; Tasks: assocdat

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
