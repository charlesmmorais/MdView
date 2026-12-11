; Instalador do MdView (Inno Setup 6).
;
; Compilar:
;   ISCC.exe /DAppVersion=0.2.0 /DArch=x64 /DBinDir=..\target\x86_64-pc-windows-msvc\release installer\mdview.iss
;
; Instala para o usuário atual (sem administrador), registra o "abrir com", a
; prévia e as miniaturas do Explorer e aparece em Configurações → Aplicativos.
; A busca no conteúdo é opcional e pede administrador só se for marcada.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef BinDir
  #define BinDir "..\target\release"
#endif

#if Arch == "arm64"
  #define ArchAllowed "arm64"
#else
  #define ArchAllowed "x64compatible"
#endif

[Setup]
AppId={{96A183A7-050B-46A6-AE15-D7406A3776A8}
AppName=MdView
AppVersion={#AppVersion}
AppVerName=MdView {#AppVersion}
AppPublisher=Charles Morais Magalhães
AppPublisherURL=https://github.com/charlesmmorais/MdView
AppSupportURL=https://github.com/charlesmmorais/MdView/issues
AppUpdatesURL=https://github.com/charlesmmorais/MdView/releases
VersionInfoVersion={#AppVersion}
VersionInfoDescription=MdView Setup
; Por usuário, sem UAC.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\MdView
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableWelcomePage=no
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchAllowed}
WizardStyle=modern
WizardSizePercent=100
SetupIconFile=..\assets\mdview.ico
UninstallDisplayIcon={app}\mdview.exe
UninstallDisplayName=MdView
OutputDir=..\dist
OutputBaseFilename=MdView-{#AppVersion}-setup-{#Arch}
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
; O idioma segue o Windows; sem diálogo de escolha.
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
en.Integrating=Integrating with File Explorer...
ptbr.Integrating=Integrando ao Explorador de Arquivos...
es.Integrating=Integrando con el Explorador de archivos...
en.WelcomeExtra=MdView opens Markdown (.md) files with a double-click, shows them formatted in the File Explorer preview pane (Alt+P) and draws a thumbnail of each document's first page.
ptbr.WelcomeExtra=O MdView abre arquivos Markdown (.md) com duplo clique, mostra-os formatados no painel de visualização do Explorador (Alt+P) e desenha a miniatura da primeira página de cada documento.
es.WelcomeExtra=MdView abre archivos Markdown (.md) con doble clic, los muestra con formato en el panel de vista previa del Explorador (Alt+P) y dibuja una miniatura de la primera página de cada documento.
en.EnableSearch=Let Windows Search find text inside .md files (asks for administrator permission)
ptbr.EnableSearch=Permitir que a busca do Windows encontre texto dentro dos .md (pede permissão de administrador)
es.EnableSearch=Permitir que la búsqueda de Windows encuentre texto dentro de los .md (pide permiso de administrador)

[Files]
Source: "{#BinDir}\mdview.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\mdview_preview.dll"; DestDir: "{app}"; Flags: ignoreversion restartreplace uninsrestartdelete
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\MdView"; Filename: "{app}\mdview.exe"; Comment: "Markdown viewer"

[Run]
Filename: "{app}\mdview.exe"; Parameters: "--register --silent"; StatusMsg: "{cm:Integrating}"; Flags: runhidden waituntilterminated
Filename: "{app}\mdview.exe"; Parameters: "--enable-search --silent"; Description: "{cm:EnableSearch}"; Flags: postinstall unchecked skipifsilent waituntilterminated
Filename: "{app}\mdview.exe"; Description: "{cm:LaunchProgram,MdView}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Só pede administrador se a busca no conteúdo tiver sido ativada.
Filename: "{app}\mdview.exe"; Parameters: "--disable-search --silent"; Flags: runhidden waituntilterminated; RunOnceId: "DisableSearch"
Filename: "{app}\mdview.exe"; Parameters: "--unregister --silent"; Flags: runhidden waituntilterminated; RunOnceId: "Unregister"
Filename: "{sys}\taskkill.exe"; Parameters: "/F /FI ""MODULES eq mdview_preview.dll"""; Flags: runhidden waituntilterminated; RunOnceId: "ReleasePreview"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\MdView"
Type: filesandordirs; Name: "{%USERPROFILE}\AppData\LocalLow\MdView"

[Code]
// Encerra o MdView e o processo da prévia (dllhost/prevhost com a DLL carregada)
// para que a atualização possa substituir os arquivos.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM mdview.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /FI "MODULES eq mdview_preview.dll"', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

procedure InitializeWizard;
begin
  WizardForm.WelcomeLabel2.Caption := WizardForm.WelcomeLabel2.Caption + #13#10#13#10 + CustomMessage('WelcomeExtra');
end;
