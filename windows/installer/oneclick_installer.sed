[Version]
Class=IEXPRESS
SEDVersion=3
[Options]
PackagePurpose=InstallApp
ShowInstallProgramWindow=1
HideExtractAnimation=0
UseLongFileName=1
InsideCompressed=0
CAB_FixedSize=0
CAB_ResvCodeSigning=0
RebootMode=N
InstallPrompt=%InstallPrompt%
DisplayLicense=%DisplayLicense%
FinishMessage=%FinishMessage%
TargetName=%TargetName%
FriendlyName=%FriendlyName%
AppLaunched=%AppLaunched%
PostInstallCmd=%PostInstallCmd%
AdminQuietInstCmd=%AdminQuietInstCmd%
UserQuietInstCmd=%UserQuietInstCmd%
SourceFiles=SourceFiles
[Strings]
InstallPrompt=Welcome to SongSpread! Click Yes to install.
DisplayLicense=
FinishMessage=SongSpread has been installed! You can find it on your Desktop and Start Menu.
TargetName=..\..\SongSpread_Installer.exe
FriendlyName=SongSpread One-Click Installer
AppLaunched=cmd /c run_install.bat
PostInstallCmd=<None>
AdminQuietInstCmd=
UserQuietInstCmd=
[SourceFiles]
SourceFiles0=.\
SourceFiles1=..\..\build\windows\
[SourceFiles0]
%FILE0%=
%FILE1%=
[SourceFiles1]
%FILE2%=
[Strings]
FILE0="run_install.bat"
FILE1="installer_logic.ps1"
FILE2="SongSpread_Portable.zip"
