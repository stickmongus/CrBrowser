; CrBrowser 2.0 Installer Script (Inno Setup 6)

#define MyAppName "CrBrowser"
#define MyAppVersion "2.12.14"
#define MyAppPublisher "CrBrowser"
#define MyAppExeName "CrBrowser.exe"

[Setup]
AppId={{7B6E2A54-4C93-4F81-9E2E-8C2F4C7A91D0}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=CrBrowser_setup{#MyAppVersion}
SetupIconFile=..\assets\cbrowser.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName} {#MyAppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
AppMutex=CrBrowserAppMutex
RestartApplications=no

[Languages]
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\dist\CrBrowser.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{autoprograms}\{#MyAppName}.lnk"
Type: files; Name: "{autodesktop}\{#MyAppName}.lnk"

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"

; Windows Default Web Browser Registration (works for both per-user non-admin and all-users installs!)
Root: HKA; Subkey: "Software\Classes\CrBrowserHTML"; ValueType: string; ValueName: ""; ValueData: "CrBrowser HTML Document"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\CrBrowserHTML\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"
Root: HKA; Subkey: "Software\Classes\CrBrowserHTML\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" -- ""%1"""
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser"; ValueType: string; ValueName: ""; ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#MyAppName}"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "CrBrowser - 빠르고 가벼운 네이티브 Windows 웹 브라우저"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "CrBrowserHTML"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "CrBrowserHTML"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "CrBrowserHTML"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "CrBrowserHTML"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"
Root: HKA; Subkey: "Software\Clients\StartMenuInternet\CrBrowser\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"""
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "CrBrowser"; ValueData: "Software\Clients\StartMenuInternet\CrBrowser\Capabilities"; Flags: uninsdeletevalue

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
