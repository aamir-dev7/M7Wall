#define AppName "M7Wallpaper"
#define AppVersion "0.1.0"
#define AppPublisher "Minato Dev7"

[Setup]
AppId={{B498E7A2-3ACB-4E3F-80E0-AB7B8A48A5C6}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={localappdata}\Programs\M7Wallpaper
DefaultGroupName=M7Wallpaper
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableReadyMemo=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=M7Wallpaper-Setup
SetupIconFile=..\assets\brand\m7wall_app.ico
UninstallDisplayIcon={app}\m7wall-studio.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
Uninstallable=yes
VersionInfoDescription=M7Wallpaper Setup
VersionInfoProductName=M7Wallpaper
VersionInfoProductVersion={#AppVersion}

[Files]
Source: "..\dist\M7Wallpaper-Release\m7wall-daemon.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\m7wall-studio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\tools\dxc\*"; DestDir: "{app}\tools\dxc"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\dist\M7Wallpaper-Release\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\M7Wallpaper"; Filename: "{app}\m7wall-studio.exe"; WorkingDir: "{app}"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "M7Wallpaper"; ValueType: string; ValueData: """{app}\m7wall-daemon.exe"""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "M7Wall"; Flags: deletevalue

[Run]
Filename: "{app}\m7wall-studio.exe"; Description: "Launch M7Wallpaper"; WorkingDir: "{app}"; Flags: postinstall nowait skipifsilent
