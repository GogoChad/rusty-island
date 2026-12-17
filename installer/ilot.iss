#ifndef AppVersion
  #define AppVersion "0.4.0"
#endif

[Setup]
AppId={{81AD9B46-7029-4B3A-88EC-36AA1706E87A}
AppName=Îlot
AppVersion={#AppVersion}
AppPublisher=GogoChad
AppPublisherURL=https://github.com/GogoChad/rusty-island
AppSupportURL=https://github.com/GogoChad/rusty-island/issues
AppUpdatesURL=https://github.com/GogoChad/rusty-island/releases
DefaultDirName={localappdata}\Programs\Ilot
DefaultGroupName=Îlot
UninstallDisplayName=Îlot
UninstallDisplayIcon={app}\ilot.exe
OutputDir=..
OutputBaseFilename=ilot-setup-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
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
Source: "CheckForUpdates.ps1"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Îlot"; Filename: "{app}\ilot.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\ilot.exe"; Description: "Lancer Îlot"; Flags: postinstall nowait skipifsilent
