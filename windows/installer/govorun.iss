; Универсальный установщик Govorun для Windows (64-бит и 32-бит)
; Автоматически определяет архитектуру ОС и устанавливает нужную версию в нужную папку.

#ifndef AppVersion
  #define AppVersion "1.1.0"
#endif

#ifndef StageDir
  #define StageDir "..\stage"
#endif

#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{8E9F4A21-6C15-4D9A-9A73-2C1B8E4F7A10}
AppName=Govorun
AppVersion={#AppVersion}
AppVerName=Говорун {#AppVersion}
AppPublisher=SinitsaDA
AppPublisherURL=https://github.com/SinitsaDA/govorun
AppSupportURL=https://github.com/SinitsaDA/govorun/issues
AppUpdatesURL=https://github.com/SinitsaDA/govorun/releases
; Поддерживаем и 32-битную (x86), и 64-битную (x64) Windows в одном установщике
ArchitecturesAllowed=x86compatible x64compatible
; На 64-битной Windows автоматически включаем 64-битный режим (C:\Program Files\Govorun + x64 exe)
; На 32-битной Windows автоматически работаем в 32-битном режиме (C:\Program Files\Govorun + x86 exe)
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={autopf}\Govorun
DefaultGroupName=Говорун
DisableProgramGroupPage=yes
LicenseFile=..\..\LICENSE
SetupIconFile=..\assets\Govorun.ico
UninstallDisplayIcon={app}\Govorun.exe
UninstallDisplayName=Говорун (локальная диктовка)
OutputDir={#OutputDir}
OutputBaseFilename=Govorun-{#AppVersion}-Setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=force
AppMutex=Local\SinitsaDA_Govorun_SingleInstance_v1
ChangesEnvironment=no

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Запускать Говорун при входе в Windows (в трее)"; GroupDescription: "Дополнительные параметры:"

[Files]
; 64-битный бинарник ставится только на 64-битную Windows
Source: "{#StageDir}\x64\Govorun.exe"; DestDir: "{app}"; DestName: "Govorun.exe"; Check: Is64BitInstallMode; Flags: ignoreversion
; 32-битный бинарник ставится только на 32-битную Windows
Source: "{#StageDir}\x86\Govorun.exe"; DestDir: "{app}"; DestName: "Govorun.exe"; Check: not Is64BitInstallMode; Flags: ignoreversion
; Общие модели речи и метаданные (хранятся в установщике один раз)
Source: "{#StageDir}\common\Models\en-ru-uk.tzf"; DestDir: "{app}\Models"; Flags: ignoreversion
Source: "{#StageDir}\common\Models\silero_vad.onnx"; DestDir: "{app}\Models"; Flags: ignoreversion
Source: "{#StageDir}\common\TinyASRBuildInfo.json"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Говорун"; Filename: "{app}\Govorun.exe"; IconFilename: "{app}\Govorun.exe"
Name: "{autodesktop}\Говорун"; Filename: "{app}\Govorun.exe"; IconFilename: "{app}\Govorun.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Govorun"; ValueData: """{app}\Govorun.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\Govorun.exe"; Description: "Запустить Говорун сейчас"; Flags: nowait postinstall skipifsilent
