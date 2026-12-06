; CadCraft's Windows setup wizard (Inno Setup 6). Built by packaging/windows/package.sh when ISCC is available; the
; portable zip is the artifact that always exists. SetupIconFile is deliberately not set: the icon is a PNG-in-ICO,
; which the shell and shortcuts read, while Inno's compile-time icon reader is version-dependent.
#ifndef MyVersion
  #define MyVersion "0.0.0"
#endif
#ifndef MySourceDir
  #define MySourceDir "."
#endif

[Setup]
AppId={{6D9B6F0E-3D6A-4F5B-9F2C-6C0E0B7A9C11}
AppName=CadCraft
AppVersion={#MyVersion}
AppPublisher=CadCraft
AppPublisherURL=https://github.com/getcadcraft/cadcraft-rust
DefaultDirName={autopf}\CadCraft
DefaultGroupName=CadCraft
DisableProgramGroupPage=yes
OutputDir={#SourcePath}\..\..\dist
OutputBaseFilename=cadcraft-{#MyVersion}-windows-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayName=CadCraft
UninstallDisplayIcon={app}\cadcraft.exe

[Tasks]
Name: desktopicon; Description: "Create a &desktop shortcut"; GroupDescription: "Additional icons:"

[Files]
Source: "{#MySourceDir}\cadcraft.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MySourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MySourceDir}\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MySourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MySourceDir}\app-cadcraft.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MySourceDir}\app-cadcraft-256.png"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\CadCraft"; Filename: "{app}\cadcraft.exe"; IconFilename: "{app}\app-cadcraft.ico"
Name: "{autodesktop}\CadCraft"; Filename: "{app}\cadcraft.exe"; Tasks: desktopicon; IconFilename: "{app}\app-cadcraft.ico"

[Run]
Filename: "{app}\cadcraft.exe"; Description: "Launch CadCraft"; Flags: nowait postinstall skipifsilent
