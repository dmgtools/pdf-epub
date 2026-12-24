[Castellano](NOTAS-TECNICAS.md) · **Català** · [English](NOTAS-TECNICAS_en.md)

# 🧩 Notes tècniques

Com està fet per dins el **Conversor PDF a EPUB** (**pdf->epub**), com es compila, es prova i es publica. Per fer servir l'app n'hi ha prou amb el [README](../README_ca.md). Si alguna cosa d'aquí no coincideix amb el codi, mana el codi (els noms i els comentaris del codi són en castellà).

## 🧭 Arquitectura

*Workspace* de [Cargo](https://github.com/rust-lang/cargo) en [Rust](https://github.com/rust-lang/rust) (edició 2024) amb quatre crates:

| Crate | Què és |
|---|---|
| `crates/nucleo` | La conversió: PDF → model de llibre → EPUB. **Sense interfície ni xarxa.** Rep `Opciones`, avisa del progrés amb `Evento` i retorna un `Estado`; cancel·lar és un `AtomicBool`. La part que llegeix el PDF va a part: `convertir_con` rep la funció que ho fa |
| `crates/aislado` | El [procés aïllat](#-el-procés-aïllat) en què es llegeixen els PDF, a Windows, Linux i Android. El seu `Taller` llegeix (`leer`) o revisa (`analizar`) un PDF |
| `crates/cli` | L'ordre `pdf-epub` (depèn de `nucleo` i d'`aislado`) |
| `crates/app` | L'app amb [Slint](https://github.com/slint-ui/slint), la mateixa a Windows, Linux i Android (a Android, la biblioteca `libpdfepub.so`) |

| On | Què hi ha |
|---|---|
| `crates/nucleo/src` | `lib.rs` (convertir, lots, escriptura segura), `pdf.rs` (lectura amb [PDFium](https://pdfium.googlesource.com/pdfium/)), `maqueta.rs` (paràgrafs, títols, notes, capítols), `ocr.rs`, `idioma.rs`, `libro.rs` (model intermedi), `epub.rs` i `fijo.rs` (EPUB de text i de maquetació fixa) |
| `crates/aislado/src` | `proceso.rs` (vist des de l'app: llançar-lo, parlar-hi i tancar-lo), `hijo.rs` (vist des de dins), `mensajes.rs` (el que es diuen), `windows.rs`, `linux.rs` (com es tanca a dins, també a Android), `unix.rs` (com es llança a Linux) i `android.rs` |
| `crates/app/src` | `escritorio.rs` i `android.rs` (arrencada), `comun.rs` i `trabajo.rs` (llista, contrasenyes i conversió), `instancia.rs` (una sola finestra), `integracion.rs` (menú contextual i «Obre amb»), `paquete.rs` (com està instal·lada), `sistema.rs` (idioma, mida del text, obrir fitxers), `ajustes.rs` (`config.toml`), `actualizador.rs` i `actualizaciones.rs`, `soltar_wayland.rs`, `demo.rs` (dades d'exemple i captures) |
| `ui/` | Pantalles en `.slint`, estils `fluent/` (Windows i Linux) i `material/` (Android), traduccions `.po` i icona |
| `android/` | La capa mínima de [Java](https://github.com/openjdk/jdk) (`MainActivity`, `Aislado`, `ServicioConversion`, `ProveedorArchivos`), el manifest i els scripts de l'APK |
| `packaging/` | Windows ([Inno Setup](https://github.com/jrsoftware/issrc)), Linux, la plantilla `instalar/INSTALAR*.md` i els textos de `licencias/` |
| `herramientas/` | `recursos.sh`, `validar-epub.sh`, `probar-actualizacion.sh`, `licencias.py`, `traducciones.py`… |

Característiques de [Cargo](https://github.com/rust-lang/cargo): `ocr` a `nucleo` (per defecte); `actualizador` a l'app (per defecte); `pruebas-actualizacion` (només per provar l'actualitzador, mai en versions publicades); `play` (esquelet d'una variant per a Google Play, sense publicar).

## 🔄 Com es converteix un PDF

1. **Validar:** signatura `%PDF-` al començament del fitxer; si el `.epub` ja existeix, es deixa, se substitueix o es numera; límits de mida i de pàgines (`Limites`, a `Opciones`: normals, estrictes o cap). Cancel·lar i el límit de temps tanquen el procés aïllat, encara que sigui a mitja pàgina; superar qualsevol dels tres límits dona `Error::Limite`.
2. **Triar el mode:** amb 50 caràcters o més per pàgina (en una mostra), text fluid. Amb menys, es passen unes pàgines per l'OCR: si en surt prosa (unes 600 lletres per pàgina), és un llibre escanejat; si no, pàgines com a imatge.
3. **Llegir**, al procés aïllat, amb [PDFium](https://pdfium.googlesource.com/pdfium/): línies amb mida, negreta i cursiva; imatges renderitzades de la seva zona (respecten girs i transparències); dibuixos vectorials com a imatge; marcadors i metadades.
4. **Maquetar** (heurístiques): cos i títols per la mida de lletra; fora capçaleres, peus i números de pàgina; paràgrafs per sagnat i espais, també entre pàgines; unió de paraules amb guionet (i la ela geminada); notes al peu; índexs impresos enllaçats.
5. **Idioma:** es detecta comptant paraules funcionals; decideix els guionets i els textos que s'afegeixen a l'EPUB, en l'idioma del llibre.
6. **Escriure** l'EPUB 3 a mà (ZIP i XML propis): `nav.xhtml`, `toc.ncx`, *page-list*, portada, metadades d'accessibilitat. S'escriu a `<nom>.epub.part`, es repassa (`epub::revisar`) i es reanomena. El mateix PDF dona sempre el mateix EPUB.

**OCR.** Models [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) en [ONNX](https://github.com/onnx/onnx), executats amb [ONNX Runtime](https://github.com/microsoft/onnxruntime) a través d'[ort](https://github.com/pykeio/ort) en mode `load-dynamic`: la biblioteca i els models només es carreguen si hi ha pàgines escanejades. Es limita als caràcters del castellà, el català i l'anglès i es corregeixen la `¡` inicial i la `l·l`. Diversos motors en paral·lel segons els nuclis. Amb una confiança mitjana per sota de 0,90, l'estat és «Amb OCR, cal revisar».

## 🧱 El procés aïllat

Els PDF es llegeixen sempre en un altre procés, sense permisos, un de nou per a cada PDF. L'app i l'ordre fan servir `aislado::Taller::leer` amb `nucleo::convertir_con`; `nucleo::convertir`, que llegeix sense aïllar, és només per a les proves i els exemples. Què pot fer i què no a cada sistema: [SECURITY](../SECURITY_ca.md#-el-procés-aïllat).

1. **Llançar-lo.** A Windows i Linux és el mateix executable amb `--aislado`: per això cada `main` comença per `aislado::si_soy_el_aislado()`. A Android és el servei `Aislado.java` (`isolatedProcess`). Si no es pot crear, `Error::SinAislar`.
2. **Tancar-lo a dins.** A Windows ja neix tancat (AppContainer LPAC i *job*). A Linux es tanca ell mateix abans d'obrir el PDF, amb [landlock](https://github.com/landlock-lsm/rust-landlock) i [seccompiler](https://github.com/rust-vmm/seccompiler). A Android, el sistema li treu els permisos i ell hi afegeix seccomp.
3. **Demanar-li la feina.** Rep el PDF obert només per llegir i un `Encargo` (mode, idioma, OCR, contrasenya…), amb `Orden::Leer` o `Orden::Analizar`. Els missatges van amb [serde](https://github.com/serde-rs/serde) i [postcard](https://github.com/jamesmunns/postcard).
4. **Recollir el llibre.** Envia el progrés, cada imatge com a píxels sense codificar, els capítols i, al final, la resta (`Leido`). Amb `Orden::Analizar` retorna un `Diagnostico`, que és el que ensenya la llista.
5. **No refiar-se'n.** L'app codifica les imatges (`Pixeles::codificar`), comprova el llibre (`Leido::comprobar`) i repassa l'EPUB (`epub::revisar`). Si alguna cosa falla, `Error::Rechazado` i no es desa. Hi ha topalls per al que pot enviar: 64 MB per missatge i 256 MB per imatge.

L'app mira cada 50 ms si cal parar. La llista revisa fins a tres PDF alhora (dos a Android) i deixa cadascun al cap de 10 minuts.

> ❗ **Important**
>
> Si canvies el que escriuen `epub.rs` o `fijo.rs`, comprova que continua passant `epub::revisar`: si no, no es desa cap llibre. Les variants noves dels tipus que viatgen entre els processos (`Encargo`, `Leido`, `Error`) van al final del seu `enum`.

## ⌨️ L'ordre `pdf-epub`

El mateix nucli, sense finestra: `pdf-epub [opcions] <fitxer.pdf | carpeta>...`. Cada EPUB va al costat del seu PDF.

| Opció | Què fa |
|---|---|
| `--modo <auto\|texto\|paginas>` | Text adaptable o pàgines com a imatge (per defecte, segons el PDF) |
| `--sustituir` · `--numerar` | Si el `.epub` existeix: el substitueix, o crea `nom (2).epub` (per defecte es deixa) |
| `--sin-subcarpetas` · `--sin-imagenes` · `--sin-portada` · `--con-cabeceras` | Sense subcarpetes, sense imatges, sense portada, sense treure capçaleres |
| `--imagenes-px <n>` | Costat més gran de les imatges (1200; `0` = original) |
| `--estilo <clasico\|moderno>` · `--idioma <es\|ca\|en>` | Estil del text i idioma dels llibres (per defecte es detecta) |
| `--sin-ocr` · `--ocr-todas` | Sense OCR, o OCR a totes les pàgines |
| `--notas-al-final` | Notes com a enllaços normals, sense finestreta |
| `--limites <normal\|estricto\|ninguno>` | Límits de cada PDF: normal (2 GB, 10.000 pàgines i 2 hores; per defecte), estricte (200 MB, 2.000 pàgines i 20 minuts) o cap |
| `--max-mb <n>` · `--max-paginas <n>` · `--max-minutos <n>` | Canvia un sol límit (`0` = sense límit). S'apliquen en ordre: `--limites estricto --max-paginas 500` deixa 200 MB, 500 pàgines i 20 minuts |
| `--ocr <carpeta>` · `--pdfium <carpeta>` | On són l'OCR i [PDFium](https://pdfium.googlesource.com/pdfium/) (per defecte, al costat de l'executable) |
| `--analizar` | No converteix: diu de cada PDF les pàgines (amb text i escanejades), com sortiria, l'idioma, si està signat o porta JavaScript o adjunts, i si passa un límit o ja té el seu EPUB |
| `--clave` | Llegeix de l'entrada estàndard (una línia) la contrasenya dels PDF que la demanin: `echo <contrasenya> \| pdf-epub --clave llibre.pdf`. L'EPUB surt sense contrasenya |
| `--simulacion` | Diu què faria, sense escriure res |
| `-h` · `-V` | Ajuda i versió |

Surt amb 0 si tot va bé, 1 si falla algun fitxer i 2 si les opcions no són vàlides. És al `PATH` amb el `.deb` i el `.rpm`; a Windows, a la carpeta d'instal·lació (`pdf-epub.exe`); a l'[AppImage](https://github.com/AppImage/AppImageSpec), amb `./pdf-epub-<versió>-x86_64.AppImage pdf-epub llibre.pdf`.

## 🔨 Compilar

`herramientas/recursos.sh <linux-x64|win-x64|android-arm64|android-x64>` baixa el que l'app porta a dins i en comprova la SHA-256, fixada a l'script (si un fitxer de la memòria cau, `recursos/.descargas`, no coincideix perquè és d'una altra versió, el torna a baixar):

| Què | D'on | Versió |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) | Compilacions de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), sense [V8](https://github.com/v8/v8) ni XFA | `chromium/8230` |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Paquet oficial de Microsoft publicat a nuget.org | 1.32.0 |
| Models de l'OCR | [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny oficials (`det.onnx`, `rec.onnx`); el diccionari és a `recursos/ocr/` | — |

Per no quedar-se enrere, [`pdfium.yml`](../.github/workflows/pdfium.yml) («PDFium al día») mira cada dilluns si [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) ha publicat un [PDFium](https://pdfium.googlesource.com/pdfium/) més nou que el de `recursos.sh` i, si n'hi ha, obre una *issue* (una per versió) amb els passos per actualitzar-lo.

```bash
herramientas/recursos.sh linux-x64
PDF_EPUB_COPIAR=1 herramientas/recursos.sh linux-x64   # a més, els copia a target/release
cargo build --release -p pdf-epub-app -p pdf-epub
```

| Plataforma | Com es construeix |
|---|---|
| 🪟 Windows | A GitHub Actions (Windows Server 2025). `packaging/windows/empaquetar.ps1` fa el `.zip` i l'instal·lador d'[Inno Setup](https://github.com/jrsoftware/issrc) (`instalador.iss`): per usuari, en l'idioma de Windows, sense preguntar |
| 🐧 Linux | `packaging/linux/compilar-almalinux.sh`, dins d'AlmaLinux 9 (glibc 2.34) perquè valgui a qualsevol distribució posterior. `empaquetar.sh` fa el `.deb` i el `.rpm` amb [nfpm](https://github.com/goreleaser/nfpm), l'[AppImage](https://github.com/AppImage/AppImageSpec) (imatge [squashfs](https://github.com/plougher/squashfs-tools) amb l'arrencada [type2-runtime](https://github.com/AppImage/type2-runtime), sense `libfuse2`) i el `.tar.gz` |
| 🤖 Android | `android/construir-apk.sh`, sense [Gradle](https://github.com/gradle/gradle): [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), `aapt2`, `javac`, `d8`, `zipalign` i [apksigner](https://android.googlesource.com/platform/tools/apksig). Mínim Android 9 (SDK 28), objectiu SDK 36 |

### ⚖️ Llicències de tercers

Cada paquet porta al costat de l'app `LICENCIAS-DE-TERCEROS.txt` (a Android, dins de l'APK), amb les llicències de tot el que va a dins: biblioteques de [Rust](https://github.com/rust-lang/rust), [PDFium](https://pdfium.googlesource.com/pdfium/), [ONNX Runtime](https://github.com/microsoft/onnxruntime), models de l'OCR, icones i, a Linux, l'arrencada de l'[AppImage](https://github.com/AppImage/AppImageSpec). El fa `licencias.py`, després de `recursos.sh` i amb la mateixa plataforma:

```bash
herramientas/recursos.sh linux-x64
python3 -I herramientas/licencias.py linux-x64
```

Falla si a una biblioteca li falta el text de la llicència: s'afegeix a `packaging/licencias/`.

### 📸 Captures de la documentació

Surten de la mateixa app, amb dades d'exemple i sense convertir res. `PDF_EPUB_IDIOMA` és `es`, `ca` o `en`:

```bash
PDF_EPUB_IDIOMA=es cargo run -p pdf-epub-app -- --capturas <carpeta>                             # Windows i Linux
PDF_EPUB_IDIOMA=es PDF_EPUB_ESTILO=material cargo run -p pdf-epub-app -- --capturas <carpeta>    # Android
```

Desa cada pantalla, en clar i en fosc, a `<carpeta>/fluent/` o `<carpeta>/material/`, i totes juntes a `maqueta-<estil>.png`. Les que fa servir el README es copien a `docs/capturas/<idioma>/`.

## 🚀 Publicar una versió

1. Puja la versió a `Cargo.toml` (`[workspace.package] version`). És l'únic lloc: l'instal·lador, l'APK (`versionCode`) i l'app la prenen d'allà.
2. Afegeix a dalt de `CHANGELOG.md` una secció `## [x.y.z] - AAAA-MM-DD`, amb títols `###` a dins, i el seu enllaç al final. El CHANGELOG només s'escriu en castellà (no hi ha `_ca` ni `_en`). La CI en pren les notes de la Release: des de la línia `## ` que conté la versió fins a la següent `## `. [`herramientas/notas-release.sh`](../herramientas/notas-release.sh) hi afegeix a sota les taules de baixades, les instruccions d'instal·lació i les signatures.
3. A `README.md`, `README_ca.md` i `README_en.md`, canvia la versió dels set enllaços de la taula de baixades: `v<versió>` a la carpeta i `<versió>` al nom de cada fitxer.
4. Puja l'etiqueta `vx.y.z`. [`compilar.yml`](../.github/workflows/compilar.yml) fa la resta.

Els treballs de [`compilar.yml`](../.github/workflows/compilar.yml):

| Treball | Què fa |
|---|---|
| `windows` · `linux` · `android` | Compilen cada paquet, amb les seves llicències. L'APK surt sense signar |
| `windows-pruebas` · `linux-pruebas` · `android-pruebas` | Instal·len, fan servir i desinstal·len els paquets ([Proves](#-proves)) |
| `firmar` | Només si passen les proves. Comprova que l'etiqueta coincideix amb `Cargo.toml`, signa l'APK, genera `INSTALAR-<versió>` (`.md` i `.txt`, tres idiomes) i `SHA256SUMS.txt`, i signa cada fitxer amb [minisign](https://github.com/jedisct1/minisign). És l'únic amb les claus i no pot escriure al repositori |
| `publicar` | Només amb una etiqueta `v*`. Sense claus: comprova les sumes, fa l'atestació amb [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance) i crea la Release |

`firmar` necessita els *secrets* `MINISIGN_SECRET_KEY`, `MINISIGN_PASSWORD`, `ANDROID_KEYSTORE` i `ANDROID_KEYSTORE_PASSWORD`. Van a l'*Environment* `firma` de GitHub, que només admet `main` i les etiquetes `v*` i espera que l'autor aprovi cada signatura. Llançat a mà, el flux ho fa tot menys publicar: serveix d'assaig. Des d'una altra branca, es queda sense signar.

Les accions van fixades pel seu SHA, amb la versió en un comentari, i [Inno Setup](https://github.com/jrsoftware/issrc), per versió i suma. [`compilar.yml`](../.github/workflows/compilar.yml) no fa servir memòria cau: el que es publica surt sencer del codi. La memòria cau només és a [`pruebas.yml`](../.github/workflows/pruebas.yml).

## 🔁 L'actualitzador

1. `paquete.rs` sap com està instal·lada l'app pel fitxer `instalacion` al costat de l'executable (`instalador`, `portable`, `deb`, `rpm`, `tar.gz`), per `$APPIMAGE` o per ser Android.
2. En obrir-se (com a molt cada 24 hores, si està activat) o amb «Busca ara», demana `https://api.github.com/repos/dmgtools/pdf-epub/releases/latest`.
3. En prémer «Actualitza», baixa `SHA256SUMS.txt`, la signatura i el fitxer del seu sistema, i només continua si coincideixen la suma, la signatura (clau pública a `CLAVE_PUBLICA`, `actualizador.rs`) i el nom signat.
4. Instal·la: Windows, l'instal·lador en silenci amb `/REABRIR=1` (conserva l'idioma de l'app); `.deb` i `.rpm`, el gestor de paquets amb `pkexec`; [AppImage](https://github.com/AppImage/AppImageSpec), substituint el fitxer; Android, l'instal·lador del sistema. La portable i el `.tar.gz` només avisen.

## 🖥️ Detalls de cada sistema

- **Idioma de la interfície** (`sistema.rs`, `idioma_de_locale`): castellà, català o anglès segons l'idioma del sistema; amb qualsevol altre, anglès. L'instal·lador de Windows fa servir la mateixa regla (`LanguageDetectionMethod=uilanguage`, anglès el primer de `[Languages]`) i, en instal·lar o reinstal·lar, executa `pdf-epub-app --integrar sistema`, que deixa l'app a «El del sistema»; en actualitzar des de l'app passa `conservar`.
- **Arrossegar i deixar anar:** [winit](https://github.com/rust-windowing/winit) només lliura els fitxers deixats anar a Windows i a [X11](https://gitlab.freedesktop.org/xorg/lib/libx11). A [Wayland](https://gitlab.freedesktop.org/wayland/wayland), `soltar_wayland.rs` escolta `wl_data_device` amb [wayland-client](https://github.com/Smithay/wayland-rs), en una cua pròpia sobre la connexió de la finestra i en un altre fil; accepta `text/uri-list` i passa els camins `file://` a la finestra.
- **WSL:** no es pot arrossegar des de l'Explorador de Windows a una app de Linux a WSL. És una limitació de WSL, no de l'app; fes servir «Tria PDF…» o la versió de Windows.
- **`RePàg` i `AvPàg`** (escriptori): `app.slint` les recull i cada pantalla amb desplaçament mou la vista amb `Desplazar.pagina` (`tema.slint`), un 90 % del que es veu, sense passar-se dels extrems.
- **On busca [PDFium](https://pdfium.googlesource.com/pdfium/)** (`pdf.rs`, `cargar_pdfium`): per aquest ordre, la carpeta de `--pdfium` (només a l'ordre), la variable `PDF_EPUB_PDFIUM`, i la `lib/` i la carpeta de l'executable. A Windows i Linux mai no fa servir la del sistema, que podria ser antiga i sense correccions de seguretat; si no la troba, dona `Error::SinPdfium`. A Android sí, perquè allà «la del sistema» és la que va dins de l'APK.
- **Una sola finestra:** la primera instància escolta a `127.0.0.1` amb una clau aleatòria; les altres (les que obren el menú contextual o «Obre amb») li passen els seus fitxers, que van a la llista, i es tanquen.
- **Treure el que posa al sistema:** `pdf-epub-app --quitar-integracion` treu el menú contextual, «Obre amb» i, a Windows, la identitat del procés aïllat. El fan servir el desinstal·lador de Windows, el `.deb` i el `.rpm`.

## 🧪 Proves

| Què | On |
|---|---|
| `cargo clippy` (avisos com a errors) i `cargo test --workspace`, a Linux i a Windows; a Linux, a més, converteix els tres PDF de `tests/corpus` (un, amb contrasenya) i els valida amb [EPUBCheck](https://github.com/w3c/epubcheck) 5.4.0 | [`pruebas.yml`](../.github/workflows/pruebas.yml), a cada *push* |
| Privacitat: cap document, dada personal ni fitxer binari sense revisar en cap *commit*. Amb `git config core.hooksPath herramientas/git-hooks`, també abans de cada *commit* i de cada *push* | `herramientas/control_privacidad.py`, a [`pruebas.yml`](../.github/workflows/pruebas.yml) |
| PDF deformats: espatlla PDF inventats de moltes maneres, sempre les mateixes; cap no pot tancar el programa ni trigar més de 20 segons. `SEMILLA` i `DEFORMADOS` fan tandes més llargues | `crates/nucleo/tests/deformados.rs` |
| L'aïllament: des de dins intenta llegir, escriure, connectar-se, obrir programes, tocar altres processos i passar-se de memòria, i comprova que Cancel·lar el tanca (Windows i Linux) | `crates/aislado/tests/aislamiento.rs` |
| La finestra, sense pantalla: de deixar anar els PDF a «Ja convertits», amb contrasenyes i processos aïllats de debò. Necessita `recursos.sh linux-x64` | `crates/app/tests/lista.rs` |
| El repàs: el que enviaria un procés aïllat maliciós i EPUB manipulats, que s'han de rebutjar | `crates/nucleo/tests/repaso.rs` |
| Windows: instal·lar, menú contextual, convertir, actualitzar, desinstal·lar i portable, a Windows Server 2022 i 2025 | `packaging/windows/probar.ps1` |
| Linux: instal·lar, convertir, obrir la finestra ([X11](https://gitlab.freedesktop.org/xorg/lib/libx11) i [Wayland](https://gitlab.freedesktop.org/wayland/wayland)) i desinstal·lar a Ubuntu, Debian, AlmaLinux, Fedora, openSUSE i Arch | `packaging/linux/probar.sh` i `probar-en-contenedores.sh` ([podman](https://github.com/containers/podman)) |
| Android: «Obre amb» un PDF amb text i un altre d'escanejat en un emulador d'Android 15 | `android/probar-emulador.sh` |
| Actualitzador de punta a punta, amb un servidor que imita GitHub (`--manipular` comprova que rebutja un fitxer canviat) | `herramientas/probar-actualizacion.sh` |

Les proves dels paquets es fan a [`compilar.yml`](../.github/workflows/compilar.yml) i la Release només es publica si passen.

## 🧠 Decisions de disseny

| Decisió | Per què |
|---|---|
| [Rust](https://github.com/rust-lang/rust) i [Slint](https://github.com/slint-ui/slint) | Un executable natiu i lleuger, amb el mateix nucli i la mateixa interfície a les tres plataformes |
| [PDFium](https://pdfium.googlesource.com/pdfium/) | Dona el text amb posició i estil, imatges, marcadors i metadades, amb llicència BSD i binaris per a les tres plataformes |
| EPUB escrit a mà | Control total de la portada, l'índex, la *page-list*, les notes i el CSS, sense dependències |
| OCR propi sobre [ort](https://github.com/pykeio/ort) | La mateixa precisió que una biblioteca d'OCR completa amb moltes menys dependències; fa servir l'[ONNX Runtime](https://github.com/microsoft/onnxruntime) oficial de Microsoft |
| OCR sempre dins del paquet | Funciona sense connexió des del primer moment; només es carrega si cal |
| `.epub.part` i reanomenat | Cancel·lar o fallar no deixa mai un EPUB a mitges |
| Cada PDF, en un procés aïllat | Les fallades de qui llegeix el PDF no arriben als fitxers de l'usuari. Sense mode alternatiu: si no es pot aïllar, no s'obre |
| Llista prèvia, i sense preguntes durant la conversió | El que cal decidir (contrasenyes, límits) es veu abans de començar; després tot surt de la configuració |
| [minisign](https://github.com/jedisct1/minisign) a més de SHA-256 | La suma va a la mateixa Release; la signatura només la pot fer qui té la clau |
| Compilar Linux a AlmaLinux 9 | Amb glibc 2.34, un sol paquet val des d'Ubuntu 22.04 i Debian 12 |
| Fluent a Linux, no l'estil de [Qt](https://code.qt.io/cgit/qt/qtbase.git/) | L'estil `qt` de [Slint](https://github.com/slint-ui/slint) necessita les biblioteques de [Qt](https://code.qt.io/cgit/qt/qtbase.git/) en executar; Fluent funciona igual a qualsevol escriptori i paquet |

## 📚 Biblioteques i eines

| Component | Per a què | Llicència |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)) i [pdfium-render](https://github.com/ajrcarey/pdfium-render) | Llegir els PDF | BSD-3-Clause; MIT o Apache-2.0 |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (models [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny) | Reconèixer el text escanejat | Apache-2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) i [ort](https://github.com/pykeio/ort) | Executar els models de l'OCR | MIT; MIT o Apache-2.0 |
| [Slint](https://github.com/slint-ui/slint), amb [winit](https://github.com/rust-windowing/winit) i [FemtoVG](https://github.com/femtovg/femtovg) | Interfície (amb `AboutSlint` a «Quant a») | *Royalty-free* de [Slint](https://github.com/slint-ui/slint); Apache-2.0; MIT o Apache-2.0 |
| [Fluent System Icons](https://github.com/microsoft/fluentui-system-icons) i [Material Symbols](https://github.com/google/material-design-icons) | Icones (escriptori i Android) | MIT; Apache-2.0 |
| [image](https://github.com/image-rs/image) i [zip](https://github.com/zip-rs/zip2) | Imatges i fitxer ZIP de l'EPUB | MIT o Apache-2.0; MIT |
| [ureq](https://github.com/algesten/ureq), [rustls](https://github.com/rustls/rustls), [ring](https://github.com/briansmith/ring) i [webpki-roots](https://github.com/rustls/webpki-roots) | HTTPS per cercar actualitzacions | MIT o Apache-2.0; Apache-2.0, ISC o MIT; ISC i Apache-2.0; CDLA-Permissive-2.0 |
| [sha2](https://github.com/RustCrypto/hashes), [minisign-verify](https://github.com/jedisct1/rust-minisign-verify) i [serde_json](https://github.com/serde-rs/json) | Comprovar la suma i la signatura; llegir la resposta de GitHub | MIT o Apache-2.0; MIT; MIT o Apache-2.0 |
| [rfd](https://github.com/PolyMeilex/rfd), [arboard](https://github.com/1Password/arboard) i [sys-locale](https://github.com/1Password/sys-locale) | Diàlegs de fitxers, porta-retalls i idioma del sistema | MIT; MIT o Apache-2.0; MIT o Apache-2.0 |
| [serde](https://github.com/serde-rs/serde) i [postcard](https://github.com/jamesmunns/postcard) | Missatges entre l'app i el procés aïllat | MIT o Apache-2.0 |
| [landlock](https://github.com/landlock-lsm/rust-landlock), [seccompiler](https://github.com/rust-vmm/seccompiler) i [libc](https://github.com/rust-lang/libc) | Tancar a dins el procés aïllat a Linux i Android | MIT o Apache-2.0; Apache-2.0 o BSD-3-Clause; MIT o Apache-2.0 |
| [wayland-client](https://github.com/Smithay/wayland-rs) | Arrossegar i deixar anar a [Wayland](https://gitlab.freedesktop.org/wayland/wayland) (Linux) | MIT |
| [windows-sys](https://github.com/microsoft/windows-rs) | Procés aïllat, registre i associacions de fitxers a Windows | MIT o Apache-2.0 |
| [jni](https://github.com/jni-rs/jni-rs) | Parlar amb la part en [Java](https://github.com/openjdk/jdk) d'Android | MIT o Apache-2.0 |
| [Inno Setup](https://github.com/jrsoftware/issrc), [nfpm](https://github.com/goreleaser/nfpm), [type2-runtime](https://github.com/AppImage/type2-runtime), [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [EPUBCheck](https://github.com/w3c/epubcheck) i [minisign](https://github.com/jedisct1/minisign) | Empaquetar, provar i signar (no van dins de l'app) | — |

L'app és [MIT](../LICENSE).
