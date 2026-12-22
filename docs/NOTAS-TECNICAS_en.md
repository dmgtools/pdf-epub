[Castellano](NOTAS-TECNICAS.md) · [Català](NOTAS-TECNICAS_ca.md) · **English**

# 🧩 Technical notes

How **Conversor PDF a EPUB** (**pdf->epub**) is built inside, and how it is compiled, tested and released. To use the app, the [README](../README_en.md) is enough. If anything here disagrees with the code, the code wins (names and comments in the code are in Spanish).

## 🧭 Architecture

A [Cargo](https://github.com/rust-lang/cargo) workspace in [Rust](https://github.com/rust-lang/rust) (2024 edition) with three crates:

| Crate | What it is |
|---|---|
| `crates/nucleo` | The conversion: PDF → book model → EPUB. **No UI and no network.** It takes `Opciones`, reports progress with `Evento` and returns an `Estado`; cancelling is an `AtomicBool` checked between pages |
| `crates/cli` | The `pdf-epub` command (depends only on `nucleo`) |
| `crates/app` | The app with [Slint](https://github.com/slint-ui/slint), the same on Windows, Linux and Android (on Android, the `libpdfepub.so` library) |

| Where | What’s there |
|---|---|
| `crates/nucleo/src` | `lib.rs` (convert, batches, safe writing), `pdf.rs` (reading with [PDFium](https://pdfium.googlesource.com/pdfium/)), `maqueta.rs` (paragraphs, headings, notes, chapters), `ocr.rs`, `idioma.rs`, `libro.rs` (intermediate model), `epub.rs` and `fijo.rs` (reflowable and fixed-layout EPUB) |
| `crates/app/src` | `escritorio.rs` and `android.rs` (startup), `comun.rs` and `trabajo.rs` (queue and conversion), `instancia.rs` (single window), `bandeja.rs` (background mode), `integracion.rs` (context menu and “Open with”), `paquete.rs` (how it is installed), `sistema.rs` (language, text size, opening files), `ajustes.rs` (`config.toml`), `actualizador.rs` and `actualizaciones.rs`, `soltar_wayland.rs` |
| `ui/` | Screens in `.slint`, `fluent/` (Windows and Linux) and `material/` (Android) styles, `.po` translations and icon |
| `android/` | The minimal [Java](https://github.com/openjdk/jdk) layer (`MainActivity`, `ServicioConversion`, `ProveedorArchivos`), the manifest and the APK scripts |
| `packaging/` | Windows ([Inno Setup](https://github.com/jrsoftware/issrc)), Linux and the `instalar/INSTALAR*.md` template |
| `herramientas/` | `recursos.sh`, `validar-epub.sh`, `probar-actualizacion.sh`, `traducciones.py`… |

[Cargo](https://github.com/rust-lang/cargo) features: `ocr` in `nucleo` (default); `actualizador` in the app (default); `pruebas-actualizacion` (only for testing the updater, never in released versions); `play` (skeleton of a Google Play variant, not released).

## 🔄 How a PDF is converted

1. **Validate:** `%PDF-` signature at the start of the file; if the `.epub` already exists, it is kept, replaced or numbered; size and page limits (`Limites`, in `Opciones`: normal, strict or none). The time limit is checked between pages, like cancelling; exceeding any of the three gives `Error::Limite`.
2. **Choose the mode:** with 50 or more characters per page (in a sample), reflowable text. With fewer, a few pages go through OCR: if prose comes out (about 600 letters per page), it is a scanned book; if not, pages as images.
3. **Read** with [PDFium](https://pdfium.googlesource.com/pdfium/): lines with size, bold and italic; images rendered from their area (respecting rotations and transparency); vector drawings as images; bookmarks and metadata.
4. **Lay out** (heuristics): body and headings by font size; headers, footers and page numbers removed; paragraphs by indent and gaps, also across pages; hyphenated words joined (and the Catalan *ela geminada*); footnotes; printed indexes linked.
5. **Language:** detected by counting function words; it decides hyphenation and the text added to the EPUB, in the book’s language.
6. **Write** the EPUB 3 by hand (own ZIP and XML): `nav.xhtml`, `toc.ncx`, *page-list*, cover, accessibility metadata. It is written to `<name>.epub.part` and renamed when finished. The same PDF always gives the same EPUB.

**OCR.** [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny models from [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) in [ONNX](https://github.com/onnx/onnx), run with [ONNX Runtime](https://github.com/microsoft/onnxruntime) through [ort](https://github.com/pykeio/ort) in `load-dynamic` mode: the library and the models are only loaded if there are scanned pages. It is limited to Spanish, Catalan and English characters, and the opening `¡` and the `l·l` are fixed. Several engines run in parallel depending on the cores. With an average confidence below 0.90, the status is “OCR, please check”.

## ⌨️ The `pdf-epub` command

The same core, without a window: `pdf-epub [options] <file.pdf | folder>...`. Each EPUB goes next to its PDF. The options are in Spanish:

| Option | What it does |
|---|---|
| `--modo <auto\|texto\|paginas>` | Reflowable text or pages as images (default: depending on the PDF) |
| `--sustituir` · `--numerar` | If the `.epub` exists: replace it, or create `name (2).epub` (by default it is kept) |
| `--sin-subcarpetas` · `--sin-imagenes` · `--sin-portada` · `--con-cabeceras` | No subfolders, no images, no cover, keep headers and footers |
| `--imagenes-px <n>` | Longest side of images (1200; `0` = original) |
| `--estilo <clasico\|moderno>` · `--idioma <es\|ca\|en>` | Text style and language of the books (detected by default) |
| `--sin-ocr` · `--ocr-todas` | No OCR, or OCR on every page |
| `--notas-al-final` | Notes as plain links, without a pop-up |
| `--limites <normal\|estricto\|ninguno>` | Limits for each PDF: normal (2 GB, 10,000 pages and 2 hours; default), strict (200 MB, 2,000 pages and 20 minutes) or none |
| `--max-mb <n>` · `--max-paginas <n>` · `--max-minutos <n>` | Changes a single limit (`0` = no limit). They apply in order: `--limites estricto --max-paginas 500` leaves 200 MB, 500 pages and 20 minutes |
| `--ocr <folder>` · `--pdfium <folder>` | Where the OCR and [PDFium](https://pdfium.googlesource.com/pdfium/) are (default: next to the executable) |
| `--simulacion` | Says what it would do, without writing anything |
| `-h` · `-V` | Help and version |

Exits with 0 if all goes well, 1 if any file fails and 2 if the options are invalid. It is in the `PATH` with the `.deb` and `.rpm`; on Windows, in the installation folder (`pdf-epub.exe`); in the [AppImage](https://github.com/AppImage/AppImageSpec), with `./pdf-epub-<version>-x86_64.AppImage pdf-epub book.pdf`.

## 🔨 Build

`herramientas/recursos.sh <linux-x64|win-x64|android-arm64|android-x64>` downloads what the app carries inside and checks its SHA-256, pinned in the script (if a cached file, in `recursos/.descargas`, doesn’t match because it is from another version, it downloads it again):

| What | From | Version |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) | [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) builds, without [V8](https://github.com/v8/v8) or XFA | `chromium/8206` |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Microsoft’s official package published on nuget.org | 1.32.0 |
| OCR models | Official [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny (`det.onnx`, `rec.onnx`); the dictionary is in `recursos/ocr/` | — |

To keep up, [`pdfium.yml`](../.github/workflows/pdfium.yml) (“PDFium al día”, PDFium up to date) checks every Monday whether [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) has published a newer [PDFium](https://pdfium.googlesource.com/pdfium/) than the one in `recursos.sh` and, if so, opens an issue (one per version) with the steps to update it.

```bash
herramientas/recursos.sh linux-x64
PDF_EPUB_COPIAR=1 herramientas/recursos.sh linux-x64   # also copies them to target/release
cargo build --release -p pdf-epub-app -p pdf-epub
```

| Platform | How it is built |
|---|---|
| 🪟 Windows | On GitHub Actions (Windows Server 2025). `packaging/windows/empaquetar.ps1` makes the `.zip` and the [Inno Setup](https://github.com/jrsoftware/issrc) installer (`instalador.iss`): per user, in the Windows language, without asking |
| 🐧 Linux | `packaging/linux/compilar-almalinux.sh`, inside AlmaLinux 9 (glibc 2.34) so it works on any later distribution. `empaquetar.sh` makes the `.deb` and `.rpm` with [nfpm](https://github.com/goreleaser/nfpm), the [AppImage](https://github.com/AppImage/AppImageSpec) ([squashfs](https://github.com/plougher/squashfs-tools) image with the [type2-runtime](https://github.com/AppImage/type2-runtime), no `libfuse2`) and the `.tar.gz` |
| 🤖 Android | `android/construir-apk.sh`, without [Gradle](https://github.com/gradle/gradle): [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), `aapt2`, `javac`, `d8`, `zipalign` and [apksigner](https://android.googlesource.com/platform/tools/apksig). Minimum Android 9 (SDK 28), target SDK 36 |

## 🚀 Releasing a version

1. Bump the version in `Cargo.toml` (`[workspace.package] version`). It is the only place: the installer, the APK (`versionCode`) and the app take it from there.
2. Add at the top of `CHANGELOG.md` a `## [x.y.z] - YYYY-MM-DD` section, with `###` headings inside, and its link at the end. The CHANGELOG is written only in Spanish (there is no `_ca` or `_en`). CI takes the Release notes from it: from the `## ` line containing the version to the next `## `. [`herramientas/notas-release.sh`](../herramientas/notas-release.sh) adds the download tables, the installation instructions and the signatures below.
3. In `README.md`, `README_ca.md` and `README_en.md`, change the version in the seven links of the download table: `v<version>` in the folder and `<version>` in each file name.
4. Push the `vx.y.z` tag. [`compilar.yml`](../.github/workflows/compilar.yml) builds, tests each package, checks that the tag matches `Cargo.toml`, generates `INSTALAR-<version>` (`.md` and `.txt`, three languages), `SHA256SUMS.txt`, the attestation and the [minisign](https://github.com/jedisct1/minisign) signatures, and publishes the Release.

It needs the `MINISIGN_SECRET_KEY`, `MINISIGN_PASSWORD`, `ANDROID_KEYSTORE` and `ANDROID_KEYSTORE_PASSWORD` secrets.

## 🔁 The updater

1. `paquete.rs` knows how the app is installed from the `instalacion` file next to the executable (`instalador`, `portable`, `deb`, `rpm`, `tar.gz`), from `$APPIMAGE` or by being Android.
2. On startup (at most every 24 hours, if enabled) or with “Check now”, it requests `https://api.github.com/repos/dmgtools/pdf-epub/releases/latest`.
3. When you click “Update”, it downloads `SHA256SUMS.txt`, the signature and the file for its system, and only goes on if the checksum, the signature (public key in `CLAVE_PUBLICA`, `actualizador.rs`) and the signed name match.
4. It installs: Windows, the installer silently with `/REABRIR=1` (keeps the app language); `.deb` and `.rpm`, the package manager with `pkexec`; [AppImage](https://github.com/AppImage/AppImageSpec), by replacing the file; Android, the system installer. The portable version and the `.tar.gz` only notify.

## 🖥️ Per-system details

- **Interface language** (`sistema.rs`, `idioma_de_locale`): Spanish, Catalan or English depending on the system language; any other, English. The Windows installer uses the same rule (`LanguageDetectionMethod=uilanguage`, English first in `[Languages]`) and, when installing or reinstalling, runs `pdf-epub-app --integrar sistema`, which sets the app to “System default”; when updating from the app it passes `conservar` (keep).
- **Drag and drop:** [winit](https://github.com/rust-windowing/winit) only delivers dropped files on Windows and [X11](https://gitlab.freedesktop.org/xorg/lib/libx11). On [Wayland](https://gitlab.freedesktop.org/wayland/wayland), `soltar_wayland.rs` listens to `wl_data_device` with [wayland-client](https://github.com/Smithay/wayland-rs), on its own queue over the window’s connection and in another thread; it accepts `text/uri-list` and passes the `file://` paths to the window.
- **WSL:** you can’t drag from Windows File Explorer onto a Linux app in WSL. That is a WSL limitation, not the app’s; use “Choose PDF…” or the Windows version.
- **`Page Up` and `Page Down`** (desktop): `app.slint` picks them up and each scrolling screen moves its view with `Desplazar.pagina` (`tema.slint`), by 90% of what is visible, without going past either end.
- **Where it looks for [PDFium](https://pdfium.googlesource.com/pdfium/)** (`pdf.rs`, `cargar_pdfium`): in this order, the `--pdfium` folder (command only), the `PDF_EPUB_PDFIUM` variable, and the executable’s `lib/` and folder. On Windows and Linux it never uses the system one, which could be old and lack security fixes; if it can’t find it, it gives `Error::SinPdfium`. On Android it does, because there “the system one” is the one inside the APK.
- **Single window:** the first instance listens on `127.0.0.1` with a random key; the others hand it their files and exit.

## 🧪 Tests

| What | Where |
|---|---|
| `cargo clippy` (warnings as errors) and `cargo test --workspace`; converts the two PDFs in `tests/corpus` and validates them with [EPUBCheck](https://github.com/w3c/epubcheck) 5.4.0 | [`pruebas.yml`](../.github/workflows/pruebas.yml), on every push |
| Windows: install, context menu, convert, update, uninstall and portable, on Windows Server 2022 and 2025 | `packaging/windows/probar.ps1` |
| Linux: install, convert, open the window ([X11](https://gitlab.freedesktop.org/xorg/lib/libx11) and [Wayland](https://gitlab.freedesktop.org/wayland/wayland)) and uninstall on Ubuntu, Debian, AlmaLinux, Fedora, openSUSE and Arch | `packaging/linux/probar.sh` and `probar-en-contenedores.sh` ([podman](https://github.com/containers/podman)) |
| Android: “Open with” a text PDF and a scanned one on an Android 15 emulator | `android/probar-emulador.sh` |
| End-to-end updater, with a server that mimics GitHub (`--manipular` checks that it rejects a modified file) | `herramientas/probar-actualizacion.sh` |

The package tests run in [`compilar.yml`](../.github/workflows/compilar.yml) and the Release is only published if they pass.

## 🧠 Design decisions

| Decision | Why |
|---|---|
| [Rust](https://github.com/rust-lang/rust) and [Slint](https://github.com/slint-ui/slint) | A light native executable, with the same core and the same interface on the three platforms |
| [PDFium](https://pdfium.googlesource.com/pdfium/) | Gives text with position and style, images, bookmarks and metadata, under a BSD license and with binaries for the three platforms |
| Hand-written EPUB | Full control of the cover, table of contents, *page-list*, notes and CSS, with no dependencies |
| Own OCR on [ort](https://github.com/pykeio/ort) | The same accuracy as a full OCR library with far fewer dependencies; it uses Microsoft’s official [ONNX Runtime](https://github.com/microsoft/onnxruntime) |
| OCR always inside the package | It works offline from the first moment; it is only loaded when needed |
| `.epub.part` and rename | Cancelling or failing never leaves a half-written EPUB |
| No questions during a conversion | Everything comes from the settings: the same from the window, the context menu or “Open with” |
| [minisign](https://github.com/jedisct1/minisign) on top of SHA-256 | The checksum sits in the same Release; the signature, with the key outside GitHub, can’t be forged |
| Building Linux on AlmaLinux 9 | With glibc 2.34, a single package works from Ubuntu 22.04 and Debian 12 |
| Fluent on Linux, not the [Qt](https://code.qt.io/cgit/qt/qtbase.git/) style | [Slint](https://github.com/slint-ui/slint)’s `qt` style needs the [Qt](https://code.qt.io/cgit/qt/qtbase.git/) libraries at runtime; Fluent works the same on any desktop and package |

## 📚 Libraries and tools

| Component | What for | License |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)) and [pdfium-render](https://github.com/ajrcarey/pdfium-render) | Reading PDFs | BSD-3-Clause; MIT or Apache-2.0 |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) ([PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny models) | Recognizing scanned text | Apache-2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) and [ort](https://github.com/pykeio/ort) | Running the OCR models | MIT; MIT or Apache-2.0 |
| [Slint](https://github.com/slint-ui/slint), with [winit](https://github.com/rust-windowing/winit) and [FemtoVG](https://github.com/femtovg/femtovg) | Interface (with `AboutSlint` in “About”) | [Slint](https://github.com/slint-ui/slint) *Royalty-free*; Apache-2.0; MIT or Apache-2.0 |
| [Fluent System Icons](https://github.com/microsoft/fluentui-system-icons) and [Material Symbols](https://github.com/google/material-design-icons) | Icons (desktop and Android) | MIT; Apache-2.0 |
| [image](https://github.com/image-rs/image) and [zip](https://github.com/zip-rs/zip2) | EPUB images and ZIP file | MIT or Apache-2.0; MIT |
| [ureq](https://github.com/algesten/ureq), [rustls](https://github.com/rustls/rustls), [ring](https://github.com/briansmith/ring) and [webpki-roots](https://github.com/rustls/webpki-roots) | HTTPS to check for updates | MIT or Apache-2.0; Apache-2.0, ISC or MIT; ISC and Apache-2.0; CDLA-Permissive-2.0 |
| [sha2](https://github.com/RustCrypto/hashes), [minisign-verify](https://github.com/jedisct1/rust-minisign-verify) and [serde_json](https://github.com/serde-rs/json) | Checking checksum and signature; reading GitHub’s response | MIT or Apache-2.0; MIT; MIT or Apache-2.0 |
| [rfd](https://github.com/PolyMeilex/rfd), [arboard](https://github.com/1Password/arboard) and [sys-locale](https://github.com/1Password/sys-locale) | File dialogs, clipboard and system language | MIT; MIT or Apache-2.0; MIT or Apache-2.0 |
| [zbus](https://github.com/z-galaxy/zbus) and [wayland-client](https://github.com/Smithay/wayland-rs) | System notifications and drag and drop on [Wayland](https://gitlab.freedesktop.org/wayland/wayland) (Linux) | MIT |
| [windows-sys](https://github.com/microsoft/windows-rs) | Registry, file associations and notifications on Windows | MIT or Apache-2.0 |
| [jni](https://github.com/jni-rs/jni-rs) | Talking to the [Java](https://github.com/openjdk/jdk) part on Android | MIT or Apache-2.0 |
| [Inno Setup](https://github.com/jrsoftware/issrc), [nfpm](https://github.com/goreleaser/nfpm), [type2-runtime](https://github.com/AppImage/type2-runtime), [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [EPUBCheck](https://github.com/w3c/epubcheck) and [minisign](https://github.com/jedisct1/minisign) | Packaging, testing and signing (not inside the app) | — |

The app is [MIT](../LICENSE).
