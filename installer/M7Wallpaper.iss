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
CloseApplicationsFilter=*.exe
RestartApplications=no
Uninstallable=yes
VersionInfoDescription=M7Wallpaper Setup
VersionInfoProductName=M7Wallpaper
VersionInfoProductVersion={#AppVersion}

[Files]
Source: "..\dist\M7Wallpaper-Release\m7wall-daemon.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\m7wall-studio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\tools\dxc\dxc.exe"; DestDir: "{app}\tools\dxc"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\tools\dxc\dxcompiler.dll"; DestDir: "{app}\tools\dxc"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\tools\dxc\LICENCE-MIT.txt"; DestDir: "{app}\tools\dxc"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\tools\dxc\LICENSE-LLVM.txt"; DestDir: "{app}\tools\dxc"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\tools\dxc\LICENSE-MS.txt"; DestDir: "{app}\tools\dxc"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\tools\dxc\LICENSE.TXT"; DestDir: "{app}\tools\dxc"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\tools\dxc\ThirdPartyNotices.txt"; DestDir: "{app}\tools\dxc"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\shaders\examples\anime_multiverse.hlsl"; DestDir: "{app}\shaders\examples"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\shaders\examples\nebula_drift.hlsl"; DestDir: "{app}\shaders\examples"; Flags: ignoreversion
Source: "..\dist\M7Wallpaper-Release\shaders\examples\synthwave_grid.hlsl"; DestDir: "{app}\shaders\examples"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\M7Wallpaper"; Filename: "{app}\m7wall-studio.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\m7wall-daemon.exe"; Parameters: "--enable-startup"; Flags: runhidden waituntilterminated
Filename: "{app}\m7wall-studio.exe"; Description: "Launch M7Wallpaper"; WorkingDir: "{app}"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "{app}\m7wall-daemon.exe"; Parameters: "--exit"; RunOnceId: "StopM7WallpaperDaemon"; Flags: runhidden waituntilterminated
Filename: "{app}\m7wall-daemon.exe"; Parameters: "--disable-startup"; RunOnceId: "RemoveM7WallpaperStartup"; Flags: runhidden waituntilterminated

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  DaemonPath: string;
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
  begin
    DaemonPath := ExpandConstant('{app}\m7wall-daemon.exe');
    if FileExists(DaemonPath) then
      Exec(DaemonPath, '--exit', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
end;
