[Castellano](SECURITY.md) · **Català** · [English](SECURITY_en.md)

# 🔒 Política de seguretat

Per al **Conversor PDF a EPUB** (**pdf->epub**): l'app de Windows, Linux i Android, l'ordre `pdf-epub` i els fitxers de les [Releases](https://github.com/dmgtools/pdf-epub/releases).

## 📌 Versions amb suport

| Versió | Suport |
|---|---|
| L'última publicada | ✅ Es corregeix |
| Les anteriors | ❌ Actualitza abans d'informar |

## 📣 Com informar d'una vulnerabilitat

Fes servir l'**[informe privat de GitHub](https://github.com/dmgtools/pdf-epub/security/advisories/new)** (pestanya *Security › Report a vulnerability*). És l'únic canal: no hi ha cap correu per a això. Explica què passa, amb quina versió i sistema, i com reproduir-ho. Si cal un PDF, descriu com generar-lo; no hi adjuntis llibres amb drets d'autor ni documents personals.

> 🛑 **Compte**
>
> No publiquis els detalls en una *issue*, un comentari o una discussió fins que estigui corregit.

Quan es corregeixi, sortirà una versió nova i, si escau, un avís de seguretat a GitHub.

## 🧱 Com protegeix l'app

- **Convertir no fa servir la xarxa.** El nucli de conversió no té codi de xarxa. La xarxa només la fa servir l'actualitzador: consulta l'API de GitHub com a molt un cop al dia i només baixa quan prems «Actualitza».
- **Cada PDF es llegeix en un procés aïllat**, sense xarxa, sense accés als teus fitxers i sense poder obrir programes. Està sempre actiu i no es pot desactivar. Els detalls, a [El procés aïllat](#-el-procés-aïllat).
- **Els PDF es tracten com a entrada no fiable.** Es llegeixen amb [PDFium](https://pdfium.googlesource.com/pdfium/), en la compilació de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) sense JavaScript ni XFA; es comprova la signatura `%PDF-` del fitxer; el text que passa a l'EPUB s'escapa com a XML; i cada PDF té límits de mida, pàgines, temps i memòria. Més avall: [què passa amb un PDF maliciós](#-pdf-maliciosos).
- **Les contrasenyes no es desen.** La d'un PDF protegit només és a la memòria de l'app i del procés que el llegeix, no surt en cap missatge i s'oblida en convertir o en descartar la llista. Al terminal es llegeix de l'entrada estàndard, no de la línia d'ordres, que altres programes poden veure. L'EPUB surt sense contrasenya.
- **El PDF no es modifica mai.** L'EPUB s'escriu a `<nom>.epub.part` i es reanomena en acabar; si es cancel·la o falla, s'esborra.
- **Una sola finestra:** les instàncies de l'app es parlen per `127.0.0.1` amb una clau aleatòria que només pot llegir el teu usuari; un missatge sense la clau s'ignora.

**L'actualitzador només instal·la el que és autèntic**, i mai sense que premis «Actualitza»:

| Comprovació | Què evita |
|---|---|
| Només baixa de `https://github.com/dmgtools/pdf-epub/releases/download/`, per HTTPS, amb noms sense camins i com a molt 5 redireccions | Baixades d'un altre lloc o escriptura fora de la seva carpeta |
| Límits de mida (resposta de GitHub, sumes, signatura i fitxer) | Omplir la memòria o el disc |
| La suma SHA-256 ha de coincidir amb `SHA256SUMS.txt` | Baixades corruptes o canviades |
| La signatura [minisign](https://github.com/jedisct1/minisign) ha de ser vàlida amb la clau pública que porta l'app (comprovada amb [minisign-verify](https://github.com/jedisct1/rust-minisign-verify)) | Una Release manipulada, encara que també se'n canviïn les sumes |
| El comentari signat ha d'anomenar aquest fitxer (`file:<nom>`) | Fer passar un fitxer autèntic d'una altra versió o d'un altre sistema |

Si alguna cosa no coincideix, esborra la baixada i no instal·la res. A Linux, el `.deb` i el `.rpm` s'instal·len amb [polkit](https://github.com/polkit-org/polkit) (`pkexec`): la contrasenya la demana el sistema i l'app no la veu. La versió portable de Windows i el `.tar.gz` no s'actualitzen sols.

## 📦 El procés aïllat

L'app no obre mai un PDF en el seu propi procés, ni per convertir-lo ni per revisar-lo a la llista: en crea un de nou per a cada PDF i el tanca en acabar. Aquest procés rep el PDF ja obert, només per llegir-lo. **Si no es pot crear, el PDF no s'obre:** no hi ha cap mode sense aïllar. L'ordre `pdf-epub` fa el mateix.

| | 🪟 Windows | 🐧 Linux | 🤖 Android |
|---|---|---|---|
| **Com s'aïlla** | AppContainer estricte (LPAC), dins d'un *job* | seccomp, Landlock i límits del sistema | Servei `isolatedProcess` (un altre usuari, sense permisos) i seccomp |
| **Fer servir la xarxa** | 🟢 No pot | 🟢 No pot | 🟢 No pot |
| **Llegir els teus fitxers** | 🟢 No pot | 🟢 No pot · 🟠 Sí, si falta Landlock | 🟢 No pot |
| **Crear, canviar o esborrar fitxers** | 🟢 Només a la seva pròpia carpeta | 🟢 No pot | 🟢 No pot |
| **Obrir programes** | 🟢 No pot | 🟢 No pot | 🟢 No pot |
| **Tocar altres processos** | 🟢 No pot | 🟢 No pot | 🟢 No pot |
| **Memòria** | Entre 3 i 6 GB, segons els nuclis | Entre 7 i 16 GB de memòria virtual, segons els nuclis | La que li deixa Android |

- **Windows.** El seu únic permís és llegir el registre de Windows, que necessita [ONNX Runtime](https://github.com/microsoft/onnxruntime) i no dona accés a fitxers ni a la xarxa. Tampoc no pot fer servir el porta-retalls.
- **Linux sense Landlock.** Landlock va arribar amb Linux 5.13 i alguna distribució el porta desactivat. Sense ell, el procés continua sense xarxa i sense poder escriure fitxers ni obrir programes, però **sí que podria llegir els teus fitxers**. La pantalla «Quant a» diu si és el teu cas.
- **Cancel·lar i el límit de temps** tanquen el procés a l'instant, encara que sigui a mitja pàgina.

**El que retorna tampoc no és de fiar.** L'app ho repassa en tres passos i, si alguna cosa no quadra, no desa l'EPUB:

1. **Imatges:** arriben com a simples punts de color, sense format, i és l'app qui en fa els JPEG i PNG.
2. **Llibre:** els capítols, les notes, els enllaços interns i les imatges han d'existir i ser com els que fa l'app.
3. **EPUB acabat:** abans de donar-li el nom definitiu, l'app comprova que només porta els fitxers que ella escriu, sense scripts ni enllaços cap a fora del llibre.

## 🦠 PDF maliciosos

Un PDF no és un programa ni «contagia» altres fitxers. Un PDF maliciós pot atacar per quatre vies:

| Via | Què fa l'app |
|---|---|
| JavaScript o formularis XFA | 🟢 No funciona: el [PDFium](https://pdfium.googlesource.com/pdfium/) de l'app està compilat sense JavaScript ([V8](https://github.com/v8/v8)) ni XFA |
| Fitxers adjunts (`.exe`, documents amb macros) o accions que obren programes (`/Launch`) | 🟢 L'app mai no extreu ni obre adjunts. Si n'hi ha, la llista ho avisa |
| Enllaços trampa (*phishing*, baixades) | 🟢 No passen a l'EPUB: l'app només crea enllaços interns (índex, notes); els enllaços externs del PDF no es copien |
| Un PDF fet a mida per a una fallada de [PDFium](https://pdfium.googlesource.com/pdfium/) o de l'OCR (en llegir fonts o imatges) | 🟢 El codi maliciós es queda al procés aïllat |

**El risc que queda.** Convertir és llegir el PDF sencer amb [PDFium](https://pdfium.googlesource.com/pdfium/), igual que obrir-lo en un lector, encara que no es vegi. Per arribar als teus fitxers, un PDF hauria d'aprofitar una fallada encara sense corregir de [PDFium](https://pdfium.googlesource.com/pdfium/) o de l'OCR i, a més, una altra del sistema operatiu que li deixés sortir del procés aïllat. El més probable amb un PDF així és que surti un error («El PDF ha tancat el procés protegit en què es llegia: pot estar malmès o ser maliciós») i que l'app continuï amb els altres.

**Què més fa l'app per reduir el risc:**

- **Porta el seu propi [PDFium](https://pdfium.googlesource.com/pdfium/) i el manté al dia.** El flux [`pdfium.yml`](.github/workflows/pdfium.yml) avisa cada setmana si [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) publica una versió nova. A Windows i Linux l'app mai no fa servir un [PDFium](https://pdfium.googlesource.com/pdfium/) del sistema, que podria ser antic i sense correccions.
- **Límits de cada PDF** (*Configuració › Seguretat*): mida, pàgines i temps. «Normals» (per defecte): 2 GB, 10.000 pàgines i 2 hores; «Estrictes»: 200 MB, 2.000 pàgines i 20 minuts; o «Sense límits». A la llista, «Converteix igualment» treu per a aquell PDF el de mida i el de pàgines, no el de temps. El de memòria no es pot treure.

> 💡 **Consell**
>
> Mantén al dia l'app i el sistema i, amb PDF d'origen dubtós, tria els límits **Estrictes**.

## 📸 Límit conegut: copiar la pantalla

**Només a Windows.** [PDFium](https://pdfium.googlesource.com/pdfium/) necessita les funcions gràfiques de Windows, així que no es poden treure al procés aïllat. Un PDF que aprofités una fallada podria copiar amb elles el que hi ha a la pantalla en aquell moment. No ho pot enviar enlloc: només ho pot deixar a la seva pròpia carpeta o dins de l'EPUB, per exemple com una imatge.

> 🛑 **Compte**
>
> No enviïs a ningú l'EPUB d'un PDF sospitós sense haver-lo mirat abans.

## 🧹 Què deixa al teu equip

Les contrasenyes i la llista de «Ja convertits» no es desen. Això sí que queda a Windows i Linux:

| Què | On | Com es treu |
|---|---|---|
| La teva configuració i la data de l'última cerca de versions | Windows: `%APPDATA%\pdf-epub` · Linux: `~/.config/pdf-epub` | A mà, esborrant la carpeta: desinstal·lar no la treu |
| Actualitzacions baixades | Windows: `%LOCALAPPDATA%\pdf-epub\actualizacion` · Linux: `~/.cache/pdf-epub/actualizacion` | L'app la buida en obrir-se. Després de desinstal·lar, a mà |
| Menú contextual i «Obre amb» | Windows: registre del teu usuari · Linux: `~/.local/share` | En desinstal·lar, o amb `--quitar-integracion` |
| Identitat del procés aïllat i la seva carpeta | Només Windows: `%LOCALAPPDATA%\Packages\dmgtools.pdf-epub.aislado` | En desinstal·lar, o amb `--quitar-integracion` |
| Còpia de [PDFium](https://pdfium.googlesource.com/pdfium/) i de l'OCR, només si l'app és en una unitat de xarxa o en un USB que no admet permisos | Només Windows: `%LOCALAPPDATA%\pdf-epub\aislado` | En desinstal·lar, o amb `--quitar-integracion` |

La portable, l'[AppImage](https://github.com/AppImage/AppImageSpec) i el `.tar.gz` no tenen desinstal·lador: tanca l'app, executa-la una vegada amb `--quitar-integracion` i esborra el fitxer o la carpeta. A Android, tot se'n va en desinstal·lar l'app. Els EPUB que has convertit no s'esborren mai.

## ✅ Comprovar una baixada

Cada Release porta `SHA256SUMS.txt`, un `<fitxer>.minisig` per fitxer i una atestació de procedència. Millor fer servir més d'un mètode:

| Mètode | Què demostra | Ordre |
|---|---|---|
| Suma SHA-256 | Que el fitxer ha arribat sencer i sense canvis | Windows: `Get-FileHash .\<fitxer> -Algorithm SHA256` · Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing` |
| Signatura [minisign](https://github.com/jedisct1/minisign) | Que el va signar la clau del projecte | `minisign -Vm <fitxer> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk` |
| Atestació de procedència, amb la [CLI de GitHub](https://github.com/cli/cli) | Que el va compilar el flux de GitHub Actions d'aquest repositori | `gh attestation verify <fitxer> -R dmgtools/pdf-epub` |

Clau pública de [minisign](https://github.com/jedisct1/minisign): `RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk`

**APK d'Android.** L'empremta SHA-256 del certificat, que mostra `apksigner verify --print-certs` ([apksigner](https://android.googlesource.com/platform/tools/apksig)), ha de ser:

```text
58:13:33:21:8E:A0:86:78:11:EB:9E:93:C7:CA:6B:DF:3F:74:C6:60:7F:8F:C9:F1:15:3D:B0:37:7E:38:BA:55
```

## 🔑 Publicació i claus

- Les Releases les crea el flux [`compilar.yml`](.github/workflows/compilar.yml) en pujar una etiqueta `vX.Y.Z`, i només si abans passen les proves de cada paquet a Windows, Linux i un emulador d'Android.
- **La signatura va en un treball a part.** `firmar` és l'únic que rep les claus, i no té permís per escriure al repositori: signa l'APK, calcula les sumes i signa cada fitxer amb [minisign](https://github.com/jedisct1/minisign), comprovant cada signatura amb la clau pública de l'app. `publicar`, el que crea la Release, no rep cap clau: torna a comprovar les sumes i fa l'atestació amb [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance).
- La clau secreta de [minisign](https://github.com/jedisct1/minisign) i el magatzem de claus de l'APK són en *secrets* de GitHub Actions i en una còpia de l'autor fora del repositori. **Cap clau secreta no és al repositori.**
- **Res no canvia sense que es vegi.** Les accions de GitHub van fixades pel seu SHA, no per una etiqueta que es pugui moure; [Inno Setup](https://github.com/jrsoftware/issrc), per versió i suma SHA-256; i el que es publica es compila sencer, sense memòria cau.
- El que és extern i va dins dels paquets o es fa servir per fer-los té la versió i la suma SHA-256 fixades als scripts, i es rebutja si no coincideix: [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), [ONNX Runtime](https://github.com/microsoft/onnxruntime) (el paquet oficial de Microsoft), els models [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), [nfpm](https://github.com/goreleaser/nfpm), l'arrencada [type2-runtime](https://github.com/AppImage/type2-runtime) de l'[AppImage](https://github.com/AppImage/AppImageSpec) i [EPUBCheck](https://github.com/w3c/epubcheck).
- `Cargo.lock` és al repositori, i Windows i Linux es compilen amb `--locked`; [ort](https://github.com/pykeio/ort) està fixat a un *commit* revisat.

## ⚠️ El que no cobreix

- **L'instal·lador de Windows no porta signatura de codi comercial:** SmartScreen avisa que «no és d'ús comú». Comprova la baixada abans d'obrir-lo.
- **Els `.rpm` no porten signatura de `rpm`:** la seva autenticitat la donen la suma, la signatura [minisign](https://github.com/jedisct1/minisign) i l'atestació. Per això a openSUSE s'instal·len amb `--allow-unsigned-rpm`.
- **A Android** cal permetre «Instal·la aplicacions desconegudes» i, per desar l'EPUB al costat del PDF, «Accés a tots els fitxers». L'app només fa servir aquest permís per llegir els PDF que li dones i escriure els EPUB.
