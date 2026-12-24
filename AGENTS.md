# Conversor PDF a EPUB: instrucciones para agentes

App en Rust y Slint para Windows, Linux y Android que convierte PDF a EPUB sin conexión.

**Antes de trabajar, lee entero [`CLAUDE.md`](CLAUDE.md), en esta misma carpeta.** Sus reglas valen para cualquier
agente, no solo para Claude Code. Las reglas nuevas se escriben allí, no aquí.

Lo que no puede fallar, aunque todavía no lo hayas leído:

- **Los PDF, siempre en el proceso aislado** (`crates/aislado`): la app y la terminal no llaman nunca a
  `nucleo::convertir`, `leer_libro` ni `cargar_pdfium` directamente.
- **Tres idiomas:** los textos de la interfaz y la documentación se cambian a la vez en castellano, catalán e inglés.
  El `CHANGELOG.md` va solo en castellano.
- **Privacidad:** `privado/` y las claves no se suben nunca. Para probar, los PDF de `tests/corpus`;
  los de `privado/`, solo con `herramientas/probar-privados.sh`, que da números. No leas documentos personales.
- **Plan y siguiente paso:** `privado/pdf-epub-plan.md`, que solo está en el equipo del autor.
- **Antes de dar algo por terminado:** `cargo test --locked --workspace` y
  `cargo clippy --locked --workspace --all-targets -- -D warnings`. Necesitan `herramientas/recursos.sh linux-x64`.
- **Commits, etiquetas y push,** solo si el usuario los pide.
