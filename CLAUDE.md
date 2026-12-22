# Conversor PDF a EPUB (pdf->epub): reglas del proyecto

App en **Rust** para Windows, Linux y Android que convierte PDF a EPUB sin conexión. El plan por fases está
fuera del repositorio, en la carpeta padre: `../pdf-epub-plan.md`. Al terminar cada fase, su resultado se anota
en la tabla de estado de ese plan.

## Nombres

- Nombre largo: **«Conversor PDF a EPUB»**: dentro de la app, en el título del README y donde quepa.
- Nombre corto: **«pdf->epub»** en el menú contextual, en Linux y en Android (etiqueta de «Abrir con» y nombre
  bajo el icono). En los **accesos directos de Windows** es **«pdf→epub»** (con la flecha U+2192), porque los
  nombres de archivo de Windows no admiten `>`.
- Repositorio `dmgtools/pdf-epub`; orden de terminal y ejecutable `pdf-epub`.

## Tres idiomas: castellano (principal), catalán e inglés

1. **Interfaz:** todos los textos visibles pasan por `@tr()` (Slint) o el sistema de traducciones; nunca texto
   fijo en el código. Los tres idiomas se actualizan a la vez.
2. **Libros:** el núcleo trata PDF en castellano, catalán e inglés (detección del idioma, reglas de guiones,
   OCR). Los textos que la app añade al EPUB (Índice, Portada, Notas, Página…) van en el idioma **del libro**,
   no en el de la interfaz.
3. **Documentación:** cada documento existe en tres archivos: `NOMBRE.md` (castellano), `NOMBRE_ca.md` y
   `NOMBRE_en.md` (p. ej. `README.md`, `README_ca.md`, `README_en.md`; también `SECURITY`,
   `docs/NOTAS-TECNICAS`, `INSTALAR-<versión>`). Arriba de cada uno, enlaces a los otros dos. Un cambio de
   documentación no está terminado hasta que está en los tres. **Excepción:** el `CHANGELOG.md` va solo en
   castellano (de él salen las notas de cada Release, con `herramientas/notas-release.sh`).
4. **Enlaces:** cada biblioteca, herramienta o modelo externo nombrado en la documentación enlaza a su
   repositorio oficial, siempre (regla global de `~/.claude/CLAUDE.md`).

## Forma de trabajar

- La conversión no usa la red nunca. La red solo se usa para buscar actualizaciones.
- Sin preguntas durante una conversión: todo sale de la configuración guardada.
- El EPUB se escribe en `<nombre>.epub.part` y se renombra al terminar. El PDF no se modifica nunca.
- Commits como `danimagan <2649530+danimagan@users.noreply.github.com>`.
- `privado/` no se sube nunca (notas, PDF personales de prueba).
- Releases: `SHA256SUMS.txt`, firmas minisign `.minisig` y atestación de procedencia. El actualizador solo
  instala si coinciden la suma y la firma.
- Las claves (minisign, keystore del APK) nunca entran en el repositorio.
- Interfaz con Slint, con el estilo nativo de cada sistema (Fluent en Windows y Linux, Material en Android), y
  licencia *royalty-free* de Slint: el diálogo «Acerca de» incluye `AboutSlint`.
