; ============================================
;   SongSpread Inno Setup Installer
;   Per-user install (no admin required)
;   Minimal SmartScreen triggers
; ============================================

#define MyAppName "SongSpread"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "Antigravity"
#define MyAppExeName "song_spread.exe"

[Setup]
AppId={{D37E90B2-1D96-4B35-B4C2-F6032128BA3E}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes

; Per-user install, NO admin needed
PrivilegesRequired=lowest

; Output
OutputDir=..\..

OutputBaseFilename=SongSpread_Setup

; Icon
SetupIconFile=..\runner\resources\app_icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}

; Compression
Compression=lzma2/ultra64
SolidCompression=yes
LZMAUseSeparateProcess=yes

; UI Style
WizardStyle=modern
WizardSizePercent=120
DisableWelcomePage=no

; Branding
AppContact=support@songspread.com
VersionInfoVersion={#MyAppVersion}

; Don't require restarts
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create Desktop shortcut"; GroupDescription: "Shortcuts:"
Name: "startmenu"; Description: "Create Start Menu shortcut"; GroupDescription: "Shortcuts:"

[Files]
; Main application (all files from Release build)
Source: "..\..\build\windows\x64\runner\Release\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; Desktop shortcut
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

; Start Menu shortcut
Name: "{userprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: startmenu

[Run]
; Launch after install
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Kill running instances before uninstall
Filename: "taskkill"; Parameters: "/F /IM {#MyAppExeName}"; Flags: runhidden; RunOnceId: "KillApp"

[UninstallDelete]
; Clean up any runtime-generated files
Type: filesandordirs; Name: "{app}\logs"
Type: filesandordirs; Name: "{app}\cache"

[Code]
// Kill running instances before install/update
function InitializeSetup(): Boolean;
var
  ResultCode: Integer;
begin
  Exec('taskkill', '/F /IM {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Result := True;
end;
