//! Los PDF se leen en otro proceso, sin permisos: en Windows, un AppContainer estricto sin red ni archivos, con la
//! memoria limitada y que no puede abrir programas; en Linux, lo mismo con Landlock y seccomp; en Android, un servicio
//! `isolatedProcess` con seccomp. Si un PDF aprovecha un fallo de PDFium o del OCR, no sale de ahí.
//!
//! En Windows y Linux, el programa y el proceso aislado son el mismo ejecutable, llamado de otra forma: su `main`
//! empieza por [`si_soy_el_aislado`]. En Android, el proceso es un servicio de la app que llama a [`atender`]. El programa le pasa el PDF abierto solo para leer y recibe el libro por partes, con el
//! avance; el EPUB lo escribe el programa. Se usa un proceso nuevo para cada PDF, y lo que devuelve se comprueba antes
//! de usarlo.

mod hijo;
mod mensajes;
mod proceso;
#[cfg(any(target_os = "linux", target_os = "android"))]
mod linux;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "unix.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
mod sistema;

#[cfg(target_os = "android")]
pub use sistema::{Lanzador, atender, usar_lanzador};

use nucleo::{Encargo, Error, Evento, Leido};
use std::path::{Path, PathBuf};

/// Argumento con el que el ejecutable se llama a sí mismo.
#[cfg(not(target_os = "android"))]
const ARGUMENTO: &str = "--aislado";

/// Lo que necesita el proceso aislado: el ejecutable que se lanza, PDFium y la carpeta del OCR.
#[derive(Debug, Clone)]
pub struct Taller {
    pub programa: PathBuf,
    /// La biblioteca PDFium.
    pub pdfium: PathBuf,
    /// La carpeta con ONNX Runtime y los modelos del OCR, si está.
    pub ocr: Option<PathBuf>,
}

impl Taller {
    /// El propio ejecutable, PDFium y el OCR, en las carpetas indicadas o junto a él.
    #[cfg(not(target_os = "android"))]
    pub fn nuevo(pdfium: Option<&Path>, ocr: Option<&Path>) -> Result<Taller, Error> {
        // El proceso aislado trabaja desde otra carpeta: una ruta relativa no le sirve
        let pdfium = std::path::absolute(nucleo::pdf::buscar_pdfium(pdfium)?).map_err(|_| Error::SinPdfium)?;
        let ocr = nucleo::ocr::carpeta(ocr).and_then(|c| std::path::absolute(c).ok());
        Ok(Taller { programa: std::env::current_exe().map_err(|_| Error::SinAislar)?, pdfium, ocr })
    }

    /// En Android, el proceso es un servicio de la app, con PDFium dentro del APK: solo hace falta el OCR, que se le da
    /// abierto.
    #[cfg(target_os = "android")]
    pub fn nuevo(_pdfium: Option<&Path>, ocr: Option<&Path>) -> Result<Taller, Error> {
        Ok(Taller { programa: PathBuf::new(), pdfium: PathBuf::new(), ocr: nucleo::ocr::carpeta(ocr) })
    }

    /// Lee el PDF en un proceso aislado nuevo. Es lo que se da a `nucleo::convertir_con` para leer cada PDF: para el
    /// proceso en el momento en que `parar` diga que sí.
    pub fn leer(
        &self,
        ruta: &Path,
        encargo: &Encargo,
        progreso: &mut dyn FnMut(Evento),
        parar: &(dyn Fn() -> bool + Sync),
    ) -> Result<Leido, Error> {
        proceso::leer(self, ruta, encargo, progreso, parar)
    }

    /// Analiza el PDF sin convertirlo, en un proceso aislado nuevo (la pantalla previa y `--analizar`).
    pub fn analizar(&self, ruta: &Path, encargo: &Encargo, parar: &(dyn Fn() -> bool + Sync)) -> Result<nucleo::Diagnostico, Error> {
        proceso::analizar(self, ruta, encargo, parar)
    }
}

/// Lanza el proceso con un PDF y da sus tuberías sin más, para las pruebas del aislamiento: por dónde se lee y por
/// dónde se escribe. Se cierra al soltar lo primero. Lo último es su número en el sistema.
#[doc(hidden)]
pub fn lanzar_en_crudo(t: &Taller, pdf: &std::fs::File) -> Option<(Box<dyn std::any::Any>, std::fs::File, std::fs::File, u32)> {
    let l = sistema::lanzar(t, pdf)?;
    let numero = l.hijo.numero;
    Some((Box::new(l.hijo), l.canal.entrada, l.canal.salida, numero))
}

/// Hasta dónde llega el aislamiento en este equipo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proteccion {
    /// Sin red, sin escribir ni leer los archivos del usuario y sin abrir programas.
    Completa,
    /// Lo mismo, pero puede leer los archivos del usuario: Linux sin Landlock (núcleo anterior al 5.13 o desactivado).
    LeeArchivos,
}

pub fn proteccion() -> Proteccion {
    #[cfg(target_os = "linux")]
    if linux::version_landlock() < 1 {
        return Proteccion::LeeArchivos;
    }
    Proteccion::Completa
}

/// Para las pruebas del aislamiento: encierra este proceso como al proceso aislado, sin dejarle leer nada más.
#[doc(hidden)]
pub fn encerrar_sin_mas() -> bool {
    sistema::encerrar(&[])
}

/// Está abierta la ventana principal. El instalador y el desinstalador lo miran antes de tocar los archivos.
pub const APP_ABIERTA: &str = "pdf-epub-app";
/// La orden de terminal está convirtiendo: usa los mismos archivos que la app.
pub const EN_USO: &str = "pdf-epub-en-uso";

/// Lo avisa a los demás programas, hasta que este proceso termine.
pub fn avisar(que: &str) {
    sistema::avisar(que);
}

/// Algún proceso lo está avisando.
pub fn avisado(que: &str) -> bool {
    sistema::avisado(que)
}

/// Al desinstalar: quita del sistema la identidad del proceso aislado, con su carpeta.
pub fn quitar_identidad() {
    sistema::quitar_identidad();
}

/// Lo primero de cada `main`: si el ejecutable se ha lanzado como proceso aislado, hace su trabajo y no vuelve.
pub fn si_soy_el_aislado() {
    #[cfg(not(target_os = "android"))]
    if std::env::args_os().nth(1).is_some_and(|a| a == ARGUMENTO) {
        hijo::atender();
        std::process::exit(0);
    }
}
