[Castellano](README.md) · [Català](README_ca.md) · **English**

[![Version](https://img.shields.io/github/v/release/dmgtools/pdf-epub?label=version&color=blue)](https://github.com/dmgtools/pdf-epub/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
[![Platforms: Windows, Linux and Android](https://img.shields.io/badge/platforms-Windows%20%C2%B7%20Linux%20%C2%B7%20Android-lightgrey)](#-download)
[![Build status](https://img.shields.io/github/actions/workflow/status/dmgtools/pdf-epub/compilar.yml?label=build)](https://github.com/dmgtools/pdf-epub/actions/workflows/compilar.yml)
[![Test status](https://img.shields.io/github/actions/workflow/status/dmgtools/pdf-epub/pruebas.yml?branch=main&label=tests)](https://github.com/dmgtools/pdf-epub/actions/workflows/pruebas.yml)

# <img src="ui/icono/pdf-epub.svg" alt="" width="48" height="48" align="center"> Conversor PDF a EPUB

Turns your PDFs into **EPUB** e-books on your own computer, **offline** and without questions: drop a PDF, several, or a folder, and each EPUB appears next to its PDF, with the same name. For **Windows, Linux and Android**, in Spanish, Catalan and English.

![Home screen of Conversor PDF a EPUB](docs/capturas/en/escritorio-inicio.png)

## 📥 Download

<!--
  MAINTENANCE: the download links in this table carry the version (v1.0.5 in the folder and 1.0.5 in each file
  name). When publishing each new version, change them here and in README.md and README_ca.md.
-->

| System | Download | For whom | Updates itself |
|---|---|---|---|
| 🪟 **Windows**<br>10 and 11 | [![Download the installer for Windows](https://img.shields.io/badge/Download-.exe-0078D6?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-windows-x64-instalador.exe) | **Installer** (recommended).<br>No administrator rights needed | ✅ |
| | [![Download the portable version for Windows](https://img.shields.io/badge/Download-.zip-0078D6?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-windows-x64-portable.zip) | **Portable**: no install,<br>unzip and open | ❌ Notifies |
| 🐧 **Linux**<br>64-bit | [![Download the .deb package](https://img.shields.io/badge/Download-.deb-A81D33?logo=debian&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub_1.0.5_amd64.deb) | Ubuntu 22.04+,<br>Debian 12+, Linux Mint… | ✅ |
| | [![Download the .rpm package](https://img.shields.io/badge/Download-.rpm-51A2DA?logo=fedora&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-1.x86_64.rpm) | Fedora, AlmaLinux,<br>Rocky and RHEL 9+, openSUSE | ✅ |
| | [![Download the AppImage](https://img.shields.io/badge/Download-AppImage-2E7EBF?logo=appimage&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-x86_64.AppImage) | Any distribution<br>with glibc 2.34+, no install | ✅ |
| | [![Download the .tar.gz archive](https://img.shields.io/badge/Download-.tar.gz-FCC624?logo=linux&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-linux-x86_64.tar.gz) | No install:<br>extract and open | ❌ Notifies |
| 🤖 **Android**<br>9 or later | [![Download the APK for Android](https://img.shields.io/badge/Download-APK-3DDC84?logo=android&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-android-arm64.apk) | Phones and tablets<br>(arm64) | ✅ |

> [!TIP]
> Not sure which one? On Windows, the **installer**; on Ubuntu or Linux Mint, the **.deb**; on your phone, the **APK**.

All the files, with their checksums, their signatures and the installation instructions (`INSTALAR-<version>_en.txt`), are on the [latest release page](https://github.com/dmgtools/pdf-epub/releases/latest).

## 🧩 Install

**🪟 Windows.** Open the installer and follow the steps. It uses the Windows language and does not ask for administrator rights. Afterwards, the app is in the Start menu as **“pdf→epub”**. The portable version is not installed: unzip the `.zip` and open `pdf-epub-app.exe`.

> [!WARNING]
> Windows SmartScreen may warn that the installer is “not commonly downloaded”, because it has no commercial signing certificate. Click “More info › Run anyway”. If you want to be sure first, [verify the download](#-security-and-privacy).

**🐧 Linux.** In a terminal, in the folder with the download:

```bash
sudo apt install ./pdf-epub_*_amd64.deb              # Ubuntu, Debian, Linux Mint
sudo dnf install ./pdf-epub-*.x86_64.rpm             # Fedora, AlmaLinux, Rocky, RHEL
sudo zypper install --allow-unsigned-rpm ./pdf-epub-*.x86_64.rpm   # openSUSE
chmod +x pdf-epub-*-x86_64.AppImage && ./pdf-epub-*-x86_64.AppImage  # AppImage
```

The app shows up in the applications menu as **“pdf->epub”**.

**🤖 Android.** Open the APK from your browser or file manager and allow “Install unknown apps” when asked. The first time, the app asks for **“All files access”** to save each EPUB next to its PDF; if you don’t grant it, the EPUBs go to the `Download/pdf-epub/` folder.

## 🚀 Use

1. Open the app and **drop** PDFs or folders on the window, or click “Choose PDF…” or “Choose folder…”.
2. The conversion starts on its own. If you drop more PDFs in the meantime, they are queued.
3. When it finishes, the summary shows how each file went. From there you can open each EPUB or the folder.

**Without opening the app:** right-click a PDF or a folder › **“pdf->epub”** (in Windows 11, under “Show more options”). On Android, when you tap a PDF, “Open with” or “Share” › **“pdf->epub”**.

| Converting | Summary | Android |
|---|---|---|
| <img src="docs/capturas/en/escritorio-convirtiendo.png" width="300" alt="Converting screen: each file with its progress and the total"> | <img src="docs/capturas/en/escritorio-resumen.png" width="300" alt="Summary screen in dark theme: cards by status and list of EPUBs created"> | <img src="docs/capturas/en/android-inicio.png" width="140" alt="Home screen on Android"> |

What the summary can show:

| Status | What it means |
|---|---|
| 🟢 Converted | The EPUB is done |
| 🟢 Already existed | There was already an EPUB with that name and it was left untouched |
| 🟠 OCR, please check | It was a scan and the text recognition has doubts: the text may contain errors |
| 🟠 As images | Each page is an image (comics, magazines, maps) |
| 🔴 Protected | The PDF asks for a password to open: it is not converted |
| 🔴 Error | The file is damaged, is not a PDF, exceeds the limits for each PDF, or the folder can’t be written to (the reason shows in the row) |

Shortcuts on Windows and Linux: `Ctrl+O` choose PDF, `Ctrl+Shift+O` choose folder, `Ctrl+,` Settings, `Esc` go back, `Page Up` and `Page Down` scroll.

## ✨ What it does

- **An EPUB like a store-bought one:** cover, navigable table of contents, chapters, reflowing paragraphs, italics and bold, images in place, pop-up footnotes, and no headers, footers or page numbers.
- **Reads scanned PDFs** with text recognition (OCR), also offline.
- **Comics, magazines and maps** are converted page by page, as images.
- **Books in Spanish, Catalan and English:** it detects the language and uses it to join hyphenated words and for the text it adds to the book (“Contents”, “Cover”…).
- **Updates itself** and only installs a new version after checking that it is authentic.

> [!NOTE]
> The app does not translate: the EPUB comes out in the language of the PDF. It also doesn’t open PDFs that ask for a password to open; those that only block printing or copying are converted.

## ⚙️ Settings

Open them with the gear at the top right. Changes are saved at once and the app asks nothing while converting. The app language follows the system’s (Spanish, Catalan or English; any other, English) and is changed in **Settings › Application › Language**.

<details>
<summary>All the options</summary>

| Option | Values (the first is the default, unless stated) |
|---|---|
| Conversion mode | Automatic · Reflowable text (book) · Pages as images |
| OCR (text recognition) | Only on pages without text · Never · Always |
| Language of the books | Automatic · Castellano · Català · English |
| Include images | Yes · No |
| Image quality | Balanced (1200 px) · High (1600 px) · Light (800 px) · Original |
| Cover (the first page of the PDF) | Yes · No |
| Remove headers, footers and page numbers | Yes · No |
| Pop-up footnotes | Yes · No |
| Text style | Classic (justified) · Modern (no indent) |
| If the EPUB already exists | Leave it as it is · Replace it · Create “Book (2).epub” |
| Include subfolders | Yes · No |
| Open the folder when finished | No · Yes |
| Limits for each PDF (Security section) | Normal (up to 2 GB, 10,000 pages and 2 hours) · Strict (200 MB, 2,000 pages and 20 minutes; for PDFs of doubtful origin) · No limits |
| “pdf->epub” in the context menu | Yes with the installer, the `.deb` and the `.rpm`; No in the portable version, the [AppImage](https://github.com/AppImage/AppImageSpec) and the `.tar.gz` |
| When using “pdf->epub” from outside the app | Show the window · In the background (just an icon next to the clock and a notification when done) |
| Language (of the app) | System default · Español · Català · English |
| Theme | System default · Light · Dark |
| Text size | System default · Custom (80 to 225%) |
| Check for updates on startup | Yes · No |

</details>

## ❓ FAQ

| Question | Answer |
|---|---|
| Does it need the internet? | No. Converting never uses the network; it works the same in airplane mode. |
| Where does the EPUB go? | Next to the PDF, with the same name (`My book.pdf` → `My book.epub`). On Android without “All files access”, to `Download/pdf-epub/`. |
| Does it change my PDF? | Never. And if you cancel, no half-written EPUB is left. |
| How does it update? | It tells you about new versions (it checks at most once a day) and updates when you click “Update”. The portable version and the `.tar.gz` only notify. |
| Why does an EPUB say “OCR, please check”? | The PDF was a scan and the text recognition is unsure about enough words. Check the text in your reader. |

## 🔒 Security and privacy

- **Your books never leave your computer.** The network is only used to check for updates, without sending anything of yours. No telemetry, accounts or ads.
- **The updater only installs** if the SHA-256 checksum and the [minisign](https://github.com/jedisct1/minisign) signature of the download match.
- **A malicious PDF can do very little:** the app runs no JavaScript, opens no attachments, copies no external links, and the EPUB comes out clean (new text and images). The only real risk is a PDF crafted for a [PDFium](https://pdfium.googlesource.com/pdfium/) bug not yet fixed: keep the app up to date and, with PDFs of doubtful origin, choose *Settings › Security › Limits for each PDF › Strict*. More in [SECURITY_en.md](SECURITY_en.md#-malicious-pdfs).

To verify a download yourself, with [minisign](https://github.com/jedisct1/minisign) and the [GitHub CLI](https://github.com/cli/cli) (`SHA256SUMS.txt` and the `.minisig` files are in the [Release](https://github.com/dmgtools/pdf-epub/releases/latest)):

```powershell
Get-FileHash .\<file> -Algorithm SHA256        # Windows: compare it with the one in SHA256SUMS.txt
```

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing   # Linux
minisign -Vm <file> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk
gh attestation verify <file> -R dmgtools/pdf-epub
gh attestation verify <file> --owner danimagan      # up to 1.0.4, published from the previous account
```

To report a security issue, see [SECURITY_en.md](SECURITY_en.md).

## 🛠️ Development

Written in [Rust](https://github.com/rust-lang/rust), with the interface in [Slint](https://github.com/slint-ui/slint). It includes the `pdf-epub` terminal command, for use in scripts. How to build, the command, the architecture and the tests: [technical notes](docs/NOTAS-TECNICAS_en.md). The changes in each version, in Spanish: [CHANGELOG.md](CHANGELOG.md).

## 🙏 Credits

It reads PDFs with [PDFium](https://pdfium.googlesource.com/pdfium/) (built by [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), recognizes text with the [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) models from [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) on [ONNX Runtime](https://github.com/microsoft/onnxruntime), and draws the interface with [Slint](https://github.com/slint-ui/slint). The full list, with their licenses, is in the [technical notes](docs/NOTAS-TECNICAS_en.md#-libraries-and-tools) and in the app’s “About” screen.

## 📄 License

[MIT](LICENSE) © 2026 dmgtools. Third-party libraries keep their own licenses.
