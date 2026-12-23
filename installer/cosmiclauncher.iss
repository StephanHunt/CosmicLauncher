#define MyAppName "CosmicLauncher"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "CosmicLauncher"
#define MyAppExeName "cosmiclauncher.exe"

[Setup]
AppId={{8E9F6F31-9B18-4D9C-8C44-7F3A1A4E5D20}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=CosmicLauncher-v{#MyAppVersion}-setup
SetupIconFile=..\assets\cosmiclauncher.ico
Compression=lzma
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\*"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent
