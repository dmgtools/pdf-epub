[Castellano](INSTALAR-{VERSION}.md) · **Català** · [English](INSTALAR-{VERSION}_en.md)

# 📥 Instal·lar el Conversor PDF a EPUB {VERSION}

El Conversor PDF a EPUB (pdf->epub) converteix PDF a EPUB al teu equip, sense connexió. Aquí tens quin fitxer d'aquesta versió has de baixar, com instal·lar-lo i treure'l, i com comprovar que és l'autèntic.

## 🧭 Quin fitxer has de baixar

| Sistema | Fitxer | S'actualitza sola |
|---|---|---|
| Windows 10 i 11, instal·lador (recomanat) | pdf-epub-{VERSION}-windows-x64-instalador.exe | ✅ Sí |
| Windows 10 i 11, sense instal·lar | pdf-epub-{VERSION}-windows-x64-portable.zip | ❌ No, avisa |
| Ubuntu 22.04+, Debian 12+, Linux Mint | pdf-epub_{VERSION}_amd64.deb | ✅ Sí |
| Fedora, AlmaLinux, Rocky i RHEL 9+, openSUSE | pdf-epub-{VERSION}-1.x86_64.rpm | ✅ Sí |
| Qualsevol Linux de 64 bits amb glibc 2.34+ | pdf-epub-{VERSION}-x86_64.AppImage | ✅ Sí |
| Linux de 64 bits, sense instal·lar | pdf-epub-{VERSION}-linux-x86_64.tar.gz | ❌ No, avisa |
| Android 9 o posterior (arm64) | pdf-epub-{VERSION}-android-arm64.apk | ✅ Sí |

## 🪟 Windows

**Instal·lador.** Obre pdf-epub-{VERSION}-windows-x64-instalador.exe i segueix els passos.

- Fa servir l'idioma de Windows (castellà, català o anglès; amb un altre, anglès) i deixa l'app en aquest idioma. Després es canvia a l'app, a Configuració › Aplicació › Idioma.
- S'instal·la només per al teu usuari, sense permisos d'administrador, a %LOCALAPPDATA%\Programs\pdf-epub.
- Crea l'accés «pdf→epub» al menú Inici (el de l'escriptori és opcional) i afegeix «pdf->epub» al menú contextual de l'Explorador i a «Obre amb». A Windows 11, el menú contextual és dins de «Mostra més opcions».
- L'ordre de terminal pdf-epub.exe queda a la carpeta d'instal·lació.

> ⚠️ **Avís**
>
> Windows SmartScreen pot avisar que l'instal·lador «no és d'ús comú», perquè no porta un certificat comercial de signatura. Si vols, comprova'l abans (més avall, «Comprovar la baixada») i prem «Més informació › Executa igualment».

Desinstal·lar: Configuració de Windows › Aplicacions › «Conversor PDF a EPUB» › Desinstal·la. També treu el menú contextual i «Obre amb». La teva configuració queda a %APPDATA%\pdf-epub; esborra aquesta carpeta si també la vols treure.

**Portable.** Descomprimeix pdf-epub-{VERSION}-windows-x64-portable.zip on vulguis i obre pdf-epub-app.exe. El menú contextual ve desactivat (s'activa a Configuració). Per treure-la: si el vas activar, desactiva'l a Configuració i esborra la carpeta.

## 🐧 Linux

Obre un terminal a la carpeta de la baixada.

Ubuntu, Debian, Linux Mint (.deb):

```bash
sudo apt install ./pdf-epub_{VERSION}_amd64.deb
sudo apt remove pdf-epub        # per desinstal·lar
```

Fedora, AlmaLinux, Rocky, RHEL (.rpm):

```bash
sudo dnf install ./pdf-epub-{VERSION}-1.x86_64.rpm
sudo dnf remove pdf-epub        # per desinstal·lar
```

openSUSE (.rpm):

```bash
sudo zypper install --allow-unsigned-rpm ./pdf-epub-{VERSION}-1.x86_64.rpm
sudo zypper remove pdf-epub     # per desinstal·lar
```

Amb el .deb i el .rpm, l'app apareix al menú d'aplicacions com a «pdf->epub», amb el seu menú contextual, i l'ordre pdf-epub queda instal·lada. Per actualitzar-se, l'app et demana la contrasenya del sistema.

[AppImage](https://github.com/AppImage/AppImageSpec) (no cal libfuse2):

```bash
chmod +x pdf-epub-{VERSION}-x86_64.AppImage
./pdf-epub-{VERSION}-x86_64.AppImage                       # l'app
./pdf-epub-{VERSION}-x86_64.AppImage pdf-epub llibre.pdf   # l'ordre de terminal
```

S'actualitza substituint el fitxer. El menú contextual ve desactivat; per treure-la, si el vas activar, desactiva'l a Configuració i esborra el fitxer.

Comprimit (.tar.gz): descomprimeix-lo i obre pdf-epub/pdf-epub-app. L'ordre de terminal és pdf-epub/pdf-epub.

## 🤖 Android

1. Obre pdf-epub-{VERSION}-android-arm64.apk des del navegador o el gestor de fitxers.
2. Android et demanarà que permetis «Instal·la aplicacions desconegudes» a aquesta app.
3. La primera vegada, l'app demana «Accés a tots els fitxers» per desar cada EPUB al costat del seu PDF. Sense aquest permís, els EPUB van a Download/pdf-epub/.

S'actualitza des de la mateixa app i es desinstal·la com qualsevol altra.

## 🔒 Comprovar la baixada

La Release inclou SHA256SUMS.txt (les sumes de tots els fitxers) i una signatura .minisig de cada fitxer. L'app fa aquestes mateixes comprovacions abans d'instal·lar una actualització.

Suma SHA-256. A Windows (PowerShell), compara el resultat amb la línia del fitxer a SHA256SUMS.txt:

```powershell
Get-FileHash .\pdf-epub-{VERSION}-windows-x64-instalador.exe -Algorithm SHA256
```

A Linux, amb SHA256SUMS.txt a la mateixa carpeta:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

Signatura, amb [minisign](https://github.com/jedisct1/minisign) (clau pública: RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk):

```bash
minisign -Vm <fitxer> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk
```

Atestació de procedència (demostra que el va compilar el flux de GitHub Actions del repositori), amb la [CLI de GitHub](https://github.com/cli/cli):

```bash
gh attestation verify <fitxer> -R dmgtools/pdf-epub
```

APK: l'empremta SHA-256 del certificat, que mostra `apksigner verify --print-certs` ([apksigner](https://android.googlesource.com/platform/tools/apksig)), ha de ser:

```text
58:13:33:21:8E:A0:86:78:11:EB:9E:93:C7:CA:6B:DF:3F:74:C6:60:7F:8F:C9:F1:15:3D:B0:37:7E:38:BA:55
```

Més informació: https://github.com/dmgtools/pdf-epub
