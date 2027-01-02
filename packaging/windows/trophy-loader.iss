; Installeur Windows, par utilisateur (sans droits administrateur) : le dossier
; d'installation reste modifiable, donc l'auto-mise à jour (src/self_update.rs)
; peut remplacer l'exécutable en place.
;
;   iscc /DAppVersion=0.2.1 packaging\windows\trophy-loader.iss
;
; Attend target\release\trophy-loader.exe et produit
; dist\trophy-loader-windows-x86_64-setup.exe.

#ifndef AppVersion
  #error Passer la version : iscc /DAppVersion=X.Y.Z
#endif

#define AppName "Trophy Loader"
#define AppExe "trophy-loader.exe"

[Setup]
; Ne jamais changer : c'est ce qui relie les mises à jour et la désinstallation.
AppId={{60047E8C-E03B-4494-8D21-1E9596E15D22}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=KaliLugu
AppPublisherURL=https://github.com/KaliLugu/TrophyLoader
AppSupportURL=https://github.com/KaliLugu/TrophyLoader/issues
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
OutputDir=..\..\dist
OutputBaseFilename=trophy-loader-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Restes de l'auto-mise à jour. Les mods et réglages (dans AppData) sont conservés.
Type: files; Name: "{app}\trophy-loader.old"
Type: files; Name: "{app}\trophy-loader.new"
