; Inno Setup script for SpiredmSecure.
; Build with:  ISCC.exe installer\SpiredmSecure.iss /DAppVersion=0.1.2
; Requires spiredmsecure.exe to be placed next to this script (CI copies it in).

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{8D6E1E4B-7E2B-4D0C-9B7A-5C3B5B2C7A11}
AppName=SpiredmSecure
AppVersion={#AppVersion}
AppVerName=SpiredmSecure {#AppVersion}
AppPublisher=SpiredmSecure
AppPublisherURL=https://github.com/akshaynstack/spiredmsecure
AppSupportURL=https://github.com/akshaynstack/spiredmsecure/issues
AppUpdatesURL=https://github.com/akshaynstack/spiredmsecure/releases
DefaultDirName={localappdata}\Programs\SpiredmSecure
DefaultGroupName=SpiredmSecure
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=SpiredmSecure-Setup-{#AppVersion}
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\spiredmsecure.exe
UninstallDisplayName=SpiredmSecure
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}
VersionInfoProductName=SpiredmSecure
VersionInfoDescription=SpiredmSecure Setup

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional icons:"
Name: "startup"; Description: "Start SpiredmSecure when I sign in (runs in the tray)"; GroupDescription: "Startup:"; Flags: checkedonce

[Files]
Source: "spiredmsecure.exe"; DestDir: "{app}"; DestName: "spiredmsecure.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\SpiredmSecure"; Filename: "{app}\spiredmsecure.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\SpiredmSecure"; Filename: "{app}\spiredmsecure.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "SpiredmSecure"; ValueData: """{app}\spiredmsecure.exe"" --background"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\spiredmsecure.exe"; Description: "Launch SpiredmSecure"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/IM spiredmsecure.exe /F"; Flags: runhidden; RunOnceId: "StopSpiredmSecure"
