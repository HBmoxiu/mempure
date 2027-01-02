#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif
#ifndef MySourceExe
  #define MySourceExe "..\target\release\mempure.exe"
#endif
#ifndef MyOutputDir
  #define MyOutputDir "..\dist"
#endif

[Setup]
AppId={{8E9B3B8E-4A2F-4E9C-A7E5-5C8C62D4F910}
AppName=MemPure
AppVersion={#MyAppVersion}
AppVerName=MemPure {#MyAppVersion}
AppPublisher=MemPure Contributors
AppPublisherURL=https://github.com/HBmoxiu/mempure
AppSupportURL=https://github.com/HBmoxiu/mempure/issues
AppUpdatesURL=https://github.com/HBmoxiu/mempure/releases
DefaultDirName={autopf}\MemPure
DefaultGroupName=MemPure
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
OutputDir={#MyOutputDir}
OutputBaseFilename=MemPure-v{#MyAppVersion}-x64-setup
SetupIconFile=..\assets\mempure.ico
UninstallDisplayIcon={app}\mempure.exe
UninstallDisplayName=MemPure
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
AppMutex=Local\MemPure_SingleInstance_Mutex
CloseApplications=yes
CloseApplicationsFilter=mempure.exe
ShowLanguageDialog=yes

[Languages]
Name: "chinesesimplified"; MessagesFile: "languages\ChineseSimplified.isl"
Name: "chinesetraditional"; MessagesFile: "languages\ChineseTraditional.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[CustomMessages]
chinesesimplified.AutoStartWithWindows=开机自动启动 MemPure
chinesetraditional.AutoStartWithWindows=開機自動啟動 MemPure
english.AutoStartWithWindows=Start MemPure automatically with Windows
german.AutoStartWithWindows=MemPure automatisch mit Windows starten
japanese.AutoStartWithWindows=Windows 起動時に MemPure を自動実行
korean.AutoStartWithWindows=Windows 시작 시 MemPure 자동 실행
russian.AutoStartWithWindows=Автоматически запускать MemPure при старте Windows

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "{cm:AutoStartWithWindows}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MySourceExe}"; DestDir: "{app}"; DestName: "mempure.exe"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README_en.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\MemPure\MemPure"; Filename: "{app}\mempure.exe"
Name: "{autoprograms}\MemPure\{cm:UninstallProgram,MemPure}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\MemPure"; Filename: "{app}\mempure.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "MemPure"; ValueData: """{app}\mempure.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\mempure.exe"; Description: "{cm:LaunchProgram,MemPure}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "schtasks.exe"; Parameters: "/Delete /TN MemPure_SkipUAC /F"; Flags: runhidden; RunOnceId: "DeleteSkipUacTask"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'MemPure');
  end;
end;
