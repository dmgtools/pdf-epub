//! Núcleo de «Conversor PDF a EPUB»: PDF → modelo de libro → EPUB.
//!
//! No sabe nada de la interfaz ni de la red: solo convierte y avisa del progreso con eventos.
//! Lo usan la línea de comandos, la app de escritorio y la de Android.

pub mod epub;
pub mod fijo;
pub mod idioma;
pub mod libro;
pub mod maqueta;
#[cfg(feature = "ocr")]
pub mod ocr;
pub mod pdf;

pub use epub::Estilo;
pub use pdfium_render::prelude::Pdfium;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Versión del programa (la misma en todas las plataformas).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Idiomas que la app sabe tratar, tanto en la interfaz como en los libros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Idioma {
    Castellano,
    Catalan,
    Ingles,
}

impl Idioma {
    /// Código BCP 47 para `dc:language` y `xml:lang`.
    pub fn codigo(self) -> &'static str {
        match self {
            Idioma::Castellano => "es",
            Idioma::Catalan => "ca",
            Idioma::Ingles => "en",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Error {
    /// No se encuentra la biblioteca PDFium.
    SinPdfium,
    /// El archivo no empieza por `%PDF-`.
    NoEsPdf,
    /// Pide contraseña para abrirse.
    Protegido,
    PdfDanado(String),
    Lectura(String),
    Escritura(String),
    Cancelado,
    /// El OCR no se ha podido cargar o ha fallado.
    Ocr(String),
    /// El PDF supera uno de los límites de la configuración.
    Limite(Limite),
    /// El proceso aislado que lo leía se ha cerrado antes de terminar: un fallo, la memoria o un PDF malicioso.
    Detenido,
    /// No se ha podido crear el proceso aislado: sin él, el PDF no se abre.
    SinAislar,
    /// Lo que ha devuelto el proceso aislado, o el EPUB que saldría, no es como tiene que ser: no se guarda.
    Rechazado,
    /// La contraseña dada no abre el PDF.
    ClaveIncorrecta,
}

/// Qué límite supera un PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limite {
    Tamano,
    Paginas,
    Tiempo,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::SinPdfium => write!(f, "no se encuentra la biblioteca PDFium"),
            Error::NoEsPdf => write!(f, "no es un PDF"),
            Error::Protegido => write!(f, "el PDF está protegido con contraseña"),
            Error::PdfDanado(e) => write!(f, "PDF dañado: {e}"),
            Error::Lectura(e) => write!(f, "no se puede leer: {e}"),
            Error::Escritura(e) => write!(f, "no se puede escribir: {e}"),
            Error::Cancelado => write!(f, "cancelado"),
            Error::Ocr(e) => write!(f, "OCR: {e}"),
            Error::Limite(Limite::Tamano) => write!(f, "el PDF supera el límite de tamaño"),
            Error::Limite(Limite::Paginas) => write!(f, "el PDF supera el límite de páginas"),
            Error::Limite(Limite::Tiempo) => write!(f, "la conversión supera el límite de tiempo"),
            Error::Detenido => write!(f, "el proceso que leía el PDF se ha cerrado antes de terminar"),
            Error::SinAislar => write!(f, "no se ha podido crear el proceso aislado en el que se abren los PDF"),
            Error::ClaveIncorrecta => write!(f, "la contraseña no es la de este PDF"),
            Error::Rechazado => write!(f, "lo que ha salido de leer el PDF no es válido y no se ha guardado: el PDF puede ser malicioso"),
        }
    }
}

impl std::error::Error for Error {}

/// Cómo se convierte el libro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modo {
    /// Texto adaptable si el PDF tiene texto; páginas como imagen si casi no tiene (cómic, escaneado).
    Automatico,
    /// Siempre texto adaptable.
    Texto,
    /// Siempre páginas como imagen (maquetación fija).
    Paginas,
}

/// Por debajo de estos caracteres por página, el modo automático hace páginas como imagen.
const TEXTO_MINIMO_POR_PAGINA: f32 = 50.0;

/// Qué hacer si el `.epub` ya existe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiExiste {
    Dejar,
    Sustituir,
    /// `Mi libro (2).epub`
    Numerar,
}

/// Límites de cada PDF, para que uno enorme o hecho a propósito no se quede con el ordenador: el tamaño del
/// archivo y las páginas se miran antes de leerlo; el tiempo, entre página y página (una sola página que no acaba
/// nunca no se puede cortar sin aislar PDFium en otro proceso).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limites {
    pub bytes: Option<u64>,
    pub paginas: Option<usize>,
    pub tiempo: Option<Duration>,
}

impl Limites {
    /// Los de por defecto: de sobra para cualquier libro, incluso escaneado y con OCR en un móvil.
    pub const NORMALES: Limites =
        Limites { bytes: Some(2 << 30), paginas: Some(10_000), tiempo: Some(Duration::from_secs(2 * 3600)) };
    /// Para PDF de fuera de confianza: 200 MB, 2.000 páginas y 20 minutos.
    pub const ESTRICTOS: Limites =
        Limites { bytes: Some(200 << 20), paginas: Some(2_000), tiempo: Some(Duration::from_secs(20 * 60)) };
    pub const NINGUNO: Limites = Limites { bytes: None, paginas: None, tiempo: None };
}

#[derive(Debug, Clone)]
pub struct Opciones {
    pub modo: Modo,
    /// `None`: detectar el idioma de cada libro.
    pub idioma: Option<Idioma>,
    pub imagenes: bool,
    /// Lado mayor de las imágenes en píxeles (0 = original).
    pub lado_imagen: u32,
    pub calidad_jpeg: u8,
    pub portada: bool,
    pub quitar_cabeceras: bool,
    pub estilo: Estilo,
    pub si_existe: SiExiste,
    pub subcarpetas: bool,
    /// Solo dice qué haría, sin escribir nada.
    pub simulacion: bool,
    /// Pasar por el OCR las páginas escaneadas (si la carpeta `ocr/` está disponible).
    pub ocr: bool,
    /// Pasar por el OCR todas las páginas, aunque tengan texto (para PDF con el texto estropeado).
    pub ocr_todas: bool,
    /// Notas al pie emergentes (`epub:type="noteref"`); si no, enlaces normales a las notas del final.
    pub notas_emergentes: bool,
    /// Carpeta del OCR (`None`: la variable `PDF_EPUB_OCR` o `ocr/` junto al ejecutable).
    pub carpeta_ocr: Option<PathBuf>,
    pub limites: Limites,
    /// Contraseña para abrir los PDF protegidos. Nunca se guarda.
    pub clave: Option<String>,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones {
            modo: Modo::Automatico,
            idioma: None,
            imagenes: true,
            lado_imagen: 1200,
            calidad_jpeg: 82,
            portada: true,
            quitar_cabeceras: true,
            estilo: Estilo::Clasico,
            si_existe: SiExiste::Dejar,
            subcarpetas: true,
            simulacion: false,
            ocr: true,
            ocr_todas: false,
            notas_emergentes: true,
            carpeta_ocr: None,
            limites: Limites::NORMALES,
            clave: None,
        }
    }
}

/// Resultado de convertir un archivo.
#[derive(Debug, Clone, PartialEq)]
pub enum Estado {
    Convertido { destino: PathBuf, detalles: Detalles },
    YaExistia { destino: PathBuf },
    Simulado { destino: PathBuf },
    Fallo(Error),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Detalles {
    pub paginas: usize,
    pub capitulos: usize,
    pub imagenes: usize,
    pub idioma: Option<&'static str>,
    /// Páginas como imagen (maquetación fija).
    pub fijo: bool,
    pub bytes: u64,
    pub segundos: f32,
    /// Páginas leídas con OCR.
    pub paginas_ocr: usize,
    /// Confianza media del OCR (0–1), si hubo páginas con OCR.
    pub confianza_ocr: Option<f32>,
}

/// Por debajo de esta confianza media, el resultado del OCR conviene revisarlo.
pub const CONFIANZA_OCR_REVISAR: f32 = 0.90;

impl Detalles {
    /// El OCR no está seguro de bastantes palabras: el estado es «Con OCR, revisar».
    pub fn revisar(&self) -> bool {
        self.confianza_ocr.is_some_and(|c| c < CONFIANZA_OCR_REVISAR)
    }
}

/// Motores de OCR que leen páginas a la vez, y los hilos de cada uno: un motor por cada 4 núcleos (como mucho 4),
/// porque un motor solo no aprovecha bien muchos núcleos.
#[cfg(feature = "ocr")]
fn reparto_ocr() -> (usize, usize) {
    let nucleos = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    let motores = (nucleos / 4).clamp(1, 4);
    (motores, (nucleos / motores).clamp(1, 8))
}

/// Los motores de OCR del proceso: se cargan la primera vez que hacen falta (ONNX Runtime y los modelos) y se
/// comparten entre conversiones.
#[cfg(feature = "ocr")]
static OCR: std::sync::OnceLock<Result<Vec<std::sync::Mutex<ocr::Ocr>>, String>> = std::sync::OnceLock::new();

/// Lee una imagen con un motor libre (cargándolos si es la primera vez).
#[cfg(feature = "ocr")]
fn leer_con_ocr(carpeta: Option<&Path>, img: &image::RgbImage) -> Result<Vec<pdf::LineaOcr>, Error> {
    let motores = OCR.get_or_init(|| {
        // Con los modelos ya leídos (el proceso aislado de Android), la carpeta no se usa
        let dir = if ocr::hay_modelos() {
            PathBuf::new()
        } else {
            ocr::carpeta(carpeta).ok_or_else(|| "no se encuentra la carpeta ocr/ con los modelos".to_string())?
        };
        let (n, hilos) = reparto_ocr();
        (0..n).map(|_| ocr::Ocr::cargar(&dir, hilos).map(std::sync::Mutex::new).map_err(|e| e.to_string())).collect()
    });
    let motores = motores.as_ref().map_err(|e| Error::Ocr(e.clone()))?;
    // Hay tantos hilos leyendo como motores: siempre queda uno libre (si no, se espera al primero)
    let mut motor = match motores.iter().find_map(|m| m.try_lock().ok()) {
        Some(m) => m,
        None => motores[0].lock().map_err(|_| Error::Ocr("bloqueado".into()))?,
    };
    motor.leer(img)
}

#[cfg(feature = "ocr")]
fn hilos_ocr() -> usize {
    reparto_ocr().0
}

/// Motores de OCR que leen a la vez en este equipo. Cada uno usa hasta 1 GB: de esto sale el límite de memoria del
/// proceso aislado.
pub fn motores_ocr() -> usize {
    hilos_ocr()
}

#[cfg(not(feature = "ocr"))]
fn hilos_ocr() -> usize {
    1
}

#[cfg(not(feature = "ocr"))]
fn leer_con_ocr(_: Option<&Path>, _: &image::RgbImage) -> Result<Vec<pdf::LineaOcr>, Error> {
    Err(Error::Ocr("esta compilación no incluye OCR".into()))
}

/// Mínimo de letras por página (de media, en la muestra) para tratar un PDF sin texto como libro escaneado y no
/// como cómic.
const LETRAS_LIBRO_ESCANEADO: f32 = 600.0;

/// Lo que va pasando, para la barra de progreso.
#[derive(Debug, Clone)]
pub enum Evento<'a> {
    Empieza { archivo: &'a Path, indice: usize, total: usize },
    /// Leyendo la página `pagina` de `de`.
    Pagina { pagina: usize, de: usize },
    /// Pasando por el OCR la página `pagina` de `de`.
    Ocr { pagina: usize, de: usize },
    /// Escribiendo el EPUB.
    Escribiendo,
    Termina { archivo: &'a Path, estado: &'a Estado },
}

/// `Mi libro.pdf` → `Mi libro.epub`, en la misma carpeta.
pub fn ruta_epub(pdf: &Path) -> PathBuf {
    pdf.with_extension("epub")
}

/// `Mi libro (2).epub`, o el primer número que no exista: dónde va el EPUB con «Si existe: crear otro».
pub fn ruta_epub_numerada(pdf: &Path) -> PathBuf {
    let base = pdf.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut destino = ruta_epub(pdf);
    let mut n = 2;
    while destino.exists() {
        destino = pdf.with_file_name(format!("{base} ({n}).epub"));
        n += 1;
    }
    destino
}

/// Comprueba que el archivo empieza por la firma de un PDF (en los primeros 1024 bytes, como los lectores).
pub fn es_pdf(ruta: &Path) -> Result<bool, Error> {
    use std::io::Read;
    let mut f = std::fs::File::open(ruta).map_err(|e| Error::Lectura(e.to_string()))?;
    let mut buf = [0u8; 1024];
    let n = f.read(&mut buf).map_err(|e| Error::Lectura(e.to_string()))?;
    Ok(buf[..n].windows(5).any(|w| w == b"%PDF-"))
}

/// Lista los PDF de las rutas dadas (archivos sueltos y carpetas, con subcarpetas si se pide), sin repetir.
pub fn expandir(rutas: &[PathBuf], subcarpetas: bool) -> Vec<PathBuf> {
    fn recorrer(dir: &Path, sub: bool, v: &mut Vec<PathBuf>) {
        let Ok(entradas) = std::fs::read_dir(dir) else { return };
        let mut entradas: Vec<_> = entradas.flatten().map(|e| e.path()).collect();
        entradas.sort();
        for p in entradas {
            if p.is_dir() {
                if sub {
                    recorrer(&p, sub, v);
                }
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                v.push(p);
            }
        }
    }
    let mut v = Vec::new();
    for r in rutas {
        if r.is_dir() {
            recorrer(r, subcarpetas, &mut v);
        } else {
            v.push(r.clone());
        }
    }
    let mut vistos = std::collections::HashSet::new();
    v.retain(|p| vistos.insert(p.canonicalize().unwrap_or_else(|_| p.clone())));
    v
}

/// Identificador estable a partir del contenido (el mismo PDF da siempre el mismo EPUB).
fn identificador(ruta: &Path) -> String {
    use std::io::Read;
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    if let Ok(mut f) = std::fs::File::open(ruta) {
        let mut buf = vec![0u8; 1 << 16];
        while let Ok(n) = f.read(&mut buf) {
            if n == 0 {
                break;
            }
            for b in &buf[..n] {
                h1 = (h1 ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
                h2 = (h2 ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_0193).rotate_left(5);
            }
        }
    }
    let x = format!("{h1:016x}{h2:016x}");
    format!("urn:uuid:{}-{}-8{}-a{}-{}", &x[0..8], &x[8..12], &x[13..16], &x[17..20], &x[20..32])
}

/// Título y autor: los metadatos del PDF si parecen buenos; si no, el nombre del archivo.
fn titulo_y_autor(doc: &pdf::Documento, nombre: &str) -> (String, Option<String>) {
    let malo = |t: &str| {
        let l = t.to_lowercase();
        t.chars().count() < 2
            || l.starts_with("microsoft word")
            || l.contains(".doc")
            || l.contains(".pdf")
            || l.contains(".indd")
            || l.contains(".tex")
            || l == "untitled"
            || l == "sin título"
            || l == "documento"
            || l == "document"
    };
    let titulo = doc.titulo.clone().filter(|t| !malo(t)).unwrap_or_else(|| nombre.to_string());
    let autor = doc.autor.clone().filter(|a| {
        let l = a.to_lowercase();
        !malo(a) && !["user", "usuario", "admin", "administrator", "administrador", "unknown", "owner", "pc"].contains(&l.as_str())
    });
    (titulo, autor)
}

/// Lo que necesita quien lee el PDF (el proceso aislado): las opciones de lectura y lo que él no puede mirar, porque
/// no tiene acceso a los archivos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Encargo {
    pub modo: Modo,
    pub idioma: Option<Idioma>,
    pub imagenes: bool,
    pub lado_imagen: u32,
    pub calidad_jpeg: u8,
    pub portada: bool,
    pub quitar_cabeceras: bool,
    pub ocr: bool,
    pub ocr_todas: bool,
    pub carpeta_ocr: Option<PathBuf>,
    /// Límite de páginas: se mira al abrirlo.
    pub max_paginas: Option<usize>,
    /// Nombre del archivo, sin la extensión: es el título si el PDF no trae uno bueno.
    pub nombre: String,
    pub identificador: String,
    /// La contraseña, si la pide (se le da al proceso aislado y se olvida).
    pub clave: Option<String>,
}

impl Encargo {
    pub fn nuevo(ruta: &Path, op: &Opciones) -> Encargo {
        Encargo {
            modo: op.modo,
            idioma: op.idioma,
            imagenes: op.imagenes,
            lado_imagen: op.lado_imagen,
            calidad_jpeg: op.calidad_jpeg,
            portada: op.portada,
            quitar_cabeceras: op.quitar_cabeceras,
            ocr: op.ocr,
            ocr_todas: op.ocr_todas,
            carpeta_ocr: op.carpeta_ocr.clone(),
            max_paginas: op.limites.paginas,
            nombre: ruta.file_stem().map(|s| s.to_string_lossy().trim().to_string()).unwrap_or_default(),
            identificador: identificador(ruta),
            clave: op.clave.clone(),
        }
    }
}

/// El libro que sale de leer el PDF, todavía sin escribir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Leido {
    /// Texto adaptable, con las páginas que han pasado por el OCR y su confianza media.
    Texto { libro: libro::Libro, paginas_ocr: usize, confianza_ocr: Option<f32> },
    /// Páginas como imagen.
    Fijo(fijo::LibroFijo),
}

impl Leido {
    /// Que se pueda escribir tal cual: ver [`libro::Libro::comprobar`].
    pub fn comprobar(&self) -> bool {
        match self {
            Leido::Texto { libro, .. } => libro.comprobar(),
            Leido::Fijo(libro) => libro.comprobar(),
        }
    }
}

/// Quien lee el PDF: recibe su ruta y el encargo, cuenta por dónde va y para en cuanto se le dice. La app y la orden
/// de terminal lo hacen en el proceso aislado; [`convertir`], aquí mismo.
pub type Lector<'a> = dyn FnMut(&Path, &Encargo, &mut dyn FnMut(Evento), &(dyn Fn() -> bool + Sync)) -> Result<Leido, Error> + 'a;

/// Convierte un PDF en su EPUB, en la misma carpeta y con el mismo nombre, leyéndolo en este mismo proceso. Nunca
/// pregunta nada.
pub fn convertir(
    pdfium: &Pdfium,
    ruta: &Path,
    op: &Opciones,
    progreso: &mut dyn FnMut(Evento),
    cancelado: &AtomicBool,
) -> Estado {
    convertir_con(ruta, op, progreso, cancelado, &mut |ruta, encargo, progreso, parar| {
        leer_libro(pdfium, &pdf::Fuente::abrir(ruta)?.con_clave(encargo.clave.clone()), encargo, progreso, parar)
    })
}

/// Convierte un PDF en su EPUB: `leer` lee el PDF y aquí se escribe el EPUB.
pub fn convertir_con(
    ruta: &Path,
    op: &Opciones,
    progreso: &mut dyn FnMut(Evento),
    cancelado: &AtomicBool,
    leer: &mut Lector,
) -> Estado {
    let inicio = Instant::now();
    // Pasado el límite de tiempo, se para como si se hubiera cancelado
    let plazo = op.limites.tiempo.map(|t| inicio + t);
    let fuera_de_plazo = || plazo.is_some_and(|p| Instant::now() >= p);
    let parar = || cancelado.load(Ordering::Relaxed) || fuera_de_plazo();
    match convertir_hasta(ruta, op, progreso, &parar, inicio, leer) {
        Estado::Fallo(Error::Cancelado) if !cancelado.load(Ordering::Relaxed) && fuera_de_plazo() => {
            Estado::Fallo(Error::Limite(Limite::Tiempo))
        }
        estado => estado,
    }
}

/// `convertir_con`, parando en cuanto `parar` diga que sí (cancelado o fuera de plazo).
fn convertir_hasta(
    ruta: &Path,
    op: &Opciones,
    progreso: &mut dyn FnMut(Evento),
    parar: &(dyn Fn() -> bool + Sync),
    inicio: Instant,
    leer: &mut Lector,
) -> Estado {
    let mut destino = ruta_epub(ruta);
    match es_pdf(ruta) {
        Ok(true) => {}
        Ok(false) => return Estado::Fallo(Error::NoEsPdf),
        Err(e) => return Estado::Fallo(e),
    }
    if destino.exists() {
        match op.si_existe {
            SiExiste::Dejar => return Estado::YaExistia { destino },
            SiExiste::Sustituir => {}
            SiExiste::Numerar => destino = ruta_epub_numerada(ruta),
        }
    }
    if op.simulacion {
        return Estado::Simulado { destino };
    }
    // Límite de tamaño, antes de leerlo (el de páginas lo mira quien lo lee)
    if let Some(max) = op.limites.bytes {
        match std::fs::metadata(ruta) {
            Ok(m) if m.len() > max => return Estado::Fallo(Error::Limite(Limite::Tamano)),
            Ok(_) => {}
            Err(e) => return Estado::Fallo(Error::Lectura(e.to_string())),
        }
    }
    let leido = match leer(ruta, &Encargo::nuevo(ruta, op), progreso, parar) {
        Ok(l) if l.comprobar() => l,
        Ok(_) => return Estado::Fallo(Error::Rechazado),
        Err(e) => return Estado::Fallo(e),
    };
    match leido {
        Leido::Texto { libro, paginas_ocr, confianza_ocr } => {
            if parar() {
                return Estado::Fallo(Error::Cancelado);
            }
            progreso(Evento::Escribiendo);
            let bytes = match escribir_seguro(&destino, parar, |p| epub::escribir(&libro, p, op.estilo, op.notas_emergentes)) {
                Ok(b) => b,
                Err(e) => return Estado::Fallo(e),
            };
            Estado::Convertido {
                destino,
                detalles: Detalles {
                    paginas: libro.paginas_pdf,
                    capitulos: libro.capitulos.len(),
                    imagenes: libro.imagenes.len(),
                    idioma: Some(libro.idioma.codigo()),
                    fijo: false,
                    bytes,
                    segundos: inicio.elapsed().as_secs_f32(),
                    paginas_ocr,
                    confianza_ocr,
                },
            }
        }
        Leido::Fijo(libro) => match escribir_seguro(&destino, parar, |p| fijo::escribir(&libro, p)) {
            Ok(bytes) => Estado::Convertido {
                destino,
                detalles: Detalles {
                    paginas: libro.paginas.len(),
                    capitulos: 0,
                    imagenes: libro.paginas.len(),
                    idioma: Some(libro.idioma.codigo()),
                    fijo: true,
                    bytes,
                    segundos: inicio.elapsed().as_secs_f32(),
                    paginas_ocr: 0,
                    confianza_ocr: None,
                },
            },
            Err(e) => Estado::Fallo(e),
        },
    }
}

/// ¿Sale con las páginas como imagen? Lo que dice el modo y, en el automático, el texto que tiene: con poco, una
/// muestra del OCR decide entre libro escaneado (texto, con OCR) y cómic o revista (páginas como imagen).
fn como_imagenes(pdfium: &Pdfium, pdf: &pdf::Fuente, encargo: &Encargo, lector_ocr: pdf::LectorOcr) -> Result<bool, Error> {
    Ok(match encargo.modo {
        Modo::Texto => false,
        Modo::Paginas => true,
        Modo::Automatico => {
            let t = pdf::texto_por_pagina(pdfium, pdf)?;
            if t >= TEXTO_MINIMO_POR_PAGINA {
                false
            } else {
                // Casi sin texto: libro escaneado (con OCR) o cómic (páginas como imagen)
                let muestra = if encargo.ocr { pdf::muestra_ocr(pdfium, pdf, lector_ocr) } else { Err(Error::Ocr(String::new())) };
                if std::env::var_os("PDF_EPUB_DEPURAR").is_some() {
                    eprintln!("{t:.0} caracteres por página; muestra del OCR: {muestra:?}");
                }
                match muestra {
                    Ok((letras, confianza)) => letras < LETRAS_LIBRO_ESCANEADO || confianza < 0.6,
                    Err(Error::Ocr(_)) => true,
                    Err(e) => return Err(e),
                }
            }
        }
    })
}

/// Lo que se sabe de un PDF sin convertirlo: lo que enseña la pantalla previa y `pdf-epub --analizar`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostico {
    pub paginas: usize,
    pub con_texto: usize,
    /// Cubiertas de imágenes y casi sin letras: pasan por el OCR, si está.
    pub escaneadas: usize,
    /// Con el modo automático, saldría con las páginas como imagen (cómic, revista…); si no, como texto.
    pub fijo: bool,
    /// El idioma detectado (`None`: no se sabe, p. ej. escaneado).
    pub idioma: Option<Idioma>,
    /// Firmado digitalmente (el EPUB no lleva la firma).
    pub firmado: bool,
    /// Lleva adjuntos o JavaScript (ni se ejecutan ni pasan al EPUB).
    pub adjuntos: bool,
    pub javascript: bool,
    /// Se ha abierto con la contraseña (el EPUB sale sin ella).
    pub con_clave: bool,
}

impl Diagnostico {
    /// ¿Saldrá con las páginas como imagen con este modo?
    pub fn saldra_fijo(&self, modo: Modo) -> bool {
        match modo {
            Modo::Automatico => self.fijo,
            Modo::Texto => false,
            Modo::Paginas => true,
        }
    }
}

/// Analiza el PDF sin convertirlo (en el proceso aislado): decide como la conversión en modo automático si saldría
/// como texto o como imágenes, así que tarda más con los escaneados (la muestra del OCR). El modo y el idioma de la
/// configuración se aplican después, sin volver a analizarlo; si cambia el OCR, sí hay que volver a hacerlo.
pub fn diagnosticar(pdfium: &Pdfium, pdf: &pdf::Fuente, encargo: &Encargo) -> Result<Diagnostico, Error> {
    let pdf::Paginas { tipos, muestra, firmado, adjuntos, con_clave } = pdf::tipos_de_pagina(pdfium, pdf)?;
    let cuantas = |t: pdf::TipoPagina| tipos.iter().filter(|x| **x == t).count();
    let carpeta_ocr = encargo.carpeta_ocr.clone();
    let leer_ocr = |img: &image::RgbImage| leer_con_ocr(carpeta_ocr.as_deref(), img);
    let lector_ocr = pdf::LectorOcr { leer: &leer_ocr, hilos: hilos_ocr(), todas: encargo.ocr_todas };
    let fijo = como_imagenes(pdfium, pdf, &Encargo { modo: Modo::Automatico, ..encargo.clone() }, lector_ocr)?;
    // En los bytes del archivo: no hace falta abrirlo otra vez (en un PDF comprimido puede no verse)
    let vistas = pdf.marcas(&[b"/JavaScript", b"/JS ", b"/JS(", b"/JS<", b"/JS\n", b"/JS\r", b"/EmbeddedFile"]);
    let javascript = vistas[..6].iter().any(|v| *v);
    Ok(Diagnostico {
        paginas: tipos.len(),
        con_texto: cuantas(pdf::TipoPagina::ConTexto),
        escaneadas: cuantas(pdf::TipoPagina::Escaneada),
        fijo,
        idioma: idioma::detectar(&muestra),
        firmado,
        adjuntos: adjuntos || vistas[6],
        javascript,
        con_clave,
    })
}

/// Lee el PDF y monta el libro, sin escribir nada: es lo único que usa PDFium y el OCR, y lo que hace el proceso
/// aislado.
pub fn leer_libro(
    pdfium: &Pdfium,
    pdf: &pdf::Fuente,
    encargo: &Encargo,
    progreso: &mut dyn FnMut(Evento),
    parar: &(dyn Fn() -> bool + Sync),
) -> Result<Leido, Error> {
    if let Some(max) = encargo.max_paginas
        && pdf::contar_paginas(pdfium, pdf)? > max
    {
        return Err(Error::Limite(Limite::Paginas));
    }

    let carpeta_ocr = encargo.carpeta_ocr.clone();
    let leer_ocr = |img: &image::RgbImage| leer_con_ocr(carpeta_ocr.as_deref(), img);
    let lector_ocr = pdf::LectorOcr { leer: &leer_ocr, hilos: hilos_ocr(), todas: encargo.ocr_todas };
    let fijo = como_imagenes(pdfium, pdf, encargo, lector_ocr)?;
    if fijo {
        return leer_fijo(pdfium, pdf, encargo, progreso, parar);
    }

    let img = pdf::OpcionesImagen {
        incluir: encargo.imagenes,
        lado_max: encargo.lado_imagen,
        calidad_jpeg: encargo.calidad_jpeg,
        portada: encargo.portada,
    };
    let lector = encargo.ocr.then_some(lector_ocr);
    let paso = |p, de, ocr: bool| {
        progreso(if ocr { Evento::Ocr { pagina: p, de } } else { Evento::Pagina { pagina: p, de } })
    };
    let doc = pdf::leer(pdfium, pdf, img, paso, parar, lector)?;

    // Primera pasada para detectar el idioma (las reglas de guiones dependen de él)
    let opm = maqueta::OpcionesMaqueta { quitar_cabeceras: encargo.quitar_cabeceras };
    let idioma = encargo.idioma.unwrap_or_else(|| {
        let muestra: String = doc
            .paginas
            .iter()
            .skip(doc.paginas.len() / 10)
            .flat_map(|p| p.lineas.iter())
            .take(150)
            .map(|l| l.texto() + " ")
            .collect();
        idioma::detectar(&muestra).unwrap_or(Idioma::Castellano)
    });
    let mut maq = maqueta::maquetar(&doc, idioma, opm);
    // OCR: confianza (ponderada por páginas) y arreglos de lo que los modelos no saben leer («¡», «l·l»)
    let confianzas: Vec<f32> = doc.paginas.iter().filter_map(|p| p.ocr).collect();
    let confianza_ocr = (!confianzas.is_empty()).then(|| confianzas.iter().sum::<f32>() / confianzas.len() as f32);
    if confianzas.len() * 2 >= doc.paginas.len().max(1) {
        maqueta::corregir_ocr(&mut maq.capitulos, idioma);
    }
    let (titulo, autor) = titulo_y_autor(&doc, &encargo.nombre);
    let libro = libro::Libro {
        titulo,
        autor,
        idioma,
        identificador: encargo.identificador.clone(),
        portada: doc.portada.clone(),
        capitulos: maq.capitulos,
        indice: maq.indice,
        imagenes: maq.imagenes,
        notas: maq.notas,
        paginas_pdf: doc.paginas.len(),
    };
    Ok(Leido::Texto { libro, paginas_ocr: confianzas.len(), confianza_ocr })
}

/// Escribe el EPUB en `.epub.part` y lo renombra a `destino` (borra el parcial si algo falla o se cancela).
fn escribir_seguro(destino: &Path, parar: &dyn Fn() -> bool, escribir: impl FnOnce(&Path) -> Result<(), Error>) -> Result<u64, Error> {
    let parcial = destino.with_extension("epub.part");
    // Antes de guardarlo, un último repaso del EPUB tal como ha quedado
    let r = escribir(&parcial).and_then(|()| epub::revisar(&parcial)).and_then(|()| {
        if parar() {
            return Err(Error::Cancelado);
        }
        std::fs::rename(&parcial, destino).map_err(|e| Error::Escritura(e.to_string()))
    });
    if let Err(e) = r {
        let _ = std::fs::remove_file(&parcial);
        return Err(e);
    }
    Ok(std::fs::metadata(destino).map(|m| m.len()).unwrap_or(0))
}

/// Páginas como imagen, para un EPUB de maquetación fija.
fn leer_fijo(
    pdfium: &Pdfium,
    pdf: &pdf::Fuente,
    encargo: &Encargo,
    progreso: &mut dyn FnMut(Evento),
    parar: &(dyn Fn() -> bool + Sync),
) -> Result<Leido, Error> {
    // Metadatos, marcadores y el poco texto que haya (para el idioma), sin imágenes
    let sin_imagenes = pdf::OpcionesImagen { incluir: false, lado_max: 0, calidad_jpeg: encargo.calidad_jpeg, portada: false };
    let doc = pdf::leer(pdfium, pdf, sin_imagenes, |_, _, _| {}, parar, None)?;
    // Lado mayor de cada página: un tercio más que el de las imágenes sueltas (cómics: que se lean los bocadillos)
    let lado = if encargo.lado_imagen == 0 { 2400 } else { encargo.lado_imagen * 4 / 3 };
    let paginas = pdf::renderizar_paginas(
        pdfium,
        pdf,
        lado,
        encargo.calidad_jpeg,
        |p, de| progreso(Evento::Pagina { pagina: p, de }),
        parar,
    )?;
    let muestra: String = doc.paginas.iter().flat_map(|p| p.lineas.iter()).take(150).map(|l| l.texto() + " ").collect();
    let idioma = encargo.idioma.or_else(|| idioma::detectar(&muestra)).unwrap_or(Idioma::Castellano);
    let (titulo, autor) = titulo_y_autor(&doc, &encargo.nombre);
    Ok(Leido::Fijo(fijo::LibroFijo {
        titulo,
        autor,
        idioma,
        identificador: encargo.identificador.clone(),
        paginas,
        marcadores: doc.marcadores,
    }))
}

/// Convierte una tanda en este mismo proceso: archivos y carpetas. Sigue aunque falle alguno.
pub fn convertir_lote(
    pdfium: &Pdfium,
    rutas: &[PathBuf],
    op: &Opciones,
    progreso: &mut dyn FnMut(Evento),
    cancelado: &AtomicBool,
) -> Vec<(PathBuf, Estado)> {
    convertir_lote_con(rutas, op, progreso, cancelado, &mut |ruta, encargo, progreso, parar| {
        leer_libro(pdfium, &pdf::Fuente::abrir(ruta)?.con_clave(encargo.clave.clone()), encargo, progreso, parar)
    })
}

/// Lo mismo, leyendo cada PDF con `leer`.
pub fn convertir_lote_con(
    rutas: &[PathBuf],
    op: &Opciones,
    progreso: &mut dyn FnMut(Evento),
    cancelado: &AtomicBool,
    leer: &mut Lector,
) -> Vec<(PathBuf, Estado)> {
    let archivos = expandir(rutas, op.subcarpetas);
    let total = archivos.len();
    let mut resultados = Vec::with_capacity(total);
    for (i, a) in archivos.into_iter().enumerate() {
        if cancelado.load(Ordering::Relaxed) {
            break;
        }
        progreso(Evento::Empieza { archivo: &a, indice: i + 1, total });
        let estado = convertir_con(&a, op, progreso, cancelado, leer);
        progreso(Evento::Termina { archivo: &a, estado: &estado });
        resultados.push((a, estado));
    }
    resultados
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codigos_de_idioma() {
        assert_eq!(Idioma::Castellano.codigo(), "es");
        assert_eq!(Idioma::Catalan.codigo(), "ca");
        assert_eq!(Idioma::Ingles.codigo(), "en");
    }

    #[test]
    fn mismo_nombre_otra_extension() {
        assert_eq!(ruta_epub(Path::new("/a/Mi libro.v2.pdf")), PathBuf::from("/a/Mi libro.v2.epub"));
        assert_eq!(ruta_epub(Path::new("L'origen.PDF")), PathBuf::from("L'origen.epub"));
    }

    #[test]
    fn detecta_los_tres_idiomas() {
        let es = "El hombre caminaba despacio por la calle mientras pensaba en todo lo que le había ocurrido aquella mañana tan extraña de invierno, sin saber muy bien qué hacer con su vida.";
        let ca = "L'home caminava a poc a poc pel carrer mentre pensava en tot el que li havia passat aquell matí tan estrany d'hivern, sense saber gaire bé què fer amb la seva vida.";
        let en = "The man walked slowly along the street while he thought about everything that had happened to him that strange winter morning, not knowing what to do with his life.";
        assert_eq!(idioma::detectar(es), Some(Idioma::Castellano));
        assert_eq!(idioma::detectar(ca), Some(Idioma::Catalan));
        assert_eq!(idioma::detectar(en), Some(Idioma::Ingles));
    }
}
