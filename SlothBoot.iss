[Setup]
AppId=SlothBootStudio
AppName=SlothBoot Studio
AppVersion=1.0.0-preview.4
DefaultDirName={localappdata}\Programs\SlothBoot
DefaultGroupName=SlothBoot
PrivilegesRequired=lowest
OutputDir=dist
OutputBaseFilename=SlothBoot-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\SlothBoot.exe
[Files]
Source: "dist\SlothBoot-Portable.exe"; DestDir: "{app}"; DestName: "SlothBoot.exe"; Flags: ignoreversion
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
[Icons]
Name: "{group}\SlothBoot Studio"; Filename: "{app}\SlothBoot.exe"
Name: "{userdesktop}\SlothBoot Studio"; Filename: "{app}\SlothBoot.exe"; Tasks: desktopicon
[Run]
Filename: "{app}\SlothBoot.exe"; Description: "Launch SlothBoot Studio"; Flags: nowait postinstall skipifsilent shellexec
