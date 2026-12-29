; Inno Setup script for mig
; Build: cargo build --release, then: iscc installer\setup.iss
; Output: installer\Output\mig-Setup.exe

#define AppName "mig"
#define AppVersion "1.7.1"
#define AppExe "mig.exe"

[Setup]
AppId={{8C2F6E5A-3B1D-4E7A-9C44-2A6D1F0B7E31}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=ming
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; Install for the current user only -> no admin prompt
PrivilegesRequired=lowest
OutputDir=Output
OutputBaseFilename=mig-Setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\{#AppExe}
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "vietnamese"; MessagesFile: "compiler:Default.isl,vi.isl"

[CustomMessages]
english.Options=Options:
english.AtStart=Start mig when Windows starts
english.Desktop=Create a desktop shortcut
english.Launch=Launch mig
vietnamese.Options=Tuỳ chọn:
vietnamese.AtStart=Mở mig cùng Windows
vietnamese.Desktop=Tạo lối tắt ngoài Desktop
vietnamese.Launch=Mở mig ngay

[Tasks]
Name: "startup"; Description: "{cm:AtStart}"; GroupDescription: "{cm:Options}"
Name: "desktopicon"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Options}"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
; (the drawings on the love page: their makers' licence goes with them)
Source: "..\assets\art\LICENSE.txt"; DestDir: "{app}"; DestName: "drawings-license.txt"; Flags: ignoreversion
; the virtual camera's media source ("mig Camera"); mig copies it to Program Files when the Mirror's
; "Virtual camera" switch is turned on (Windows asks for admin rights then, not here)
Source: "..\target\release\mig_vcam.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
; Tesseract (Copy text in Vietnamese, with its accents) is not bundled: it is most of the size.
; mig fetches it once when asked (the "ocr-vi" release: see OVERVIEW.md)
; the Android app (android\, built with gradlew assembleRelease): the phone remote page offers it
#ifdef MigPhonePreview
Source: "..\android\app\build\outputs\apk\preview\app-preview.apk"; DestDir: "{app}"; DestName: "mig.apk"; Flags: ignoreversion
#else
Source: "..\android\app\build\outputs\apk\release\app-release.apk"; DestDir: "{app}"; DestName: "mig.apk"; Flags: ignoreversion skipifsourcedoesntexist
#endif

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
; and in mig's own folder, beside mig.exe (the uninstaller itself is the unclear unins000.exe)
Name: "{app}\Uninstall {#AppName}"; Filename: "{uninstallexe}"; Comment: "Remove {#AppName} from this PC"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

; "Start with Windows" uses the Run key, which the tray menu can toggle.
[Registry]
; the app used to be called "Dynamic Island": drop its old start-with-Windows entry
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Dynamic Island"; Flags: deletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#AppName}"; ValueData: """{app}\{#AppExe}"""; Tasks: startup; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\RustDynamicIsland"; Flags: uninsdeletekey dontcreatekey
; Explorer's right-click "Convert with mig" on images: mig writes it at start (in its language);
; the installer adds it too, and takes it away on uninstall
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\image\shell\mig.convert"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Convert with mig"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\image\shell\mig.convert"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\image\shell\mig.convert\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" --convert ""%1"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.webp\shell\mig.convert"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Convert with mig"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.webp\shell\mig.convert"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.webp\shell\mig.convert\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" --convert ""%1"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.heic\shell\mig.convert"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Convert with mig"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.heic\shell\mig.convert"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.heic\shell\mig.convert\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" --convert ""%1"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.heif\shell\mig.convert"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Convert with mig"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.heif\shell\mig.convert"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.heif\shell\mig.convert\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" --convert ""%1"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.avif\shell\mig.convert"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Convert with mig"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.avif\shell\mig.convert"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"""
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.avif\shell\mig.convert\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" --convert ""%1"""

; Older versions used a Startup-folder shortcut; remove it so the app does not start twice.
[InstallDelete]
Type: files; Name: "{userstartup}\{#AppName}.lnk"
; Before v0.13 the exe was called rust-dynamic-island.exe.
Type: files; Name: "{app}\rust-dynamic-island.exe"

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "taskkill"; Parameters: "/F /IM {#AppExe}"; Flags: runhidden; RunOnceId: "KillApp"
Filename: "taskkill"; Parameters: "/F /IM rust-dynamic-island.exe"; Flags: runhidden; RunOnceId: "KillOldApp"
Filename: "reg"; Parameters: "delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v ""{#AppName}"" /f"; Flags: runhidden; RunOnceId: "DelRun"

[Code]
#include "relaunch.iss"

#include "rollback.iss"

var
  SavedApp, SavedCamera, SavedApk: Boolean;

// Windows cannot close a mig that runs as administrator for a Setup that does not, and mig.exe would
// stay in use: mig itself is asked to leave (its drop helper follows within a second).
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  if (FindWindowByClassName('RustDynamicIsland') <> 0) and FileExists(ExpandConstant('{app}\mig.exe')) then begin
    Exec(ExpandConstant('{app}\mig.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
    Sleep(1500);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Path, Backup: String;
  Code: Integer;
begin
  if not WizardSilent then Exit;
  Path := ExpandConstant('{app}\');
  Backup := ExpandConstant('{tmp}\previous-');
  if (CurStep = ssInstall) and (StrToIntDef(ExpandConstant('{param:MIGPID|0}'), 0) > 0) then begin
    SavedApp := BackupMigFile(Path + 'mig.exe', Backup + 'mig.exe');
    if FileExists(Path + 'mig.exe') and not SavedApp then
      RaiseException('Could not back up mig.exe');
    SavedCamera := BackupMigFile(Path + 'mig_vcam.dll', Backup + 'mig_vcam.dll');
    SavedApk := BackupMigFile(Path + 'mig.apk', Backup + 'mig.apk');
  end;
  if CurStep <> ssDone then Exit;
  if LaunchUpdatedMig(Path + 'mig.exe', 'Local\mig.ready.{#AppVersion}') then Exit;
  if not SavedApp or (FindWindowByClassName('RustDynamicIsland') <> 0) then Exit;
  if RestoreMigFile(Path + 'mig.exe', Backup + 'mig.exe') then begin
    if SavedCamera then RestoreMigFile(Path + 'mig_vcam.dll', Backup + 'mig_vcam.dll');
    if SavedApk then RestoreMigFile(Path + 'mig.apk', Backup + 'mig.apk');
    SaveStringToFile(Path + 'mig-rollback.txt', '{#AppVersion}', False);
    ExecAsOriginalUser(Path + 'mig.exe', '', Path, SW_SHOWNORMAL, ewNoWait, Code);
  end;
end;

// "mig Camera" (the Mirror's virtual camera) is registered machine-wide: uninstalling takes it
// away too, which needs admin rights (Windows asks). Checked here, at uninstall time, since an
// [UninstallRun] Check would be decided when installing.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if (CurUninstallStep = usUninstall) and
     RegKeyExists(HKLM64, 'SOFTWARE\Classes\CLSID\{7C073077-59BA-405E-A18F-9DE6E042E6CF}') then
    ShellExec('runas', ExpandConstant('{app}\{#AppExe}'), '--vcam-remove', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;
