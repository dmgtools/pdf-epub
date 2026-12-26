[Castellano](README.md) · **Català** · [English](README_en.md)

[![Versió](https://img.shields.io/github/v/release/dmgtools/pdf-epub?label=versi%C3%B3&color=blue)](https://github.com/dmgtools/pdf-epub/releases/latest)
[![Llicència: MIT](https://img.shields.io/badge/llic%C3%A8ncia-MIT-green)](LICENSE)
[![Plataformes: Windows, Linux i Android](https://img.shields.io/badge/plataformes-Windows%20%C2%B7%20Linux%20%C2%B7%20Android-lightgrey)](#-baixades)
[![Estat de la compilació](https://img.shields.io/github/actions/workflow/status/dmgtools/pdf-epub/compilar.yml?label=compilaci%C3%B3)](https://github.com/dmgtools/pdf-epub/actions/workflows/compilar.yml)
[![Estat de les proves](https://img.shields.io/github/actions/workflow/status/dmgtools/pdf-epub/pruebas.yml?branch=main&label=proves)](https://github.com/dmgtools/pdf-epub/actions/workflows/pruebas.yml)

# <img src="ui/icono/pdf-epub.svg" alt="" width="48" height="48" align="center"> Conversor PDF a EPUB

> ⚠️ **Avís: fes-lo servir sota la teva responsabilitat**
>
> Aquest projecte s'ofereix «tal com és», sense garanties de cap mena. Si el clones, el baixes o el fas servir, la
> responsabilitat és només teva: en la mesura que ho permeti la llei, l'autor no respon dels danys, les pèrdues de dades
> ni altres problemes que pugui causar.

Converteix els teus PDF en llibres electrònics **EPUB** al teu propi equip i **sense connexió**: deixes anar un PDF, diversos o una carpeta, mires la llista, prems «Converteix» i cada EPUB apareix al costat del seu PDF, amb el mateix nom. Per a **Windows, Linux i Android**, en castellà, català i anglès.

![Llista de PDF per convertir: pàgines, mida i idioma de cadascun, els que demanen contrasenya i el botó Converteix](docs/capturas/ca/escritorio-lista.png)

## 📥 Baixades

<!--
  MANTENIMENT: els enllaços de baixada d'aquesta taula porten la versió (v1.1.2 a la carpeta i 1.1.2 al nom de
  cada fitxer). En publicar cada versió nova cal canviar-los aquí i a README.md i README_en.md.
-->

| Sistema | Baixada | Per a qui | S'actualitza sola |
|---|---|---|---|
| 🪟 **Windows**<br>10 (1703+) i 11 | [![Baixa l'instal·lador per a Windows](https://img.shields.io/badge/Baixa-.exe-0078D6?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-windows-x64-instalador.exe) | **Instal·lador** (el recomanat).<br>Sense permisos d'administrador | ✅ |
| | [![Baixa la versió portable per a Windows](https://img.shields.io/badge/Baixa-.zip-0078D6?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-windows-x64-portable.zip) | **Portable**: sense instal·lar,<br>descomprimir i obrir | ❌ Avisa |
| 🐧 **Linux**<br>64 bits | [![Baixa el paquet .deb](https://img.shields.io/badge/Baixa-.deb-A81D33?logo=debian&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub_1.1.2_amd64.deb) | Ubuntu 22.04+,<br>Debian 12+, Linux Mint… | ✅ |
| | [![Baixa el paquet .rpm](https://img.shields.io/badge/Baixa-.rpm-51A2DA?logo=fedora&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-1.x86_64.rpm) | Fedora, AlmaLinux,<br>Rocky i RHEL 9+, openSUSE | ✅ |
| | [![Baixa l'AppImage](https://img.shields.io/badge/Baixa-AppImage-2E7EBF?logo=appimage&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-x86_64.AppImage) | Qualsevol distribució amb<br>glibc 2.34+, sense instal·lar | ✅ |
| | [![Baixa el comprimit .tar.gz](https://img.shields.io/badge/Baixa-.tar.gz-FCC624?logo=linux&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-linux-x86_64.tar.gz) | Sense instal·lar:<br>descomprimir i obrir | ❌ Avisa |
| 🤖 **Android**<br>9 o posterior | [![Baixa l'APK per a Android](https://img.shields.io/badge/Baixa-APK-3DDC84?logo=android&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-android-arm64.apk) | Mòbils i tauletes<br>(arm64) | ✅ |

> 💡 **Consell**
>
> No saps quin triar? A Windows, l'**instal·lador**; a Ubuntu o Linux Mint, el **.deb**; al mòbil, l'**APK**.

Tots els fitxers, amb les seves sumes, les seves signatures i les instruccions d'instal·lació (`INSTALAR-<versió>_ca.txt`), són a la [pàgina de l'última versió](https://github.com/dmgtools/pdf-epub/releases/latest).

## 🧩 Instal·lar

**🪟 Windows.** Cal Windows 11 o Windows 10 versió 1703 o posterior. Obre l'instal·lador i segueix els passos. Fa servir l'idioma de Windows i no demana permisos d'administrador. Després, l'app és al menú Inici com a **«pdf→epub»**. La versió portable no s'instal·la: descomprimeix el `.zip` i obre `pdf-epub-app.exe`.

> ⚠️ **Avís**
>
> Windows SmartScreen pot avisar que l'instal·lador «no és d'ús comú», perquè no porta un certificat comercial de signatura. Prem «Més informació › Executa igualment». Si abans vols assegurar-te'n, [comprova la baixada](#-seguretat-i-privadesa).

**🐧 Linux.** En un terminal, a la carpeta on hi ha la baixada:

```bash
sudo apt install ./pdf-epub_*_amd64.deb              # Ubuntu, Debian, Linux Mint
sudo dnf install ./pdf-epub-*.x86_64.rpm             # Fedora, AlmaLinux, Rocky, RHEL
sudo zypper install --allow-unsigned-rpm ./pdf-epub-*.x86_64.rpm   # openSUSE
chmod +x pdf-epub-*-x86_64.AppImage && ./pdf-epub-*-x86_64.AppImage  # AppImage
```

L'app apareix al menú d'aplicacions com a **«pdf->epub»**.

**🤖 Android.** Obre l'APK des del navegador o el gestor de fitxers i permet «Instal·la aplicacions desconegudes» quan t'ho demani. La primera vegada, l'app demana **«Accés a tots els fitxers»** per desar cada EPUB al costat del seu PDF; si no el dones, els EPUB van a la carpeta `Download/pdf-epub/`.

## 🚀 Ús

1. Obre l'app i **deixa anar** a la finestra PDF o carpetes, o prem «Tria PDF…» o «Tria carpeta…».
2. **Mira la llista.** L'app revisa cada PDF i diu com sortirà, però encara no converteix res. Pots afegir-ne més o treure els que no vulguis.
3. Prem **«Converteix»**. Si deixes anar més PDF mentre converteix, esperen que acabi.
4. En acabar, el resum diu com ha anat cada fitxer, i **«Obre la carpeta»** et porta als EPUB.

A la pantalla d'inici, «Ja convertits» guarda els EPUB fets des que vas obrir l'app.

**Des de fora de l'app:** botó dret en un PDF o una carpeta › **«pdf->epub»** (a Windows 11, dins de «Mostra més opcions»). A Android, en tocar un PDF, «Obre amb» o «Comparteix» › **«pdf->epub»**. S'obre l'app amb aquests PDF a la llista.

| Convertint | Resum | Android |
|---|---|---|
| <img src="docs/capturas/ca/escritorio-convirtiendo.png" width="300" alt="Pantalla Convertint: cada fitxer amb el seu progrés i el total"> | <img src="docs/capturas/ca/escritorio-resumen.png" width="300" alt="Pantalla de resum en tema fosc: avís verd amb el botó Obre la carpeta, targetes per estat i llista d'EPUB creats"> | <img src="docs/capturas/ca/android-lista.png" width="140" alt="Llista de PDF per convertir a Android"> |

### 📋 El que diu la llista

| A la llista | Què vol dir | Es converteix? |
|---|---|---|
| 🔵 Pàgines, mida i idioma | El PDF té text | ✅ |
| 🔵 Amb OCR | Té pàgines escanejades: l'app en reconeix el text | ✅ |
| 🟠 Cada pàgina com a imatge | És un còmic, una revista…: cada pàgina va com una imatge | ✅ |
| 🔴 Demana contrasenya per obrir-se | Prem «Contrasenya…» i escriu-la | 🔑 Amb la contrasenya |
| 🟠 Supera el límit de… | És massa gran o té massa pàgines | Només si prems «Converteix igualment» |
| 🟢 Ja té el seu EPUB: es deixa com està | Ja hi ha un EPUB amb aquest nom. Es pot substituir: *Configuració › Si l'EPUB ja existeix* | ❌ |
| 🔴 Un error, amb el motiu | Està malmès, no és un PDF… | ❌ |

També avisa si el PDF està signat, o si porta JavaScript o adjunts. Es converteix igualment, però res d'això passa a l'EPUB.

### 🔑 PDF amb contrasenya

Prem «Contrasenya…» a la seva fila i escriu-la. Si n'hi ha diversos amb la mateixa, marca «Prova-la també en els altres PDF protegits». L'app no desa la contrasenya enlloc: l'oblida en acabar.

> ⚠️ **Avís**
>
> L'EPUB surt **sense contrasenya**: el pot llegir qualsevol que tingui el fitxer.

### 🏁 El que diu el resum

| Estat | Què vol dir |
|---|---|
| 🟢 Convertit | L'EPUB està fet |
| 🟢 Ja existia | Mentrestant ha aparegut un EPUB amb aquest nom, i no s'ha tocat |
| 🟠 Amb OCR, cal revisar | Era un escanejat i el reconeixement de text té dubtes: el text pot tenir errors |
| 🟠 Com a imatges | Cada pàgina va com una imatge (còmics, revistes, mapes) |
| 🔴 Protegit | El PDF ha canviat i ara demana una contrasenya: no s'ha convertit |
| 🔴 Error | El fitxer està malmès, triga més del que permeten els límits o no es pot escriure a la carpeta (el motiu surt a la fila) |

Dreceres a Windows i Linux: `Ctrl+O` tria PDF, `Ctrl+Majús+O` tria carpeta, `Ctrl+Retorn` converteix la llista, `Ctrl+,` Configuració, `Esc` tornar enrere, `RePàg` i `AvPàg` desplaçar-se.

## ✨ Què fa

- **Un EPUB com el d'una botiga:** portada, índex navegable, capítols, paràgrafs que flueixen, cursives i negretes, imatges al seu lloc, notes al peu emergents, i sense capçaleres, peus ni números de pàgina.
- **Llegeix els PDF escanejats** amb reconeixement de text (OCR), també sense connexió.
- **Còmics, revistes i mapes** es converteixen pàgina a pàgina, com a imatges.
- **PDF amb contrasenya:** es converteixen si l'escrius.
- **Llibres en castellà, català i anglès:** detecta l'idioma i el fa servir per unir les paraules partides i per als textos que afegeix al llibre («Índex», «Portada»…).
- **S'actualitza sola** i només instal·la una versió nova si comprova que és autèntica.

> ℹ️ **Nota**
>
> L'app no tradueix: l'EPUB surt en l'idioma del PDF. Els PDF que s'obren sense contrasenya però no deixen imprimir o copiar es converteixen com els altres.

## ⚙️ Configuració

S'obre amb l'engranatge de dalt a la dreta. Els canvis es desen a l'instant i valen també per als PDF que ja són a la llista. L'idioma de l'app segueix el del sistema (castellà, català o anglès; si és un altre, anglès) i es canvia a **Configuració › Aplicació › Idioma**.

<details>
<summary>Totes les opcions</summary>

| Opció | Valors (el primer és el de fàbrica, si no es diu el contrari) |
|---|---|
| Mode de conversió | Automàtic · Text fluid (llibre) · Pàgines com a imatge |
| OCR (reconèixer text) | Només a les pàgines sense text · Mai · Sempre |
| Idioma dels llibres | Automàtic · Castellano · Català · English |
| Inclou les imatges | Sí · No |
| Qualitat de les imatges | Equilibrada (1200 px) · Alta (1600 px) · Lleugera (800 px) · Original |
| Portada (la primera pàgina del PDF) | Sí · No |
| Treu les capçaleres, els peus i els números de pàgina | Sí · No |
| Notes al peu emergents | Sí · No |
| Estil del text | Clàssic (justificat) · Modern (sense sagnat) |
| Si l'EPUB ja existeix | Deixa'l com està · Substitueix-lo · Crea «Llibre (2).epub» |
| Inclou les subcarpetes | Sí · No |
| En acabar, obre la carpeta | No · Sí |
| Límits de cada PDF (secció Seguretat) | Normals (fins a 2 GB, 10.000 pàgines i 2 hores) · Estrictes (200 MB, 2.000 pàgines i 20 minuts; per a PDF d'origen dubtós) · Sense límits |
| «pdf->epub» al menú contextual | Sí amb l'instal·lador, el `.deb` i el `.rpm`; No a la portable, l'[AppImage](https://github.com/AppImage/AppImageSpec) i el `.tar.gz` |
| Idioma (de l'app) | El del sistema · Español · Català · English |
| Tema | El del sistema · Clar · Fosc |
| Mida del text | La del sistema · Personalitzada (del 80 al 225 %) |
| Busca actualitzacions en obrir | Sí · No |

</details>

## ❓ Preguntes freqüents

| Pregunta | Resposta |
|---|---|
| Necessita internet? | No. Convertir no fa servir mai la xarxa; funciona igual en mode avió. |
| On queda l'EPUB? | Al costat del PDF, amb el mateix nom (`El meu llibre.pdf` → `El meu llibre.epub`). A Android sense «Accés a tots els fitxers», a `Download/pdf-epub/`. |
| Toca el meu PDF? | Mai. I si cancel·les, no queda cap EPUB a mitges. |
| Com s'actualitza? | T'avisa de les versions noves (en cerca com a molt un cop al dia) i s'actualitza en prémer «Actualitza». La portable i el `.tar.gz` només avisen. |
| Per què un EPUB surt «Amb OCR, cal revisar»? | El PDF era un escanejat i el reconeixement de text no està segur de prou paraules. Revisa el text al teu lector. |

## 🔒 Seguretat i privadesa

- **Els teus llibres no surten del teu equip.** La xarxa només es fa servir per cercar actualitzacions, sense enviar res teu. Sense telemetria, comptes ni anuncis.
- **L'actualitzador només instal·la** si coincideixen la suma SHA-256 i la signatura [minisign](https://github.com/jedisct1/minisign) de la baixada.
- **Cada PDF es llegeix en un procés protegit:** sense internet, sense accés als teus fitxers i sense poder obrir programes. Si un PDF maliciós aprofités una fallada de [PDFium](https://pdfium.googlesource.com/pdfium/), no en sortiria. Està sempre actiu: si no es pot crear, el PDF no s'obre. En un Linux anterior al 5.13, aquest procés sí que podria llegir els teus fitxers; l'app ho avisa a «Quant a».
- **L'EPUB surt net:** sense JavaScript, adjunts ni enllaços externs del PDF, i l'app el repassa abans de desar-lo.
- **Un PDF d'origen dubtós?** Tria *Configuració › Seguretat › Límits de cada PDF › Estrictes*. Més detalls a [SECURITY_ca.md](SECURITY_ca.md#-pdf-maliciosos).

Per comprovar tu mateix una baixada, amb [minisign](https://github.com/jedisct1/minisign) i la [CLI de GitHub](https://github.com/cli/cli) (`SHA256SUMS.txt` i els `.minisig` són a la [Release](https://github.com/dmgtools/pdf-epub/releases/latest)):

```powershell
Get-FileHash .\<fitxer> -Algorithm SHA256      # Windows: compara-la amb la de SHA256SUMS.txt
```

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing   # Linux
minisign -Vm <fitxer> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk
gh attestation verify <fitxer> -R dmgtools/pdf-epub
gh attestation verify <fitxer> --owner danimagan      # fins a la 1.0.4, publicades al compte anterior
```

Per avisar d'un problema de seguretat, mira [SECURITY_ca.md](SECURITY_ca.md).

## 🛠️ Desenvolupament

Escrit en [Rust](https://github.com/rust-lang/rust), amb la interfície en [Slint](https://github.com/slint-ui/slint). Inclou l'ordre de terminal `pdf-epub`, per fer-la servir en scripts. Com compilar, l'ordre, l'arquitectura i les proves: [notes tècniques](docs/NOTAS-TECNICAS_ca.md). Els canvis de cada versió, en castellà: [CHANGELOG.md](CHANGELOG.md).

## 🙏 Crèdits

Llegeix els PDF amb [PDFium](https://pdfium.googlesource.com/pdfium/) (compilat per [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), reconeix el text amb els models [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) sobre [ONNX Runtime](https://github.com/microsoft/onnxruntime), i dibuixa la interfície amb [Slint](https://github.com/slint-ui/slint). La llista completa, amb les seves llicències, és a les [notes tècniques](docs/NOTAS-TECNICAS_ca.md#-biblioteques-i-eines) i a la pantalla «Quant a» de l'app.

## 📄 Llicència

[MIT](LICENSE) © 2026 dmgtools. Les biblioteques de tercers mantenen les seves pròpies llicències.
