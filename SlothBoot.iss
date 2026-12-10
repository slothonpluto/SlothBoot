[Setup]
AppId=SlothBootStudio
AppName=SlothBoot Studio
AppVersion=1.0.0-preview.8
AppPublisher=SlothBoot
DefaultDirName={autopf}\SlothBoot
UsePreviousAppDir=no
DisableDirPage=yes
DefaultGroupName=SlothBoot
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=no
RestartApplications=no
DisableProgramGroupPage=yes
OutputDir=dist
OutputBaseFilename=SlothBoot-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\SlothBoot.exe
SetupLogging=yes
[Files]
Source: "dist\SlothBoot-Portable.exe"; DestDir: "{app}"; DestName: "SlothBoot.exe"; Flags: ignoreversion
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"
[Icons]
Name: "{group}\SlothBoot Studio"; Filename: "{app}\SlothBoot.exe"; WorkingDir: "{app}"
Name: "{commondesktop}\SlothBoot Studio"; Filename: "{app}\SlothBoot.exe"; WorkingDir: "{app}"; Tasks: desktopicon
[Run]
Filename: "{app}\SlothBoot.exe"; Description: "Launch SlothBoot Studio"; Flags: nowait postinstall skipifsilent shellexec
