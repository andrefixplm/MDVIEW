; MDVIEW: instalador por usuário para Windows x64.
#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif

#ifndef OutputBaseFilename
  #define OutputBaseFilename "MDVIEW-Setup-" + AppVersion + "-x64"
#endif

#ifexist "redist\MicrosoftEdgeWebview2Setup.exe"
#else
  #error "Bootstrapper do WebView2 ausente. Execute pwsh installer\build.ps1 para baixá-lo antes de compilar."
#endif

[Setup]
; Não mudar: permite atualização no lugar.
AppId={{7E5A1BD1-7A0E-4F69-9A2C-1B753C71D2F4}
AppName=MDView by Andreunix
AppVersion={#AppVersion}
AppPublisher=Andreunix
DefaultDirName={localappdata}\Programs\MDVIEW
DefaultGroupName=MDVIEW
DisableProgramGroupPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\icon\mdview.ico
UninstallDisplayIcon={app}\mdview.exe
WizardImageFile=wizard-large.bmp
WizardSmallImageFile=wizard-small.bmp
CloseApplications=yes
RestartApplications=no
OutputDir=..\dist
OutputBaseFilename={#OutputBaseFilename}
DisableWelcomePage=no
Uninstallable=yes

[Languages]
#ifexist "compiler:Languages\BrazilianPortuguese.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
#else
Name: "default"; MessagesFile: "compiler:Default.isl"
#endif

[Tasks]
Name: "associar"; Description: "Associar arquivos .md e .markdown ao MDVIEW"; GroupDescription: "Associação de arquivos:"; Flags: exclusive
Name: "associar_sem_padrao"; Description: "Mostrar 'Abrir com MDVIEW' sem mudar o aplicativo padrão"; GroupDescription: "Associação de arquivos:"; Flags: exclusive unchecked
Name: "atalho_menu"; Description: "Criar atalho no Menu Iniciar"; GroupDescription: "Atalhos:"; Flags: checkedonce
Name: "atalho_desktop"; Description: "Criar atalho na área de trabalho"; GroupDescription: "Atalhos:"; Flags: unchecked

[Files]
Source: "..\target\release\mdview.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "redist\MicrosoftEdgeWebview2Setup.exe"; DestDir: "{tmp}"; Flags: dontcopy

[Icons]
Name: "{group}\MDVIEW"; Filename: "{app}\mdview.exe"; IconFilename: "{app}\mdview.exe"; Tasks: atalho_menu
Name: "{autodesktop}\MDVIEW"; Filename: "{app}\mdview.exe"; IconFilename: "{app}\mdview.exe"; Tasks: atalho_desktop

[Run]
Filename: "{app}\mdview.exe"; Parameters: "--register"; Description: "Registrar associações de arquivos do MDVIEW"; StatusMsg: "Registrando associações de arquivos..."; Flags: runhidden waituntilterminated; Check: WizardIsTaskSelected('associar')
Filename: "{app}\mdview.exe"; Parameters: "--register --no-default"; Description: "Registrar o MDVIEW no menu Abrir com"; StatusMsg: "Registrando o MDVIEW no menu Abrir com..."; Flags: runhidden waituntilterminated; Check: WizardIsTaskSelected('associar_sem_padrao')
Filename: "{app}\mdview.exe"; Description: "Abrir o MDVIEW"; Flags: postinstall nowait skipifsilent unchecked

[UninstallRun]
Filename: "{app}\mdview.exe"; Parameters: "--unregister"; StatusMsg: "Removendo as associações de arquivos do MDVIEW..."; Flags: runhidden waituntilterminated

[Code]
const
  WebView2ClientKey = 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  WebView2UserClientKey = 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  WebView2FailedMsg = 'Não foi possível instalar o Microsoft Edge WebView2 Runtime. O MDVIEW precisa desse componente para funcionar. Instale-o manualmente em https://developer.microsoft.com/microsoft-edge/webview2/ e tente novamente.';

function IsWebView2Installed: Boolean;
var
  Version: String;
begin
  Result := (RegQueryStringValue(HKLM, WebView2ClientKey, 'pv', Version) and (Version <> '')) or
    (RegQueryStringValue(HKCU, WebView2UserClientKey, 'pv', Version) and (Version <> ''));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  Result := '';
  if IsWebView2Installed then
    Exit;

  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    ResultCode := -1;

  if (ResultCode <> 0) and (ResultCode <> 3010) and not IsWebView2Installed then begin
    MsgBox(WebView2FailedMsg, mbError, MB_OK);
    Result := WebView2FailedMsg;
  end;
end;
