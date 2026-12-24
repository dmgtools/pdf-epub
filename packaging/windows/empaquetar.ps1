# Empaqueta la app ya compilada para Windows x64: el instalador (Inno Setup) y el .zip portable, en dist\.
#
#   powershell -ExecutionPolicy Bypass -File packaging\windows\empaquetar.ps1 [-Bin target\release] [-Inno ISCC.exe]
#
# Necesita pdf-epub-app.exe y pdf-epub.exe (cargo build --release), los recursos de win-x64
# (herramientas/recursos.sh win-x64), las licencias (herramientas/licencias.py win-x64) e Inno Setup 6 (ISCC.exe: el de
# -Inno o el que haya en Archivos de programa o en la carpeta del usuario).
# Cada paquete deja junto al ejecutable el archivo «instalacion» (instalador o portable): así la app sabe cómo
# actualizarse y si el menú contextual viene activado (crates\app\src\paquete.rs).
param([string]$Bin = "target\release", [string]$Inno = "")
$ErrorActionPreference = 'Stop'

# ProviderPath: la ruta sin el prefijo de PowerShell (también desde \\wsl.localhost\…)
$Raiz = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).ProviderPath
$Bin = (Resolve-Path (Join-Path $Raiz $Bin)).ProviderPath
$Recursos = Join-Path $Raiz 'recursos\win-x64'
$Dist = Join-Path $Raiz 'dist'
$Obra = Join-Path $Dist 'obra-windows'
$App = Join-Path $Obra 'pdf-epub'
$Version = (Select-String -Path (Join-Path $Raiz 'Cargo.toml') -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value

foreach ($f in "$Bin\pdf-epub-app.exe", "$Bin\pdf-epub.exe", "$Recursos\pdfium.dll", "$Recursos\ocr\onnxruntime.dll",
               "$Recursos\ocr\det.onnx", "$Recursos\ocr\rec.onnx", "$Recursos\ocr\dict.txt", "$Recursos\LICENCIAS-DE-TERCEROS.txt") {
    if (-not (Test-Path $f)) { throw "Falta $f" }
}
$Iscc = if ($Inno) { $Inno } else { @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
          "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1 }
if (-not $Iscc -or -not (Test-Path $Iscc)) { throw 'Falta Inno Setup 6 (ISCC.exe)' }
"pdf-epub $Version"

if (Test-Path $Obra) { Remove-Item -Recurse -Force $Obra }
New-Item -ItemType Directory -Force "$App\ocr" | Out-Null
Get-ChildItem $Dist -Filter "pdf-epub-*-windows-x64-*" -ErrorAction SilentlyContinue | Remove-Item -Force

"== La app con sus bibliotecas"
Copy-Item "$Bin\pdf-epub-app.exe", "$Bin\pdf-epub.exe", "$Recursos\pdfium.dll", (Join-Path $Raiz 'LICENSE'),
          "$Recursos\LICENCIAS-DE-TERCEROS.txt" $App
Copy-Item "$Recursos\ocr\onnxruntime.dll", "$Recursos\ocr\det.onnx", "$Recursos\ocr\rec.onnx", "$Recursos\ocr\dict.txt" "$App\ocr"
& "$App\pdf-epub.exe" --version
if ($LASTEXITCODE -ne 0) { throw 'pdf-epub.exe no arranca' }

"== .zip portable"
Set-Content -NoNewline -Encoding ascii "$App\instalacion" 'portable'
$Zip = Join-Path $Dist "pdf-epub-$Version-windows-x64-portable.zip"
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($App, $Zip, [System.IO.Compression.CompressionLevel]::Optimal, $true)

"== Instalador (Inno Setup)"
Set-Content -NoNewline -Encoding ascii "$App\instalacion" 'instalador'
& $Iscc /Q "/DVersion=$Version" "/DOrigen=$App" "/DSalida=$Dist" (Join-Path $PSScriptRoot 'instalador.iss')
if ($LASTEXITCODE -ne 0) { throw "Inno Setup ha fallado: código $LASTEXITCODE" }

"== Hecho"
Get-ChildItem $Dist -Filter "pdf-epub-$Version-windows-x64-*" | Format-Table Name, Length -AutoSize
