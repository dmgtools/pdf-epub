//! «Conversor PDF a EPUB» en Windows y Linux. Todo está en la biblioteca (`lib.rs` y `escritorio.rs`).
//!
//! Uso: `pdf-epub-app [--menu] [--subcarpetas | --sin-subcarpetas] [archivo.pdf | carpeta]...`

// En Windows, sin ventana de consola detrás de la app (en la compilación de depuración se deja, para ver los avisos)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Si este ejecutable se ha lanzado como proceso aislado, lee su PDF y termina aquí
    aislado::si_soy_el_aislado();
    pdf_epub_app::escritorio::ejecutar()
}
