**Castellano** · [Català](INSTALAR-{VERSION}_ca.md) · [English](INSTALAR-{VERSION}_en.md)

# 📥 Instalar Conversor PDF a EPUB {VERSION}

Conversor PDF a EPUB (pdf->epub) convierte PDF a EPUB en tu equipo, sin conexión. Aquí tienes qué archivo de esta versión descargar, cómo instalarlo y quitarlo, y cómo comprobar que es el auténtico.

## 🧭 Qué archivo descargar

| Sistema | Archivo | Se actualiza sola |
|---|---|---|
| Windows 10 (1703 o posterior) y 11, instalador (recomendado) | pdf-epub-{VERSION}-windows-x64-instalador.exe | ✅ Sí |
| Windows 10 (1703 o posterior) y 11, sin instalar | pdf-epub-{VERSION}-windows-x64-portable.zip | ❌ No, avisa |
| Ubuntu 22.04+, Debian 12+, Linux Mint | pdf-epub_{VERSION}_amd64.deb | ✅ Sí |
| Fedora, AlmaLinux, Rocky y RHEL 9+, openSUSE | pdf-epub-{VERSION}-1.x86_64.rpm | ✅ Sí |
| Cualquier Linux de 64 bits con glibc 2.34+ | pdf-epub-{VERSION}-x86_64.AppImage | ✅ Sí |
| Linux de 64 bits, sin instalar | pdf-epub-{VERSION}-linux-x86_64.tar.gz | ❌ No, avisa |
| Android 9 o posterior (arm64) | pdf-epub-{VERSION}-android-arm64.apk | ✅ Sí |

## 🪟 Windows

Hace falta Windows 11, o Windows 10 versión 1703 o posterior. Para ver la tuya, pulsa Windows+R, escribe winver y pulsa Intro.

**Instalador.** Abre pdf-epub-{VERSION}-windows-x64-instalador.exe y sigue los pasos. Si la app está abierta, te pedirá que la cierres.

- Usa el idioma de Windows (castellano, catalán o inglés; con otro, inglés) y deja la app en ese idioma. Después se cambia en la app, en Configuración › Aplicación › Idioma.
- Se instala solo para tu usuario, sin permisos de administrador, en %LOCALAPPDATA%\Programs\pdf-epub. No pregunta la carpeta.
- Crea el acceso «pdf→epub» en el menú Inicio (el del escritorio es opcional) y añade «pdf->epub» al menú contextual del Explorador y a «Abrir con». En Windows 11, el menú contextual está dentro de «Mostrar más opciones».
- La orden de terminal pdf-epub.exe queda en la carpeta de instalación.

> ⚠️ **Aviso**
>
> Windows SmartScreen puede avisar de que el instalador «no es de uso común», porque no lleva un certificado comercial de firma. Si quieres, compruébalo antes (más abajo, «Comprobar la descarga») y pulsa «Más información › Ejecutar de todas formas».

Desinstalar: cierra la app y ve a Configuración de Windows › Aplicaciones › «Conversor PDF a EPUB» › Desinstalar. Quita también el menú contextual, «Abrir con» y lo que usa el proceso protegido en el que se leen los PDF. Si quieres quitarlo todo, borra después estas dos carpetas: %APPDATA%\pdf-epub (tu configuración) y %LOCALAPPDATA%\pdf-epub (descargas de actualizaciones).

**Portable.** Descomprime pdf-epub-{VERSION}-windows-x64-portable.zip donde quieras y abre pdf-epub-app.exe. El menú contextual viene desactivado (se activa en Configuración), pero «Abrir con» sí se añade al abrirla. Para quitarla, cierra la app, abre PowerShell en su carpeta, ejecuta esta orden y borra la carpeta:

```powershell
.\pdf-epub-app.exe --quitar-integracion
```

## 🐧 Linux

Abre una terminal en la carpeta de la descarga. Al desinstalar, tu configuración queda en ~/.config/pdf-epub: borra esa carpeta si quieres quitarla también.

Ubuntu, Debian, Linux Mint (.deb):

```bash
sudo apt install ./pdf-epub_{VERSION}_amd64.deb
sudo apt remove pdf-epub        # para desinstalar
```

Fedora, AlmaLinux, Rocky, RHEL (.rpm):

```bash
sudo dnf install ./pdf-epub-{VERSION}-1.x86_64.rpm
sudo dnf remove pdf-epub        # para desinstalar
```

openSUSE (.rpm):

```bash
sudo zypper install --allow-unsigned-rpm ./pdf-epub-{VERSION}-1.x86_64.rpm
sudo zypper remove pdf-epub     # para desinstalar
```

Con el .deb y el .rpm, la app aparece en el menú de aplicaciones como «pdf->epub», con su menú contextual, y la orden pdf-epub queda instalada. Para actualizarse, el sistema te pide tu contraseña. Al desinstalar se quita también el menú contextual.

[AppImage](https://github.com/AppImage/AppImageSpec) (no hace falta libfuse2):

```bash
chmod +x pdf-epub-{VERSION}-x86_64.AppImage
./pdf-epub-{VERSION}-x86_64.AppImage                       # la app
./pdf-epub-{VERSION}-x86_64.AppImage pdf-epub libro.pdf    # la orden de terminal
```

Se actualiza sustituyendo el archivo. Al abrirla se añade al menú de aplicaciones; el menú contextual viene desactivado. Para quitarla, cierra la app, ejecuta esta orden y borra el archivo:

```bash
./pdf-epub-{VERSION}-x86_64.AppImage --quitar-integracion
```

Comprimido (.tar.gz): descomprímelo y abre pdf-epub/pdf-epub-app. La orden de terminal es pdf-epub/pdf-epub. Para quitarla, ejecuta pdf-epub/pdf-epub-app --quitar-integracion y borra la carpeta.

## 🤖 Android

1. Abre pdf-epub-{VERSION}-android-arm64.apk desde el navegador o el gestor de archivos.
2. Android te pedirá permitir «Instalar apps desconocidas» a esa app.
3. La primera vez, la app pide «Acceso a todos los archivos» para guardar cada EPUB junto a su PDF. Sin ese permiso, los EPUB van a Download/pdf-epub/.

Se actualiza desde la propia app y se desinstala como cualquier otra.

## 🔒 Comprobar la descarga

La Release incluye SHA256SUMS.txt (las sumas de todos los archivos) y una firma .minisig de cada archivo. La app hace estas mismas comprobaciones antes de instalar una actualización.

Suma SHA-256. En Windows (PowerShell), compara el resultado con la línea del archivo en SHA256SUMS.txt:

```powershell
Get-FileHash .\pdf-epub-{VERSION}-windows-x64-instalador.exe -Algorithm SHA256
```

En Linux, con SHA256SUMS.txt en la misma carpeta:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

Firma, con [minisign](https://github.com/jedisct1/minisign) (clave pública: RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk):

```bash
minisign -Vm <archivo> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk
```

Atestación de procedencia (demuestra que lo compiló el flujo de GitHub Actions del repositorio), con la [CLI de GitHub](https://github.com/cli/cli):

```bash
gh attestation verify <archivo> -R dmgtools/pdf-epub
```

APK: la huella SHA-256 del certificado, que muestra `apksigner verify --print-certs` ([apksigner](https://android.googlesource.com/platform/tools/apksig)), tiene que ser:

```text
58:13:33:21:8E:A0:86:78:11:EB:9E:93:C7:CA:6B:DF:3F:74:C6:60:7F:8F:C9:F1:15:3D:B0:37:7E:38:BA:55
```

Licencias: cada paquete lleva dentro LICENCIAS-DE-TERCEROS.txt, con las de las bibliotecas que usa la app.

Más información: https://github.com/dmgtools/pdf-epub
