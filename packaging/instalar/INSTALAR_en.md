[Castellano](INSTALAR-{VERSION}.md) · [Català](INSTALAR-{VERSION}_ca.md) · **English**

# 📥 Install Conversor PDF a EPUB {VERSION}

Conversor PDF a EPUB (pdf->epub) converts PDF to EPUB on your computer, offline. Here is which file of this version to download, how to install and remove it, and how to check that it is authentic.

## 🧭 Which file to download

| System | File | Updates itself |
|---|---|---|
| Windows 10 (1703 or later) and 11, installer (recommended) | pdf-epub-{VERSION}-windows-x64-instalador.exe | ✅ Yes |
| Windows 10 (1703 or later) and 11, no install | pdf-epub-{VERSION}-windows-x64-portable.zip | ❌ No, notifies |
| Ubuntu 22.04+, Debian 12+, Linux Mint | pdf-epub_{VERSION}_amd64.deb | ✅ Yes |
| Fedora, AlmaLinux, Rocky and RHEL 9+, openSUSE | pdf-epub-{VERSION}-1.x86_64.rpm | ✅ Yes |
| Any 64-bit Linux with glibc 2.34+ | pdf-epub-{VERSION}-x86_64.AppImage | ✅ Yes |
| 64-bit Linux, no install | pdf-epub-{VERSION}-linux-x86_64.tar.gz | ❌ No, notifies |
| Android 9 or later (arm64) | pdf-epub-{VERSION}-android-arm64.apk | ✅ Yes |

## 🪟 Windows

You need Windows 11, or Windows 10 version 1703 or later. To see yours, press Windows+R, type winver and press Enter.

**Installer.** Open pdf-epub-{VERSION}-windows-x64-instalador.exe and follow the steps. If the app is open, it will ask you to close it.

- It uses the Windows language (Spanish, Catalan or English; any other, English) and leaves the app in that language. Afterwards it is changed in the app, in Settings › Application › Language.
- It installs for your user only, without administrator rights, in %LOCALAPPDATA%\Programs\pdf-epub. It doesn’t ask for the folder.
- It creates the “pdf→epub” shortcut in the Start menu (the desktop one is optional) and adds “pdf->epub” to the Explorer context menu and to “Open with”. In Windows 11, the context menu entry is under “Show more options”.
- The pdf-epub.exe terminal command is left in the installation folder.

> [!WARNING]
> Windows SmartScreen may warn that the installer is “not commonly downloaded”, because it has no commercial signing certificate. If you like, verify it first (below, “Verify the download”) and click “More info › Run anyway”.

Uninstall: close the app and go to Windows Settings › Apps › “Conversor PDF a EPUB” › Uninstall. It also removes the context menu, “Open with” and what the protected process that reads the PDFs uses. To remove everything, delete these two folders afterwards: %APPDATA%\pdf-epub (your settings) and %LOCALAPPDATA%\pdf-epub (update downloads).

**Portable.** Unzip pdf-epub-{VERSION}-windows-x64-portable.zip wherever you like and open pdf-epub-app.exe. The context menu comes turned off (it can be turned on in Settings), but “Open with” is added when you open it. To remove it, close the app, open PowerShell in its folder, run this command and delete the folder:

```powershell
.\pdf-epub-app.exe --quitar-integracion
```

## 🐧 Linux

Open a terminal in the download folder. After uninstalling, your settings stay in ~/.config/pdf-epub: delete that folder if you want to remove them too.

Ubuntu, Debian, Linux Mint (.deb):

```bash
sudo apt install ./pdf-epub_{VERSION}_amd64.deb
sudo apt remove pdf-epub        # to uninstall
```

Fedora, AlmaLinux, Rocky, RHEL (.rpm):

```bash
sudo dnf install ./pdf-epub-{VERSION}-1.x86_64.rpm
sudo dnf remove pdf-epub        # to uninstall
```

openSUSE (.rpm):

```bash
sudo zypper install --allow-unsigned-rpm ./pdf-epub-{VERSION}-1.x86_64.rpm
sudo zypper remove pdf-epub     # to uninstall
```

With the .deb and the .rpm, the app shows up in the applications menu as “pdf->epub”, with its context menu, and the pdf-epub command is installed. To update, the system asks for your password. Uninstalling also removes the context menu.

[AppImage](https://github.com/AppImage/AppImageSpec) (libfuse2 not needed):

```bash
chmod +x pdf-epub-{VERSION}-x86_64.AppImage
./pdf-epub-{VERSION}-x86_64.AppImage                       # the app
./pdf-epub-{VERSION}-x86_64.AppImage pdf-epub book.pdf     # the terminal command
```

It updates by replacing the file. Opening it adds it to the applications menu; the context menu comes turned off. To remove it, close the app, run this command and delete the file:

```bash
./pdf-epub-{VERSION}-x86_64.AppImage --quitar-integracion
```

Archive (.tar.gz): extract it and open pdf-epub/pdf-epub-app. The terminal command is pdf-epub/pdf-epub. To remove it, run pdf-epub/pdf-epub-app --quitar-integracion and delete the folder.

## 🤖 Android

1. Open pdf-epub-{VERSION}-android-arm64.apk from your browser or file manager.
2. Android will ask you to allow “Install unknown apps” for that app.
3. The first time, the app asks for “All files access” to save each EPUB next to its PDF. Without that permission, the EPUBs go to Download/pdf-epub/.

It updates from within the app and is uninstalled like any other.

## 🔒 Verify the download

The Release includes SHA256SUMS.txt (the checksums of all the files) and a .minisig signature for each file. The app runs these same checks before installing an update.

SHA-256 checksum. On Windows (PowerShell), compare the result with the file’s line in SHA256SUMS.txt:

```powershell
Get-FileHash .\pdf-epub-{VERSION}-windows-x64-instalador.exe -Algorithm SHA256
```

On Linux, with SHA256SUMS.txt in the same folder:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

Signature, with [minisign](https://github.com/jedisct1/minisign) (public key: RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk):

```bash
minisign -Vm <file> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk
```

Build provenance attestation (it proves the repository’s GitHub Actions workflow built it), with the [GitHub CLI](https://github.com/cli/cli):

```bash
gh attestation verify <file> -R dmgtools/pdf-epub
```

APK: the certificate’s SHA-256 fingerprint, as shown by `apksigner verify --print-certs` ([apksigner](https://android.googlesource.com/platform/tools/apksig)), must be:

```text
58:13:33:21:8E:A0:86:78:11:EB:9E:93:C7:CA:6B:DF:3F:74:C6:60:7F:8F:C9:F1:15:3D:B0:37:7E:38:BA:55
```

Licenses: each package carries LICENCIAS-DE-TERCEROS.txt inside, with those of the libraries the app uses.

More information: https://github.com/dmgtools/pdf-epub
