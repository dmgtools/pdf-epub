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
- **Els PDF es tracten com a entrada no fiable.** Es llegeixen amb [PDFium](https://pdfium.googlesource.com/pdfium/), en la compilació de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) sense JavaScript ni XFA; es comprova la signatura `%PDF-` del fitxer; el text que passa a l'EPUB s'escapa com a XML; un PDF amb contrasenya d'obertura no s'obre; i cada PDF té límits de mida, pàgines i temps. Més avall: [què passa amb un PDF maliciós](#-pdf-maliciosos).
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

## 🦠 PDF maliciosos

Un PDF no és un programa ni «contagia» altres fitxers. Un PDF maliciós pot atacar per quatre vies:

| Via | Què fa l'app |
|---|---|
| JavaScript o formularis XFA | 🟢 No funciona: el [PDFium](https://pdfium.googlesource.com/pdfium/) de l'app està compilat sense JavaScript ([V8](https://github.com/v8/v8)) ni XFA |
| Fitxers adjunts (`.exe`, documents amb macros) o accions que obren programes (`/Launch`) | 🟢 L'app mai no extreu ni obre adjunts |
| Enllaços trampa (*phishing*, baixades) | 🟢 No passen a l'EPUB: l'app només crea enllaços interns (índex, notes); els enllaços externs del PDF no es copien |
| Un PDF fet a mida per a una fallada de [PDFium](https://pdfium.googlesource.com/pdfium/) (en llegir fonts o imatges) | 🟠 L'únic risc real |

**El risc que queda.** Convertir és llegir el PDF sencer amb [PDFium](https://pdfium.googlesource.com/pdfium/), igual que obrir-lo en un lector, encara que no es vegi. Si un PDF aprofités una fallada de [PDFium](https://pdfium.googlesource.com/pdfium/) encara sense corregir a la versió que porta l'app, podria executar codi amb els teus permisos, perquè [PDFium](https://pdfium.googlesource.com/pdfium/) no s'executa aïllat (*sandbox*). És poc probable: gairebé tot el programari maliciós en PDF va contra Adobe Acrobat o Foxit, o enganya amb adjunts i enllaços; els atacs contra [PDFium](https://pdfium.googlesource.com/pdfium/) apunten a Chrome i gairebé sempre necessiten JavaScript, que aquí no hi és. El més probable amb un PDF així és que la conversió acabi en error («El PDF està malmès i no es pot obrir») o que l'app es tanqui.

**L'EPUB surt net.** El text es copia com a text (escapat com a XML) i les imatges no es copien tal qual: es tornen a dibuixar i es desen com a JPEG o PNG nous. Res del PDF original passa a l'EPUB.

**Què fa l'app per reduir el risc:**

- **Porta el seu propi [PDFium](https://pdfium.googlesource.com/pdfium/) i el manté al dia.** El flux [`pdfium.yml`](.github/workflows/pdfium.yml) avisa cada setmana si [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) publica una versió nova. A Windows i Linux l'app mai no fa servir un [PDFium](https://pdfium.googlesource.com/pdfium/) del sistema, que podria ser antic i sense correccions.
- **Límits de cada PDF** (*Configuració › Seguretat*): mida, pàgines i temps. «Normals» (per defecte): 2 GB, 10.000 pàgines i 2 hores; «Estrictes»: 200 MB, 2.000 pàgines i 20 minuts; o «Sense límits». Un PDF que supera un límit no es converteix i surt com a error amb el motiu.

> 💡 **Consell**
>
> Mantén l'app actualitzada i, amb PDF d'origen dubtós, tria els límits **Estrictes**.

> ℹ️ **Nota**
>
> La mida i les pàgines es comproven abans de convertir; el temps, entre pàgina i pàgina, així que una sola pàgina que no acaba mai no es talla. La memòria no es limita: per fer-ho caldria aïllar [PDFium](https://pdfium.googlesource.com/pdfium/) en un altre procés, i avui no ho està.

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

- Les Releases les crea el flux [`compilar.yml`](.github/workflows/compilar.yml) en pujar una etiqueta `vX.Y.Z`, i només si abans passen les proves de cada paquet a Windows, Linux i un emulador d'Android. Calcula les sumes, fa l'atestació amb [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance) i signa cada fitxer amb [minisign](https://github.com/jedisct1/minisign), comprovant cada signatura amb la clau pública de l'app.
- La clau secreta de [minisign](https://github.com/jedisct1/minisign) i el magatzem de claus de l'APK són en *secrets* de GitHub Actions i en una còpia de l'autor fora del repositori. **Cap clau secreta no és al repositori.**
- El que és extern i va dins dels paquets o es fa servir per fer-los té la versió i la suma SHA-256 fixades als scripts, i es rebutja si no coincideix: [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), [ONNX Runtime](https://github.com/microsoft/onnxruntime) (el paquet oficial de Microsoft), els models [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), [nfpm](https://github.com/goreleaser/nfpm), l'arrencada [type2-runtime](https://github.com/AppImage/type2-runtime) de l'[AppImage](https://github.com/AppImage/AppImageSpec) i [EPUBCheck](https://github.com/w3c/epubcheck).
- `Cargo.lock` és al repositori, i Windows i Linux es compilen amb `--locked`; [ort](https://github.com/pykeio/ort) està fixat a un *commit* revisat.

## ⚠️ El que no cobreix

- **L'instal·lador de Windows no porta signatura de codi comercial:** SmartScreen avisa que «no és d'ús comú». Comprova la baixada abans d'obrir-lo.
- **Els `.rpm` no porten signatura de `rpm`:** la seva autenticitat la donen la suma, la signatura [minisign](https://github.com/jedisct1/minisign) i l'atestació. Per això a openSUSE s'instal·len amb `--allow-unsigned-rpm`.
- **A Android** cal permetre «Instal·la aplicacions desconegudes» i, per desar l'EPUB al costat del PDF, «Accés a tots els fitxers». L'app només fa servir aquest permís per llegir els PDF que li dones i escriure els EPUB.
