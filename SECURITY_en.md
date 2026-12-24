[Castellano](SECURITY.md) · [Català](SECURITY_ca.md) · **English**

# 🔒 Security policy

For **Conversor PDF a EPUB** (**pdf->epub**): the Windows, Linux and Android app, the `pdf-epub` command and the files in the [Releases](https://github.com/dmgtools/pdf-epub/releases).

## 📌 Supported versions

| Version | Support |
|---|---|
| The latest published one | ✅ Gets fixes |
| Earlier ones | ❌ Update before reporting |

## 📣 How to report a vulnerability

Use **[GitHub private reporting](https://github.com/dmgtools/pdf-epub/security/advisories/new)** (*Security › Report a vulnerability* tab). It is the only channel: there is no email for this. Explain what happens, with which version and system, and how to reproduce it. If a PDF is needed, describe how to generate it; don’t attach copyrighted books or personal documents.

> [!CAUTION]
> Don’t publish the details in an issue, a comment or a discussion until it is fixed.

Once fixed, a new version will be released and, if appropriate, a security advisory on GitHub.

## 🧱 How the app protects you

- **Converting doesn’t use the network.** The conversion core has no network code. Only the updater uses the network: it queries the GitHub API at most once a day and only downloads when you click “Update”.
- **Each PDF is read in an isolated process**, with no network, no access to your files and no way to open programs. It is always on and can’t be turned off. Details in [The isolated process](#-the-isolated-process).
- **PDFs are treated as untrusted input.** They are read with [PDFium](https://pdfium.googlesource.com/pdfium/), in the [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) build without JavaScript or XFA; the file’s `%PDF-` signature is checked; text that goes into the EPUB is escaped as XML; and each PDF has size, page, time and memory limits. Further down: [what happens with a malicious PDF](#-malicious-pdfs).
- **Passwords are not saved.** A protected PDF’s password is only in the memory of the app and of the process that reads it, never shows up in a message, and is forgotten when you convert or discard the list. In the terminal it is read from standard input, not from the command line, which other programs can see. The EPUB comes out without a password.
- **The PDF is never modified.** The EPUB is written to `<name>.epub.part` and renamed when finished; if it is cancelled or fails, it is deleted.
- **A single window:** app instances talk over `127.0.0.1` with a random key that only your user can read; a message without it is ignored.

**The updater only installs what is authentic**, and never without you clicking “Update”:

| Check | What it prevents |
|---|---|
| It only downloads from `https://github.com/dmgtools/pdf-epub/releases/download/`, over HTTPS, with file names without paths and at most 5 redirects | Downloads from elsewhere or writing outside its folder |
| Size limits (GitHub response, checksums, signature and file) | Filling up memory or disk |
| The SHA-256 checksum must match `SHA256SUMS.txt` | Corrupted or altered downloads |
| The [minisign](https://github.com/jedisct1/minisign) signature must be valid with the public key built into the app (checked with [minisign-verify](https://github.com/jedisct1/rust-minisign-verify)) | A tampered Release, even if the checksums are changed too |
| The signed comment must name that file (`file:<name>`) | Passing off an authentic file from another version or system |

If anything doesn’t match, it deletes the download and installs nothing. On Linux, the `.deb` and `.rpm` are installed with [polkit](https://github.com/polkit-org/polkit) (`pkexec`): the system asks for the password and the app never sees it. The Windows portable version and the `.tar.gz` don’t update themselves.

## 📦 The isolated process

The app never opens a PDF in its own process, neither to convert it nor to check it in the list: it creates a new one for each PDF and closes it when done. That process receives the PDF already open, read-only. **If it can’t be created, the PDF is not opened:** there is no non-isolated mode. The `pdf-epub` command does the same.

| | 🪟 Windows | 🐧 Linux | 🤖 Android |
|---|---|---|---|
| **How it is isolated** | Strict AppContainer (LPAC), inside a job | seccomp, Landlock and system limits | `isolatedProcess` service (another user, no permissions) and seccomp |
| **Use the network** | 🟢 It can’t | 🟢 It can’t | 🟢 It can’t |
| **Read your files** | 🟢 It can’t | 🟢 It can’t · 🟠 It can, without Landlock | 🟢 It can’t |
| **Create, change or delete files** | 🟢 Only in its own folder | 🟢 It can’t | 🟢 It can’t |
| **Open programs** | 🟢 It can’t | 🟢 It can’t | 🟢 It can’t |
| **Touch other processes** | 🟢 It can’t | 🟢 It can’t | 🟢 It can’t |
| **Memory** | Between 3 and 6 GB, depending on the cores | Between 7 and 16 GB of virtual memory, depending on the cores | Whatever Android allows |

- **Windows.** Its only permission is reading the Windows registry, which [ONNX Runtime](https://github.com/microsoft/onnxruntime) needs and which gives no access to files or the network. It can’t use the clipboard either.
- **Linux without Landlock.** Landlock arrived in Linux 5.13 and some distributions ship it turned off. Without it, the process still has no network and can’t write files or open programs, but **it could read your files**. The “About” screen says whether that is your case.
- **Cancelling and the time limit** close the process at once, even halfway through a page.

**What it returns isn’t trusted either.** The app checks it in three steps and, if anything is wrong, doesn’t save the EPUB:

1. **Images:** they arrive as plain color dots, with no format, and it is the app that turns them into JPEG and PNG files.
2. **Book:** the chapters, notes, internal links and images must exist and be like the ones the app makes.
3. **Finished EPUB:** before giving it its final name, the app checks that it only contains the files the app itself writes, with no scripts and no links leading outside the book.

## 🦠 Malicious PDFs

A PDF is not a program and doesn’t “infect” other files. A malicious PDF can attack in four ways:

| Way | What the app does |
|---|---|
| JavaScript or XFA forms | 🟢 Doesn’t work: the app’s [PDFium](https://pdfium.googlesource.com/pdfium/) is built without JavaScript ([V8](https://github.com/v8/v8)) or XFA |
| Attachments (`.exe`, documents with macros) or actions that open programs (`/Launch`) | 🟢 The app never extracts or opens attachments. If there are any, the list tells you |
| Trap links (phishing, downloads) | 🟢 They don’t reach the EPUB: the app only creates internal links (contents, notes); the PDF’s external links are not copied |
| A PDF crafted for a [PDFium](https://pdfium.googlesource.com/pdfium/) or OCR bug (when reading fonts or images) | 🟢 The malicious code stays in the isolated process |

**The remaining risk.** Converting means reading the whole PDF with [PDFium](https://pdfium.googlesource.com/pdfium/), just like opening it in a reader, even if you don’t see it. To reach your files, a PDF would have to exploit a [PDFium](https://pdfium.googlesource.com/pdfium/) or OCR bug not yet fixed and, on top of that, another one in the operating system that let it out of the isolated process. The most likely outcome with such a PDF is an error (“The PDF closed the protected process it was being read in: it may be damaged or malicious”), after which the app goes on with the others.

**What else the app does to reduce the risk:**

- **It carries its own [PDFium](https://pdfium.googlesource.com/pdfium/) and keeps it up to date.** The [`pdfium.yml`](.github/workflows/pdfium.yml) workflow warns every week if [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) publishes a new version. On Windows and Linux the app never uses a system [PDFium](https://pdfium.googlesource.com/pdfium/), which could be old and unpatched.
- **Limits for each PDF** (*Settings › Security*): size, pages and time. “Normal” (default): 2 GB, 10,000 pages and 2 hours; “Strict”: 200 MB, 2,000 pages and 20 minutes; or “No limits”. In the list, “Convert anyway” lifts the size and page limits for that PDF, not the time limit. The memory limit can’t be lifted.

> [!TIP]
> Keep the app and the system up to date and, with PDFs of doubtful origin, choose the **Strict** limits.

## 📸 Known limit: copying the screen

**Windows only.** [PDFium](https://pdfium.googlesource.com/pdfium/) needs the Windows graphics functions, so they can’t be taken away from the isolated process. A PDF that exploited a bug could use them to copy what is on the screen at that moment. It can’t send it anywhere: it can only leave it in its own folder or inside the EPUB, for example as an image.

> [!CAUTION]
> Don’t send anyone the EPUB of a suspicious PDF without looking at it first.

## 🧹 What it leaves on your computer

Passwords and the “Already converted” list are not saved. This does stay on Windows and Linux:

| What | Where | How to remove it |
|---|---|---|
| Your settings and the date of the last update check | Windows: `%APPDATA%\pdf-epub` · Linux: `~/.config/pdf-epub` | By hand, deleting the folder: uninstalling doesn’t remove it |
| Downloaded updates | Windows: `%LOCALAPPDATA%\pdf-epub\actualizacion` · Linux: `~/.cache/pdf-epub/actualizacion` | The app empties it on startup. After uninstalling, by hand |
| Context menu and “Open with” | Windows: your user’s registry · Linux: `~/.local/share` | When uninstalling, or with `--quitar-integracion` |
| Identity of the isolated process and its folder | Windows only: `%LOCALAPPDATA%\Packages\dmgtools.pdf-epub.aislado` | When uninstalling, or with `--quitar-integracion` |
| Copy of [PDFium](https://pdfium.googlesource.com/pdfium/) and the OCR, only if the app is on a network drive or a USB drive without permission support | Windows only: `%LOCALAPPDATA%\pdf-epub\aislado` | When uninstalling, or with `--quitar-integracion` |

The portable version, the [AppImage](https://github.com/AppImage/AppImageSpec) and the `.tar.gz` have no uninstaller: close the app, run it once with `--quitar-integracion` and delete the file or folder. On Android, everything goes when you uninstall the app. The EPUBs you have converted are never deleted.

## ✅ Verify a download

Each Release carries `SHA256SUMS.txt`, one `<file>.minisig` per file and a build provenance attestation. Better use more than one method:

| Method | What it proves | Command |
|---|---|---|
| SHA-256 checksum | That the file arrived whole and unchanged | Windows: `Get-FileHash .\<file> -Algorithm SHA256` · Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing` |
| [minisign](https://github.com/jedisct1/minisign) signature | That the project key signed it | `minisign -Vm <file> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk` |
| Build provenance attestation, with the [GitHub CLI](https://github.com/cli/cli) | That this repository’s GitHub Actions workflow built it | `gh attestation verify <file> -R dmgtools/pdf-epub` |

[minisign](https://github.com/jedisct1/minisign) public key: `RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk`

**Android APK.** The certificate’s SHA-256 fingerprint, as shown by `apksigner verify --print-certs` ([apksigner](https://android.googlesource.com/platform/tools/apksig)), must be:

```text
58:13:33:21:8E:A0:86:78:11:EB:9E:93:C7:CA:6B:DF:3F:74:C6:60:7F:8F:C9:F1:15:3D:B0:37:7E:38:BA:55
```

## 🔑 Publishing and keys

- Releases are created by the [`compilar.yml`](.github/workflows/compilar.yml) workflow when a `vX.Y.Z` tag is pushed, and only if the tests of each package pass first on Windows, Linux and an Android emulator.
- **Signing is a separate job.** `firmar` is the only one that receives the keys, and it has no permission to write to the repository: it signs the APK, computes the checksums and signs each file with [minisign](https://github.com/jedisct1/minisign), checking each signature with the app’s public key. `publicar`, the one that creates the Release, receives no keys: it checks the checksums again and makes the attestation with [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance).
- The [minisign](https://github.com/jedisct1/minisign) secret key and the APK keystore are in GitHub Actions secrets and in a copy kept by the author outside the repository. **No secret key is in the repository.**
- **Nothing changes unnoticed.** GitHub actions are pinned by SHA, not by a tag that can be moved; [Inno Setup](https://github.com/jrsoftware/issrc), by version and SHA-256 checksum; and what is published is built in full, without a cache.
- Everything external that goes inside the packages or is used to build them has its version and SHA-256 checksum pinned in the scripts, and is rejected if it doesn’t match: [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), [ONNX Runtime](https://github.com/microsoft/onnxruntime) (Microsoft’s official package), the [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) models from [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), [nfpm](https://github.com/goreleaser/nfpm), the [AppImage](https://github.com/AppImage/AppImageSpec) [type2-runtime](https://github.com/AppImage/type2-runtime) and [EPUBCheck](https://github.com/w3c/epubcheck).
- `Cargo.lock` is in the repository, and Windows and Linux are built with `--locked`; [ort](https://github.com/pykeio/ort) is pinned to a reviewed commit.

## ⚠️ What it doesn’t cover

- **The Windows installer has no commercial code signature:** SmartScreen warns that it is “not commonly downloaded”. Verify the download before opening it.
- **The `.rpm` files have no `rpm` signature:** their authenticity comes from the checksum, the [minisign](https://github.com/jedisct1/minisign) signature and the attestation. That’s why on openSUSE they are installed with `--allow-unsigned-rpm`.
- **On Android** you need to allow “Install unknown apps” and, to save the EPUB next to the PDF, “All files access”. The app only uses that permission to read the PDFs you give it and write the EPUBs.
