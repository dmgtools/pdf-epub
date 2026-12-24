; Instalador de «Conversor PDF a EPUB» para Windows (Inno Setup 6). Lo compila packaging\windows\empaquetar.ps1:
;   ISCC /DVersion=0.9.0 /DOrigen=dist\obra-windows\pdf-epub /DSalida=dist packaging\windows\instalador.iss
; Instalación por usuario (%LOCALAPPDATA%\Programs\pdf-epub): no pide permisos de administrador.
;
; La app lo usa para actualizarse (crates\app\src\actualizaciones.rs): lo descarga, comprueba su suma y su firma, lo
; lanza con /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /REABRIR=1 /LANG=<es|ca|en> y se cierra. El instalador
; espera a que termine, instala encima y, con /REABRIR=1, la vuelve a abrir (y la app conserva su idioma).
; Este archivo va en UTF-8 con BOM (por las tildes y la flecha de «pdf→epub»).

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Origen
  #define Origen "..\..\dist\obra-windows\pdf-epub"
#endif
#ifndef Salida
  #define Salida "..\..\dist"
#endif
#define Nombre "Conversor PDF a EPUB"
#define Corto "pdf→epub"
#define Exe "pdf-epub-app.exe"
; Lo crea la app al arrancar y dura lo que su proceso (crates\app\src\escritorio.rs).
#define Mutex "pdf-epub-app"
; La orden de terminal está convirtiendo (crates/aislado/src/lib.rs, EN_USO): usa los mismos archivos que la app.
#define EnUso "pdf-epub-en-uso"
; Donde Windows apunta la versión instalada. Sale de AppId: cambiarlos a la vez (y no cambiar nunca AppId).
#define ClaveDesinstalar "Software\Microsoft\Windows\CurrentVersion\Uninstall\{86C9AB68-133B-4932-B189-5876181DE180}_is1"

[Setup]
; No cambiar nunca AppId: identifica la app para actualizar y desinstalar.
AppId={{86C9AB68-133B-4932-B189-5876181DE180}
AppName={#Nombre}
AppVersion={#Version}
AppVerName={#Nombre} {#Version}
AppPublisher=dmgtools
AppPublisherURL=https://github.com/dmgtools/pdf-epub
AppSupportURL=https://github.com/dmgtools/pdf-epub/issues
AppUpdatesURL=https://github.com/dmgtools/pdf-epub/releases
VersionInfoVersion={#Version}
VersionInfoProductName={#Nombre}
DefaultDirName={autopf}\pdf-epub
DisableProgramGroupPage=yes
; No se pregunta la carpeta: siempre la del usuario, porque en otra podría escribir cualquiera que use el equipo (y
; cambiar los archivos que el proceso aislado ejecuta). /DIR sigue valiendo desde la línea de órdenes.
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 10 1703 o posterior: el proceso aislado en el que se leen los PDF necesita el AppContainer estricto (LPAC).
MinVersion=10.0.15063
OutputDir={#Salida}
OutputBaseFilename=pdf-epub-{#Version}-windows-x64-instalador
SetupIconFile=..\..\ui\icono\pdf-epub.ico
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName={#Nombre}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Si la app está abierta o la orden de terminal está convirtiendo, el instalador y el desinstalador piden cerrarlas.
AppMutex={#Mutex},{#EnUso}
CloseApplications=yes
LicenseFile=..\..\LICENSE
; Idioma: no se pregunta. El instalador usa el de Windows (castellano, catalán o inglés; con cualquier otro, inglés, que
; es el primero de [Languages]) y la app queda con «El del sistema», también al reinstalar encima: el idioma elegido
; antes en la app no se conserva. Solo al actualizar desde la app (/REABRIR=1) se conserva el suyo. En la app, el
; idioma se cambia en Configuración.
ShowLanguageDialog=no
UsePreviousLanguage=no
LanguageDetectionMethod=uilanguage

[Languages]
; El primero es el que se usa si Windows está en un idioma que no es ninguno de estos
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "ca"; MessagesFile: "compiler:Languages\Catalan.isl"

[CustomMessages]
es.VersionMasNueva=Ya tienes instalada la versión %1, más nueva que esta (%2).%n%n¿Quieres sustituirla por esta versión anterior? Tu configuración se conserva.
ca.VersionMasNueva=Ja tens instal·lada la versió %1, més nova que aquesta (%2).%n%nVols substituir-la per aquesta versió anterior? La teva configuració es conserva.
en.VersionMasNueva=You already have version %1 installed, which is newer than this one (%2).%n%nDo you want to replace it with this older version? Your settings are kept.

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Origen}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#Corto}"; Filename: "{app}\{#Exe}"; Comment: "{#Nombre}"
Name: "{autodesktop}\{#Corto}"; Filename: "{app}\{#Exe}"; Comment: "{#Nombre}"; Tasks: escritorio

[Run]
; Menú contextual del Explorador y «Abrir con»: los pone la propia app en el registro del usuario
; (crates\app\src\integracion.rs), salvo que se hayan quitado en Configuración, apuntando a esta instalación. Al
; instalar (o reinstalar), además, deja la app en el idioma del sistema; al actualizar desde la app, no lo toca.
Filename: "{app}\{#Exe}"; Parameters: "--integrar {code:IdiomaApp}"; Flags: runasoriginaluser waituntilterminated
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,{#Corto}}"; Flags: nowait postinstall skipifsilent runasoriginaluser
; Actualización desde la propia app (/REABRIR=1): se vuelve a abrir sola al terminar.
Filename: "{app}\{#Exe}"; Flags: nowait runasoriginaluser; Check: Reabrir

[UninstallRun]
; Quita el menú contextual, «Abrir con» y la identidad del proceso aislado, con sus archivos de trabajo
; (%LOCALAPPDATA%\pdf-epub\aislado). La configuración (%APPDATA%\pdf-epub) se conserva.
Filename: "{app}\{#Exe}"; Parameters: "--quitar-integracion"; Flags: waituntilterminated runhidden; RunOnceId: "QuitarIntegracion"

[Code]
// La app lanza el instalador con /REABRIR=1 y se cierra.
function Reabrir(): Boolean;
begin
  Result := ExpandConstant('{param:REABRIR|0}') = '1';
end;

// Idioma de la app tras instalar: «sistema» (el de Windows) o, al actualizar desde la app, «conservar» el que tenga.
function IdiomaApp(Param: String): String;
begin
  if Reabrir() then Result := 'conservar' else Result := 'sistema';
end;

var
  VersionAnterior: String;   // la que ya está instalada ('' si no hay ninguna)

function LeerVersionAnterior(): String;
begin
  if not RegQueryStringValue(HKCU, '{#ClaveDesinstalar}', 'DisplayVersion', Result) then
    if not RegQueryStringValue(HKLM, '{#ClaveDesinstalar}', 'DisplayVersion', Result) then
      Result := '';
end;

// Quita y devuelve el primer número de una versión «X.Y.Z».
function PrimerNumero(var Version: String): Integer;
var
  P: Integer;
begin
  P := Pos('.', Version);
  if P = 0 then
  begin
    Result := StrToIntDef(Version, 0);
    Version := '';
  end
  else
  begin
    Result := StrToIntDef(Copy(Version, 1, P - 1), 0);
    Version := Copy(Version, P + 1, Length(Version));
  end;
end;

// 1 si A es más nueva que B, -1 si es más antigua y 0 si son la misma.
function CompararVersiones(A, B: String): Integer;
var
  I, X, Y: Integer;
begin
  Result := 0;
  for I := 1 to 3 do
  begin
    X := PrimerNumero(A);
    Y := PrimerNumero(B);
    if X <> Y then
    begin
      if X > Y then Result := 1 else Result := -1;
      Exit;
    end;
  end;
end;

function InitializeSetup(): Boolean;
var
  Espera: Integer;
begin
  Result := True;
  VersionAnterior := LeerVersionAnterior();
  // Al actualizar desde la app, esperar (como mucho 30 s) a que termine de cerrarse antes de tocar sus archivos.
  if Reabrir() then
  begin
    Espera := 0;
    while CheckForMutexes('{#Mutex},{#EnUso}') and (Espera < 300) do
    begin
      Sleep(100);
      Espera := Espera + 1;
    end;
  end
  // Instalar una versión más antigua encima de una más nueva: solo si se confirma (en silencio, con
  // /SUPPRESSMSGBOXES, no).
  else if (VersionAnterior <> '') and (CompararVersiones(VersionAnterior, '{#Version}') > 0) then
    Result := SuppressibleMsgBox(FmtMessage(CustomMessage('VersionMasNueva'), [VersionAnterior, '{#Version}']),
                                 mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

// Al actualizar (ya hay una versión instalada), la licencia ya se aceptó: no se vuelve a enseñar.
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpLicense) and (VersionAnterior <> '');
end;

// Última página: Windows oculta «Cancelar» y «Finalizar» se quedaba en el sitio de «Siguiente», con un hueco a su
// derecha. Se pone donde estaba «Cancelar», en la esquina, como en el resto de instaladores.
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpFinished then
    WizardForm.NextButton.Left := WizardForm.CancelButton.Left;
end;
