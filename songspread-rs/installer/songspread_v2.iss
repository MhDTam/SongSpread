; ============================================
;   SongSpread v2.0.0 Inno Setup Installer
;   100% Pure Rust Edition (Zero external deps)
;   Upgrades v1.0.0 in-place (same AppId & Icon)
;   Supports seamless silent /AUTOUPDATE relaunch
; ============================================

#define MyAppName "SongSpread"
#define MyAppVersion "2.0.10"
#define MyAppPublisher "MhDTam"
#define MyAppURL "https://github.com/MhDTam/SongSpread"
#define MyAppExeName "songspread.exe"
#define LegacyV1ExeName "song_spread.exe"

[Setup]
; Keep exact same AppId as v1.0.0 so existing v1 users upgrade cleanly in-place!
AppId={{D37E90B2-1D96-4B35-B4C2-F6032128BA3E}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={localappdata}\{#MyAppName}
DefaultGroupName={#MyAppName}
; ALWAYS allow choosing a custom install drive/folder (even when upgrading an existing install!)
DisableDirPage=no
UsePreviousAppDir=yes
AppendDefaultDirName=yes
DisableProgramGroupPage=yes

; Per-user install, NO admin required (APO helper elevates only on one-click mic activation)
PrivilegesRequired=lowest

; Output
OutputDir=..\dist
OutputBaseFilename=SongSpread_Setup

; Same iconic SongSpread logo embedded on the installer executable & Add/Remove Programs
SetupIconFile=..\assets\app_icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}

; Maximum LZMA2 compression (~3 MB final setup!)
Compression=lzma2/ultra64
SolidCompression=yes
LZMAUseSeparateProcess=yes

; Modern Windows UI
WizardStyle=modern
WizardSizePercent=115
DisableWelcomePage=no

; Version metadata
VersionInfoVersion={#MyAppVersion}.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}.0

; Clean app handling for seamless updates
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create Desktop shortcut"; GroupDescription: "Shortcuts:"
Name: "startmenu"; Description: "Create Start Menu shortcut"; GroupDescription: "Shortcuts:"

[InstallDelete]
; Clean leftover Flutter v1.0.0 files during v1 -> v2 upgrade (preserves user sounds in %APPDATA%)
Type: files; Name: "{app}\{#LegacyV1ExeName}"
Type: files; Name: "{app}\flutter_windows.dll"
Type: files; Name: "{app}\*.dll"
Type: filesandordirs; Name: "{app}\data"

[Files]
Source: "..\dist\songspread.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\songspread_apo.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\songspread-apo-installer.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Desktop shortcut (with embedded app icon)
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
; Start Menu shortcut (with embedded app icon)
Name: "{userprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: startmenu

[Run]
; Normal interactive install: checkbox to launch after install
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent
; Seamless in-app auto-update (/SILENT /AUTOUPDATE): always relaunch updated app automatically!
Filename: "{app}\{#MyAppExeName}"; Flags: nowait postinstall; Check: IsAutoUpdate

[UninstallRun]
Filename: "taskkill"; Parameters: "/F /IM {#MyAppExeName}"; Flags: runhidden; RunOnceId: "KillAppV2"

[UninstallDelete]
Type: filesandordirs; Name: "{app}\logs"
Type: filesandordirs; Name: "{app}\cache"

[Code]
function IsAutoUpdate(): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    if CompareText(ParamStr(I), '/AUTOUPDATE') = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

// Close any running v1 or v2 instances gracefully before replacing files
function InitializeSetup(): Boolean;
var
  ResultCode: Integer;
begin
  Exec('taskkill', '/F /IM {#LegacyV1ExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill', '/F /IM {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(250);
  Result := True;
end;
