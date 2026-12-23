; Jexo-Setup.exe, a per-user install with no admin prompt. scripts/release-windows.ps1 builds it
; with /DAppVersion, /DNumericVersion (no suffix) and /DExe (the Jexo.exe to install).

[Setup]
; Never change it: later versions find the install by it and upgrade it in place. src/win/update.rs has it too.
AppId={{6D9B7D82-FF2E-4481-BBD7-6A4A225A5970}
AppName=Jexo
AppVersion={#AppVersion}
AppVerName=Jexo {#AppVersion}
AppPublisher=Jexo
AppPublisherURL=https://github.com/diguo520/Jexo
AppSupportURL=https://github.com/diguo520/Jexo/issues
AppUpdatesURL=https://github.com/diguo520/Jexo/releases
VersionInfoVersion={#NumericVersion}
PrivilegesRequired=lowest
; Jexo updates itself by replacing its exe, so the folder has to be the user's.
DefaultDirName={localappdata}\Programs\Jexo
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=Jexo-Setup
SetupIconFile=Jexo.ico
UninstallDisplayName=Jexo
UninstallDisplayIcon={app}\Jexo.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; Jexo is told to quit below. Restart Manager would ask first, and can't close a tray app anyway.
CloseApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "Jexo.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Jexo"; Filename: "{app}\Jexo.exe"

[Run]
Filename: "{app}\Jexo.exe"; Description: "{cm:LaunchProgram,Jexo}"; Flags: nowait postinstall skipifsilent

[Registry]
; Launch at login, which Jexo writes itself. Settings in %APPDATA% stay.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Jexo"; ValueType: none; Flags: uninsdeletevalue dontcreatekey

[UninstallDelete]
Type: files; Name: "{app}\Jexo.exe.old"
Type: filesandordirs; Name: "{localappdata}\Jexo\Update"
Type: dirifempty; Name: "{localappdata}\Jexo"

[Code]
function JexoRunningFromApp(Wmi: Variant; Kill: Boolean): Boolean;
var
  Procs, Proc: Variant;
  I: Integer;
begin
  Result := False;
  Procs := Wmi.ExecQuery('SELECT ExecutablePath FROM Win32_Process WHERE Name = ''Jexo.exe''');
  for I := 0 to Procs.Count - 1 do begin
    Proc := Procs.ItemIndex(I);
    if not VarIsNull(Proc.ExecutablePath) and (CompareText(Proc.ExecutablePath, ExpandConstant('{app}\Jexo.exe')) = 0) then begin
      Result := True;
      if Kill then
        Proc.Terminate();
    end;
  end;
end;

{ Quitting as the tray menu does takes the tray icon down with Jexo. One still running from the
  install folder five seconds later is stopped. }
procedure StopJexo(const Exe: String);
var
  Code, I: Integer;
  Locator, Wmi: Variant;
begin
  Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Wmi := Locator.ConnectServer('.', 'root\CIMV2');
  except
    Exit;
  end;
  for I := 1 to 50 do begin
    if not JexoRunningFromApp(Wmi, False) then
      Exit;
    Sleep(100);
  end;
  JexoRunningFromApp(Wmi, True);
  Sleep(500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  ExtractTemporaryFile('Jexo.exe');
  StopJexo(ExpandConstant('{tmp}\Jexo.exe'));
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    StopJexo(ExpandConstant('{app}\Jexo.exe'));
end;
