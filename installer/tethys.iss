; Instalador do TETHYS (Inno Setup 6). Quem chama é o scripts/release.js, com:
;   /DAppVersion=0.1.5  /DStage=<pasta com os arquivos>  /DOutDir=<saída>  /DOutName=<nome sem .exe>
;
; Instala só para o usuário (sem pedir administrador) em %LOCALAPPDATA%\Programs\Tethys (ou na
; pasta escolhida). Assim o próprio app consegue se atualizar sem elevar e guarda os dados em
; `{app}\data` (que o Inno Setup não apaga em atualizações nem na desinstalação). O marcador
; `tethys.installed` (no Stage) serve para o auto-update baixar o instalador em vez do portátil.

#ifndef AppVersion
  #error "Passe /DAppVersion=x.y.z"
#endif

[Setup]
; Id fixo: é por ele que o Windows reconhece uma instalação anterior (atualizar em vez de duplicar).
AppId={{6B0F3E52-8C1D-4E7A-9A43-2F5D7C1E9B60}
AppName=TETHYS
AppVersion={#AppVersion}
AppVerName=TETHYS {#AppVersion}
AppPublisher=TETHYS
AppPublisherURL=https://github.com/joaojsrbr/Tethys
AppSupportURL=https://github.com/joaojsrbr/Tethys/issues
AppUpdatesURL=https://github.com/joaojsrbr/Tethys/releases
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Tethys
DisableProgramGroupPage=yes
DisableDirPage=auto
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutDir}
OutputBaseFilename={#OutName}
SetupIconFile={#Stage}\tethys.ico
UninstallDisplayIcon={app}\tethys.exe
UninstallDisplayName=TETHYS
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
; Atualizar com o app aberto: o instalador fecha o TETHYS e o reabre no fim.
CloseApplications=yes
ChangesAssociations=yes
RestartApplications=no

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\TETHYS"; Filename: "{app}\tethys.exe"; IconFilename: "{app}\tethys.ico"
Name: "{autodesktop}\TETHYS"; Filename: "{app}\tethys.exe"; IconFilename: "{app}\tethys.ico"; Tasks: desktopicon

; Dois cliques num arquivo de luta (.tethysrun) abrem o TETHYS. As mesmas chaves do `assoc.rs`.
[Registry]
Root: HKA; Subkey: "Software\Classes\.tethysrun"; ValueType: string; ValueData: "TETHYS.Luta"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKA; Subkey: "Software\Classes\TETHYS.Luta"; ValueType: string; ValueData: "Luta do TETHYS"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\TETHYS.Luta\shell\open\command"; ValueType: string; ValueData: """{app}\tethys.exe"" ""%1"""

[Run]
Filename: "{app}\tethys.exe"; Description: "{cm:LaunchProgram,TETHYS}"; Flags: nowait postinstall skipifsilent

; Atualização silenciosa (o app chama com /VERYSILENT): reabre o TETHYS no fim. Quando o app
; aplica a atualização ao ser fechado, passa /NORELAUNCH=1 e não reabre.
Filename: "{app}\tethys.exe"; Flags: nowait; Check: Relaunch

[Code]
function Relaunch: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:NORELAUNCH|0}') = '0');
end;
