# Pruebas del instalador y de la versión portable de Windows (GitHub Actions, Windows Server 2022 y 2025, y en local).
#
#   powershell -ExecutionPolicy Bypass -File packaging\windows\probar.ps1 [-Dir <carpeta de instalación>]
#
# Con los archivos de dist\: instala en silencio en inglés, comprueba la marca, el menú contextual y «Abrir con»,
# convierte con la orden pdf-epub.exe y con la app (que se cierra sola al llegar al resumen), simula la actualización
# desde la app (/REABRIR=1: espera a que la app se cierre, instala encima y la vuelve a abrir), rechaza instalar una
# versión anterior sin confirmar, desinstala sin dejar nada y prueba la portable (sin menú contextual).
#
# La configuración de la app va a una carpeta de prueba (APPDATA cambiado solo para estas pruebas). El menú
# contextual y «Abrir con» sí van al registro del usuario (HKCU): al terminar quedan quitados.
param([string]$Dir = '')
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$Raiz = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).ProviderPath
$Dist = Join-Path $Raiz 'dist'
$Tmp = Join-Path ([System.IO.Path]::GetTempPath()) "pdf-epub-pruebas-$PID"
New-Item -ItemType Directory -Force $Tmp | Out-Null
$env:APPDATA = Join-Path $Tmp 'appdata'        # configuración de prueba (la heredan la app y el instalador)
$Config = Join-Path $env:APPDATA 'pdf-epub\config.toml'
$Instalador = (Get-Item "$Dist\pdf-epub-*-windows-x64-instalador.exe").FullName
$Zip = (Get-Item "$Dist\pdf-epub-*-windows-x64-portable.zip").FullName
if (-not $Dir) { $Dir = Join-Path $env:LOCALAPPDATA 'Programs\pdf-epub' }
$Exe = Join-Path $Dir 'pdf-epub-app.exe'
$ClaveDesinstalar = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{86C9AB68-133B-4932-B189-5876181DE180}_is1'
$Menus = 'SystemFileAssociations\.pdf\shell\pdf-epub', 'Directory\shell\pdf-epub', 'Directory\Background\shell\pdf-epub',
         'Drive\shell\pdf-epub'

function Bien($texto) { Write-Host "✅ $texto" }

function Libros($nombre) {
    $d = Join-Path $Tmp $nombre
    New-Item -ItemType Directory -Force $d | Out-Null
    Copy-Item "$Raiz\tests\corpus\quijote.pdf", "$Raiz\tests\corpus\quijote-escaneado.pdf" $d
    $d
}

function Epubs($d, $que) {
    foreach ($n in 'quijote', 'quijote-escaneado') {
        if (-not (Test-Path "$d\$n.epub")) { Get-ChildItem $d | Out-Host; throw "No se ha creado $n.epub ($que)" }
    }
    if (Get-ChildItem $d -Filter *.part) { throw "Ha quedado un .part ($que)" }
}

# La app con PDF_EPUB_AUTOPRUEBA: convierte, hace capturas, guarda el resumen y se cierra.
function Autoprueba($exe, $nombre) {
    $d = Libros $nombre
    $prueba = Join-Path $Tmp "autoprueba-$nombre"
    $env:PDF_EPUB_AUTOPRUEBA = $prueba
    try {
        $p = Start-Process $exe -ArgumentList "`"$d`"" -PassThru
        if (-not $p.WaitForExit(300000)) { $p | Stop-Process -Force; throw "La app no ha terminado ($exe)" }
    } finally { Remove-Item Env:PDF_EPUB_AUTOPRUEBA }
    if (-not (Test-Path "$prueba\resumen.txt")) { throw "La app no ha llegado al resumen ($exe)" }
    Get-Content "$prueba\resumen.txt" | Out-Host
    if (-not (Get-ChildItem $prueba -Filter '*-resumen.png')) { throw 'Falta la captura de la ventana con el resumen' }
    Epubs $d "app $nombre"
    Bien "App: convierte los dos libros (uno con OCR) y llega al resumen"
}

# Los textos de las licencias de terceros van en la carpeta de la app
function Licencias($carpeta) {
    $f = "$carpeta\LICENCIAS-DE-TERCEROS.txt"
    if (-not (Test-Path $f) -or -not (Select-String -Path $f -Pattern 'PDFium' -Quiet)) { throw "Faltan las licencias de terceros ($carpeta)" }
    Bien 'Lleva las licencias de terceros'
}

function ProbarOrden($exe, $nombre) {
    $d = Libros $nombre
    & $exe $d | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "pdf-epub.exe ha fallado: código $LASTEXITCODE" }
    Epubs $d "orden $nombre"
    Bien 'Orden pdf-epub.exe: convierte los dos libros'
}

function Menu($esperado, $exe) {
    foreach ($m in $Menus) {
        $k = "HKCU:\Software\Classes\$m"
        if ($esperado -and -not (Test-Path $k)) { throw "Falta el menú contextual ($m)" }
        if (-not $esperado -and (Test-Path $k)) { throw "Menú contextual puesto sin pedirlo ($m)" }
    }
    if ($esperado) {
        $orden = (Get-ItemProperty 'HKCU:\Software\Classes\Directory\shell\pdf-epub\shell\1-solo\command').'(default)'
        if ($orden -ne "`"$exe`" --sin-subcarpetas `"%1`"") { throw "Menú contextual inesperado: $orden" }
        Bien 'Menú contextual puesto, apuntando a esta instalación'
    } else { Bien 'Menú contextual sin poner (viene desactivado)' }
}

# Cierra la app como al pulsar la X: WM_CLOSE a su ventana con título. (No vale Process.CloseMainWindow: winit
# tiene otra ventana de nivel superior sin título, y cuando la app se abre en segundo plano .NET elige esa.)
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Ventanas {
    delegate bool Cada(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Cada f, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextLength(IntPtr h);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    public static bool Cerrar(int id) {
        bool hecho = false;
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == id && IsWindowVisible(h) && GetWindowTextLength(h) > 0) { PostMessage(h, 0x0010, IntPtr.Zero, IntPtr.Zero); hecho = true; }
            return true;
        }, IntPtr.Zero);
        return hecho;
    }
}
"@
function Cerrar($proceso) {
    $fin = (Get-Date).AddSeconds(30)
    while (-not [Ventanas]::Cerrar($proceso.Id)) {
        if ((Get-Date) -gt $fin) { $proceso | Stop-Process -Force; throw 'La app no ha abierto su ventana' }
        Start-Sleep -Milliseconds 500
    }
    if (-not $proceso.WaitForExit(30000)) { $proceso | Stop-Process -Force; throw 'La app no se ha cerrado con la X' }
}

function Instalar($argumentos) {
    $p = Start-Process $Instalador -ArgumentList $argumentos -Wait -PassThru
    $p.ExitCode
}

# --- Instalar encima de una configuración de antes con otro idioma elegido (inglés): el instalador no pregunta el
# idioma y deja la app en el del sistema
New-Item -ItemType Directory -Force (Split-Path $Config) | Out-Null
Set-Content -Path $Config -Value 'idioma_app = 3'
$codigo = Instalar '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', "/DIR=`"$Dir`"", '/LANG=en'
if ($codigo -ne 0) { throw "El instalador ha fallado: código $codigo" }
if ((Get-Content -Raw "$Dir\instalacion").Trim() -ne 'instalador') { throw 'La marca de instalación no es «instalador»' }
if (-not (Test-Path "$Dir\ocr\onnxruntime.dll") -or -not (Test-Path "$Dir\pdfium.dll")) { throw 'Faltan bibliotecas' }
Licencias $Dir
$acceso = Join-Path ([Environment]::GetFolderPath('Programs')) 'pdf→epub.lnk'
if (-not (Test-Path $acceso)) { throw "Falta el acceso del menú Inicio ($acceso)" }
if (-not (Select-String -Path $Config -Pattern '^idioma_app = 0$' -Quiet)) { throw 'La app no ha quedado en el idioma del sistema' }
Bien 'Instalado: marca, bibliotecas, acceso «pdf→epub» y la app en el idioma del sistema (aunque antes tuviera otro)'
# El idioma que se elija después en Configuración (catalán) se conserva al actualizar desde la app
(Get-Content $Config) -replace '^idioma_app = 0$', 'idioma_app = 2' | Set-Content $Config
Menu $true $Exe
$abrir = (Get-ItemProperty 'HKCU:\Software\Classes\Applications\pdf-epub-app.exe\shell\open\command').'(default)'
if ($abrir -ne "`"$Exe`" `"%1`"") { throw "«Abrir con» inesperado: $abrir" }
Bien '«Abrir con» puesto'
ProbarOrden (Join-Path $Dir 'pdf-epub.exe') 'cli'
Autoprueba $Exe 'instalada'

# --- Actualizar como la app: el instalador se lanza con /REABRIR=1 mientras la app sigue abierta; la app se cierra;
# el instalador espera, instala encima y la vuelve a abrir
$app = Start-Process $Exe -PassThru
Start-Sleep -Seconds 3
$registro = Join-Path $Tmp 'actualizacion.log'
$proceso = Start-Process $Instalador -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', '/REABRIR=1', '/LANG=es', "/LOG=`"$registro`"" -PassThru
Start-Sleep -Seconds 3
if ($proceso.HasExited) { throw "El instalador no ha esperado a que se cierre la app (código $($proceso.ExitCode))" }
Cerrar $app
if (-not $proceso.WaitForExit(180000)) { throw 'El instalador no ha terminado' }
if ($proceso.ExitCode -ne 0) { Get-Content $registro | Out-Host; throw "La actualización ha fallado: código $($proceso.ExitCode)" }
$fin = (Get-Date).AddSeconds(60)
while (-not ($reabierta = Get-Process pdf-epub-app -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe })) {
    if ((Get-Date) -gt $fin) { throw 'La app no se ha vuelto a abrir tras actualizarse' }
    Start-Sleep -Seconds 1
}
Bien 'Actualización: el instalador espera a la app, instala encima y la vuelve a abrir'
Cerrar $reabierta
if (-not (Select-String -Path $Config -Pattern '^idioma_app = 2$' -Quiet)) { throw 'La actualización ha cambiado el idioma elegido' }
Bien 'Configuración conservada (catalán)'

# --- Una versión anterior encima de una más nueva: en silencio, no se instala
$actual = (Get-ItemProperty $ClaveDesinstalar).DisplayVersion
Set-ItemProperty $ClaveDesinstalar -Name DisplayVersion -Value '99.0.0'
try {
    $codigo = Instalar '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', "/DIR=`"$Dir`""
} finally { Set-ItemProperty $ClaveDesinstalar -Name DisplayVersion -Value $actual }
if ($codigo -eq 0) { throw 'Ha instalado una versión anterior sin confirmación' }
Bien "Versión anterior rechazada sin confirmación (código $codigo)"

# --- Desinstalar
# Las conversiones de arriba han creado la identidad del proceso aislado, con su carpeta en Packages
$Aislado = Join-Path $env:LOCALAPPDATA 'Packages\dmgtools.pdf-epub.aislado'
if (-not (Test-Path $Aislado)) { throw 'No se ha creado la identidad del proceso aislado' }
$p = Start-Process "$Dir\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
Start-Sleep -Seconds 5
if (Test-Path $Exe) { throw 'La desinstalación ha dejado la app' }
if (Test-Path $ClaveDesinstalar) { throw 'La desinstalación ha dejado su entrada en el registro' }
if (Test-Path $acceso) { throw 'La desinstalación ha dejado el acceso del menú Inicio' }
Menu $false $Exe
foreach ($k in 'Applications\pdf-epub-app.exe', 'pdf-epub.pdf') {
    if (Test-Path "HKCU:\Software\Classes\$k") { throw "La desinstalación ha dejado «Abrir con» ($k)" }
}
if (Test-Path $Aislado) { throw 'La desinstalación ha dejado la identidad del proceso aislado' }
if (Test-Path (Join-Path $env:LOCALAPPDATA 'pdf-epub\aislado')) { throw 'La desinstalación ha dejado las copias del proceso aislado' }
Bien 'Desinstalación limpia (app, acceso, menú contextual, «Abrir con» y el proceso aislado)'

# --- Portable: sin menú contextual (con «Abrir con», que se quita con --quitar-integracion)
$portable = Join-Path $Tmp 'portable'
Expand-Archive $Zip -DestinationPath $portable
$exe = Join-Path $portable 'pdf-epub\pdf-epub-app.exe'
if ((Get-Content -Raw "$portable\pdf-epub\instalacion").Trim() -ne 'portable') { throw 'La marca de la portable no es «portable»' }
Licencias (Join-Path $portable 'pdf-epub')
Remove-Item -Recurse -Force $env:APPDATA    # como en un equipo donde nunca se ha instalado
ProbarOrden (Join-Path $portable 'pdf-epub\pdf-epub.exe') 'cli-portable'
Autoprueba $exe 'portable'
Menu $false $exe
Start-Process $exe -ArgumentList '--quitar-integracion' -Wait
Bien 'Portable correcta'

Remove-Item -Recurse -Force $Tmp -ErrorAction SilentlyContinue
Write-Host "`nTodo correcto"
