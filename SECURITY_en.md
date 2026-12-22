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
- **PDFs are treated as untrusted input.** They are read with [PDFium](https://pdfium.googlesource.com/pdfium/), in the [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) build without JavaScript or XFA; the file’s `%PDF-` signature is checked; text that goes into the EPUB is escaped as XML; a PDF with an open password is not opened; and each PDF has size, page and time limits. Further down: [what happens with a malicious PDF](#-malicious-pdfs).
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

## 🦠 Malicious PDFs

A PDF is not a program and doesn’t “infect” other files. A malicious PDF can attack in four ways:

| Way | What the app does |
|---|---|
| JavaScript or XFA forms | 🟢 Doesn’t work: the app’s [PDFium](https://pdfium.googlesource.com/pdfium/) is built without JavaScript ([V8](https://github.com/v8/v8)) or XFA |
| Attachments (`.exe`, documents with macros) or actions that open programs (`/Launch`) | 🟢 The app never extracts or opens attachments |
| Trap links (phishing, downloads) | 🟢 They don’t reach the EPUB: the app only creates internal links (contents, notes); the PDF’s external links are not copied |
| A PDF crafted for a [PDFium](https://pdfium.googlesource.com/pdfium/) bug (when reading fonts or images) | 🟠 The only real risk |

**The remaining risk.** Converting means reading the whole PDF with [PDFium](https://pdfium.googlesource.com/pdfium/), just like opening it in a reader, even if you don’t see it. If a PDF exploited a [PDFium](https://pdfium.googlesource.com/pdfium/) bug not yet fixed in the version the app carries, it could run code with your permissions, because [PDFium](https://pdfium.googlesource.com/pdfium/) doesn’t run isolated (*sandbox*). It is unlikely: almost all PDF malware targets Adobe Acrobat or Foxit, or tricks you with attachments and links; attacks on [PDFium](https://pdfium.googlesource.com/pdfium/) target Chrome and nearly always need JavaScript, which isn’t there. The most likely outcome with such a PDF is that the conversion ends in an error (“The PDF is damaged and cannot be opened”) or that the app closes.

**The EPUB comes out clean.** Text is copied as text (escaped as XML) and images are not copied as they are: they are redrawn and saved as new JPEG or PNG files. Nothing from the original PDF goes into the EPUB.

**What the app does to reduce the risk:**

- **It carries its own [PDFium](https://pdfium.googlesource.com/pdfium/) and keeps it up to date.** The [`pdfium.yml`](.github/workflows/pdfium.yml) workflow warns every week if [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) publishes a new version. On Windows and Linux the app never uses a system [PDFium](https://pdfium.googlesource.com/pdfium/), which could be old and unpatched.
- **Limits for each PDF** (*Settings › Security*): size, pages and time. “Normal” (default): 2 GB, 10,000 pages and 2 hours; “Strict”: 200 MB, 2,000 pages and 20 minutes; or “No limits”. A PDF that exceeds a limit is not converted and shows as an error with the reason.

> [!TIP]
> Keep the app up to date and, with PDFs of doubtful origin, choose the **Strict** limits.

> [!NOTE]
> Size and pages are checked before converting; time, between one page and the next, so a single page that never ends is not cut off. Memory is not limited: that would require isolating [PDFium](https://pdfium.googlesource.com/pdfium/) in another process, and today it isn’t.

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

- Releases are created by the [`compilar.yml`](.github/workflows/compilar.yml) workflow when a `vX.Y.Z` tag is pushed, and only if the tests of each package pass first on Windows, Linux and an Android emulator. It computes the checksums, makes the attestation with [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance) and signs each file with [minisign](https://github.com/jedisct1/minisign), checking each signature with the app’s public key.
- The [minisign](https://github.com/jedisct1/minisign) secret key and the APK keystore are in GitHub Actions secrets and in a copy kept by the author outside the repository. **No secret key is in the repository.**
- Everything external that goes inside the packages or is used to build them has its version and SHA-256 checksum pinned in the scripts, and is rejected if it doesn’t match: [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), [ONNX Runtime](https://github.com/microsoft/onnxruntime) (Microsoft’s official package), the [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) models from [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), [nfpm](https://github.com/goreleaser/nfpm), the [AppImage](https://github.com/AppImage/AppImageSpec) [type2-runtime](https://github.com/AppImage/type2-runtime) and [EPUBCheck](https://github.com/w3c/epubcheck).
- `Cargo.lock` is in the repository, and Windows and Linux are built with `--locked`; [ort](https://github.com/pykeio/ort) is pinned to a reviewed commit.

## ⚠️ What it doesn’t cover

- **The Windows installer has no commercial code signature:** SmartScreen warns that it is “not commonly downloaded”. Verify the download before opening it.
- **The `.rpm` files have no `rpm` signature:** their authenticity comes from the checksum, the [minisign](https://github.com/jedisct1/minisign) signature and the attestation. That’s why on openSUSE they are installed with `--allow-unsigned-rpm`.
- **On Android** you need to allow “Install unknown apps” and, to save the EPUB next to the PDF, “All files access”. The app only uses that permission to read the PDFs you give it and write the EPUBs.
