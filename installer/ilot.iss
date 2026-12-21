#ifndef AppVersion
  #define AppVersion "0.5.0"
#endif

[Setup]
AppId={{81AD9B46-7029-4B3A-88EC-36AA1706E87A}
AppName=Rusty Island
AppVersion={#AppVersion}
AppPublisher=GogoChad
AppPublisherURL=https://github.com/GogoChad/rusty-island
AppSupportURL=https://github.com/GogoChad/rusty-island/issues
AppUpdatesURL=https://github.com/GogoChad/rusty-island/releases
DefaultDirName={localappdata}\Programs\Rusty Island
DefaultGroupName=Rusty Island
UninstallDisplayName=Rusty Island
UninstallDisplayIcon={app}\rusty-island.ico
OutputDir=..
OutputBaseFilename=ilot-setup-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\rusty-island.ico
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no
SetupLogging=yes

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Files]
Source: "..\target\release\ilot.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\rusty-island.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "CheckForUpdates.ps1"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Rusty Island"; Filename: "{app}\ilot.exe"; WorkingDir: "{app}"; IconFilename: "{app}\rusty-island.ico"

[Run]
Filename: "{app}\ilot.exe"; Description: "Lancer Rusty Island"; Flags: postinstall nowait skipifsilent
