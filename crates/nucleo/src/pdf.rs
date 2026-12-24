//! Lectura del PDF con PDFium: líneas de texto con su estilo y posición, imágenes, marcadores y metadatos.
//!
//! Las coordenadas se pasan a «desde arriba» (y = 0 arriba de la página), que es como se lee.

use crate::Error;
use crate::libro::{Formato, Imagen, Pixeles};
use image::{DynamicImage, GenericImageView};
use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};

/// Trozo de una línea con el mismo estilo.
#[derive(Debug, Clone)]
pub struct Tramo {
    pub texto: String,
    pub tam: f32,
    pub negrita: bool,
    pub cursiva: bool,
}

#[derive(Debug, Clone)]
pub struct Linea {
    pub tramos: Vec<Tramo>,
    pub x0: f32,
    pub x1: f32,
    /// Línea base, medida desde arriba de la página.
    pub y: f32,
    /// Tamaño de letra más usado en la línea.
    pub tam: f32,
    /// Mayor hueco entre dos letras seguidas (en puntos): grande en las filas de una tabla.
    pub hueco_max: f32,
}

/// Una línea leída por el OCR, en píxeles de la imagen de la página.
#[derive(Debug, Clone)]
pub struct LineaOcr {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub texto: String,
    /// Confianza media de sus caracteres (0–1).
    pub confianza: f32,
    /// Grosor medio del trazo en píxeles (la negrita lo tiene mayor).
    pub grosor: f32,
}

/// Quien lee las páginas escaneadas (el OCR).
#[derive(Clone, Copy)]
pub struct LectorOcr<'a> {
    /// Lee una imagen; se llama desde varios hilos a la vez. Devuelve `Error::Ocr` si el OCR no está disponible.
    pub leer: &'a (dyn Fn(&image::RgbImage) -> Result<Vec<LineaOcr>, Error> + Sync),
    /// Páginas que se leen a la vez.
    pub hilos: usize,
    /// Leer todas las páginas, aunque tengan texto (si no, solo las escaneadas).
    pub todas: bool,
}

/// Lo que sale del OCR de una página: sus líneas, la confianza y la zona de la ilustración (si hay).
type PaginaOcr = (Vec<Linea>, f32, Option<[f32; 4]>);

/// Ancho en píxeles al que se renderiza una página para el OCR (1200 lee igual que 1600 y gasta menos).
const ANCHO_OCR: f32 = 1200.0;

impl Linea {
    pub fn texto(&self) -> String {
        self.tramos.iter().map(|t| t.texto.as_str()).collect()
    }
    pub fn toda_negrita(&self) -> bool {
        self.tramos.iter().filter(|t| !t.texto.trim().is_empty()).all(|t| t.negrita)
    }
}

#[derive(Debug, Clone)]
pub struct ImagenEnPagina {
    pub x: f32,
    /// Borde superior, desde arriba de la página.
    pub y: f32,
    pub alto: f32,
    pub ancho: f32,
    pub imagen: Imagen,
}

#[derive(Debug, Clone)]
pub struct Pagina {
    /// 1, 2, 3…
    pub numero: usize,
    pub ancho: f32,
    pub alto: f32,
    pub lineas: Vec<Linea>,
    pub imagenes: Vec<ImagenEnPagina>,
    /// Si el texto sale del OCR: la confianza media de la página.
    pub ocr: Option<f32>,
}

/// Zona de la página con dibujo vectorial (gráfico, esquema, tabla con bordes). Coordenadas desde arriba.
#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// Trazados que contiene (dibujo vectorial).
    pub trazados: usize,
    /// Si es una imagen: su resolución nativa en píxeles por punto (para renderizarla sin perder detalle).
    pub nativa: Option<f32>,
}

impl Region {
    fn ancho(&self) -> f32 {
        self.x1 - self.x0
    }
    fn alto(&self) -> f32 {
        self.y1 - self.y0
    }
    fn contiene(&self, x: f32, y: f32) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
    fn toca(&self, o: &Region, holgura: f32) -> bool {
        self.x0 - holgura <= o.x1 && o.x0 - holgura <= self.x1 && self.y0 - holgura <= o.y1 && o.y0 - holgura <= self.y1
    }
}

/// Agrupa los trazados vectoriales de la página en regiones (las que se tocan, juntas).
fn regiones_vectoriales(pagina: &PdfPage, ancho_pag: f32, alto_pag: f32) -> Vec<Region> {
    let mut cajas: Vec<Region> = Vec::new();
    let mut anadir = |objeto: &PdfPageObject| {
        if !matches!(objeto.object_type(), PdfPageObjectType::Path | PdfPageObjectType::Shading) {
            return;
        }
        // Trazados invisibles (sin trazo ni relleno, o en blanco sobre blanco): no dibujan nada
        if let Some(t) = objeto.as_path_object() {
            let casi_blanco = |c: PdfColor| c.alpha() < 10 || (c.red() > 245 && c.green() > 245 && c.blue() > 245);
            let traza = t.is_stroked().unwrap_or(true) && objeto.stroke_color().map(|c| !casi_blanco(c)).unwrap_or(true);
            let rellena = !matches!(t.fill_mode(), Ok(PdfPathFillMode::None))
                && objeto.fill_color().map(|c| !casi_blanco(c)).unwrap_or(true);
            if !traza && !rellena {
                return;
            }
        }
        let Ok(c) = objeto.bounds() else { return };
        let c = c.to_rect();
        let r = Region {
            x0: c.left().value,
            x1: c.right().value,
            y0: alto_pag - c.top().value,
            y1: alto_pag - c.bottom().value,
            trazados: 1,
            nativa: None,
        };
        // Fuera de la página no se ve: se recorta a la página
        let r = Region { x0: r.x0.max(0.0), y0: r.y0.max(0.0), x1: r.x1.min(ancho_pag), y1: r.y1.min(alto_pag), ..r };
        if r.x1 <= r.x0 || r.y1 <= r.y0 {
            return;
        }
        // Puntos sueltos y fondos de página enteros: fuera
        if (r.ancho() < 1.0 && r.alto() < 1.0) || (r.ancho() > ancho_pag * 0.9 && r.alto() > alto_pag * 0.9) {
            return;
        }
        cajas.push(r);
    };
    for objeto in pagina.objects().iter() {
        if let Some(forma) = objeto.as_x_object_form_object() {
            for o in forma.iter() {
                anadir(&o);
            }
        } else {
            anadir(&objeto);
        }
    }
    if cajas.len() < 6 {
        return Vec::new();
    }
    // Unir las que se tocan (con 3 pt de holgura) hasta que no cambie nada
    let mut regiones: Vec<Region> = Vec::new();
    for c in cajas {
        let mut actual = c;
        while let Some(i) = regiones.iter().position(|r| r.toca(&actual, 3.0)) {
            let r = regiones.swap_remove(i);
            actual = Region {
                x0: actual.x0.min(r.x0),
                y0: actual.y0.min(r.y0),
                x1: actual.x1.max(r.x1),
                y1: actual.y1.max(r.y1),
                trazados: actual.trazados + r.trazados,
                nativa: None,
            };
        }
        regiones.push(actual);
    }
    let area_pag = ancho_pag * alto_pag;
    regiones.retain(|r| {
        let area = r.ancho() * r.alto();
        r.trazados >= 6 && r.ancho() >= 40.0 && r.alto() >= 25.0 && area >= area_pag * 0.015
    });
    regiones.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    regiones
}

/// Renderiza las regiones de una página (imágenes y dibujos) como imágenes y quita de la página el texto que
/// queda dentro (ya sale en la imagen; pasa a ser el texto alternativo).
fn regiones_como_imagen(
    pagina_pdf: &PdfPage,
    pagina: &mut Pagina,
    regiones: &[Region],
    op: OpcionesImagen,
    siguiente_id: &mut usize,
) {
    // Fuera las regiones que en realidad son texto corrido con adornos (recuadros, puntos guía, subrayados):
    // tienen varias líneas de prosa, anchas y llenas. Las filas de una tabla son anchas pero con huecos.
    // Sobre una imagen, en cambio, la prosa se queda en el texto (revistas: texto sobre una foto) y solo los
    // rótulos sueltos pasan al texto alternativo. Las páginas enteras forzadas (trazados 0, sin resolución
    // nativa) se quedan siempre con todo. (región, quitar su texto del flujo)
    let regiones: Vec<(Region, bool)> = regiones
        .iter()
        .filter_map(|r| {
            let prosa = pagina
                .lineas
                .iter()
                .filter(|l| {
                    let ancho = l.x1 - l.x0;
                    let caracteres = l.texto().chars().count() as f32;
                    let lleno = caracteres / (ancho / (l.tam * 0.5)).max(1.0);
                    r.contiene((l.x0 + l.x1) / 2.0, l.y - l.tam * 0.3)
                        && ancho > r.ancho() * 0.6
                        && lleno > 0.75
                        && l.hueco_max < l.tam * 1.5
                })
                .count();
            if std::env::var_os("PDF_EPUB_DEPURAR").is_some() {
                eprintln!(
                    "pág. {} región ({:.0},{:.0})-({:.0},{:.0}) trazados {} líneas de prosa {}",
                    pagina.numero, r.x0, r.y0, r.x1, r.y1, r.trazados, prosa
                );
            }
            match (r.trazados, r.nativa) {
                (0, None) => Some((*r, true)),
                (0, Some(_)) => Some((*r, prosa < 4)),
                _ => (prosa < 4).then_some((*r, true)),
            }
        })
        .collect();
    if regiones.is_empty() {
        return;
    }
    // Escala: la que pide el lado máximo para la región mayor, sin pasar de la resolución nativa de las
    // imágenes (si solo hay imágenes) ni de 4×
    let lado = if op.lado_max == 0 { 2400.0 } else { op.lado_max as f32 };
    let mayor = regiones.iter().map(|(r, _)| r.ancho().max(r.alto())).fold(1.0, f32::max);
    let mut escala = lado / mayor;
    if regiones.iter().all(|(r, _)| r.nativa.is_some()) {
        let nativa = regiones.iter().filter_map(|(r, _)| r.nativa).fold(1.0, f32::max);
        escala = escala.min(nativa);
    }
    let escala = escala.clamp(1.0, 4.0);
    let Ok(mapa) = pagina_pdf.render_with_config(&PdfRenderConfig::new().scale_page_by_factor(escala)) else { return };
    let Ok(lienzo) = mapa.as_image() else { return };
    let (w, h) = lienzo.dimensions();
    for (r, quitar_texto) in &regiones {
        let margen = if r.nativa.is_some() { 0.0 } else { 4.0 };
        let px = |v: f32, max: u32| ((v * escala).round().max(0.0) as u32).min(max);
        let (x0, y0) = (px(r.x0 - margen, w), px(r.y0 - margen, h));
        let (x1, y1) = (px(r.x1 + margen, w), px(r.y1 + margen, h));
        if x1 <= x0 + 8 || y1 <= y0 + 8 {
            continue;
        }
        let mut recorte = lienzo.crop_imm(x0, y0, x1 - x0, y1 - y0);
        // Página entera: sin el margen en blanco de alrededor
        if r.trazados == 0 && r.nativa.is_none() {
            recorte = DynamicImage::ImageRgba8(sin_margen_blanco(recorte.to_rgba8()));
        }
        // Texto de dentro: fuera del flujo, al texto alternativo
        let mut alt = String::new();
        pagina.lineas.retain(|l| {
            let dentro = *quitar_texto && r.contiene((l.x0 + l.x1) / 2.0, l.y - l.tam * 0.3);
            if dentro && alt.chars().count() < 300 {
                if !alt.is_empty() {
                    alt.push(' ');
                }
                alt.push_str(&l.texto());
            }
            !dentro
        });
        let Some(mut imagen) = codificar(recorte, op, *siguiente_id, pagina.numero) else { continue };
        *siguiente_id += 1;
        imagen.alt = (!alt.is_empty()).then(|| alt.chars().take(300).collect());
        pagina.imagenes.push(ImagenEnPagina { x: r.x0, y: r.y0, alto: r.alto(), ancho: r.ancho(), imagen });
    }
    pagina.imagenes.sort_by(|a, b| a.y.total_cmp(&b.y));
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Marcador {
    pub titulo: String,
    /// 0 = primer nivel.
    pub nivel: u8,
    /// Índice de página (0, 1, 2…).
    pub pagina: usize,
}

#[derive(Debug)]
pub struct Documento {
    pub titulo: Option<String>,
    pub autor: Option<String>,
    pub paginas: Vec<Pagina>,
    pub marcadores: Vec<Marcador>,
    pub portada: Option<Imagen>,
}

/// Opciones de lectura que afectan a las imágenes.
#[derive(Debug, Clone, Copy)]
pub struct OpcionesImagen {
    pub incluir: bool,
    /// Lado mayor máximo en píxeles (0 = sin límite).
    pub lado_max: u32,
    pub calidad_jpeg: u8,
    pub portada: bool,
}

/// Carga PDFium buscando la biblioteca en este orden: la carpeta indicada, la variable `PDF_EPUB_PDFIUM` y la
/// carpeta del ejecutable (y su `lib/`). En Windows y Linux nunca se usa la del sistema: podría ser una versión
/// antigua, sin los arreglos de seguridad de la que lleva la app. En Android sí, porque allí «la del sistema» es la
/// que va dentro del APK (la carpeta de bibliotecas de la app).
pub fn cargar_pdfium(carpeta: Option<&Path>) -> Result<Pdfium, Error> {
    match buscar_pdfium(carpeta) {
        Ok(ruta) => enlazar_pdfium(&ruta),
        #[cfg(target_os = "android")]
        Err(_) => match Pdfium::bind_to_system_library() {
            Ok(b) => Ok(Pdfium::new(b)),
            // Ya cargada en este proceso (si la actividad se cierra y se vuelve a abrir sin que acabe el proceso):
            // solo se puede enlazar una vez, así que se reutiliza la que hay
            Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
            Err(_) => Err(Error::SinPdfium),
        },
        #[cfg(not(target_os = "android"))]
        Err(e) => Err(e),
    }
}

/// Dónde está la biblioteca PDFium, sin cargarla, en el orden de [`cargar_pdfium`].
pub fn buscar_pdfium(carpeta: Option<&Path>) -> Result<PathBuf, Error> {
    let mut candidatas: Vec<PathBuf> = Vec::new();
    if let Some(c) = carpeta {
        candidatas.push(c.to_path_buf());
    }
    if let Some(c) = std::env::var_os("PDF_EPUB_PDFIUM") {
        candidatas.push(PathBuf::from(c));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        candidatas.push(dir.join("lib"));
        candidatas.push(dir);
    }
    candidatas.iter().map(Pdfium::pdfium_platform_library_name_at_path).find(|r| r.is_file()).ok_or(Error::SinPdfium)
}

/// Carga la biblioteca PDFium de esa ruta (si ya está cargada en este proceso, usa esa).
pub fn enlazar_pdfium(ruta: &Path) -> Result<Pdfium, Error> {
    match Pdfium::bind_to_library(ruta) {
        Ok(b) => Ok(Pdfium::new(b)),
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
        Err(_) => Err(Error::SinPdfium),
    }
}

/// El PDF que se lee: un archivo abierto solo para leer, que puede venir de otro proceso (el aislado no puede abrir
/// archivos). PDFium lo lee por partes, cada vez que lo abre con su propia posición: se abre las veces que haga falta,
/// también a la vez, y un PDF enorme no se carga entero en la memoria.
#[derive(Clone)]
pub struct Fuente {
    archivo: std::sync::Arc<std::fs::File>,
    /// La contraseña para abrirlo, si la pide. Nunca se guarda ni se escribe en ningún sitio.
    clave: Option<String>,
}

impl Fuente {
    pub fn abrir(ruta: &Path) -> Result<Fuente, Error> {
        std::fs::File::open(ruta).map(Fuente::de_archivo).map_err(|e| Error::Lectura(e.to_string()))
    }

    pub fn de_archivo(archivo: std::fs::File) -> Fuente {
        Fuente { archivo: std::sync::Arc::new(archivo), clave: None }
    }

    pub fn con_clave(self, clave: Option<String>) -> Fuente {
        Fuente { clave, ..self }
    }

    fn lector(&self) -> Result<Lector, Error> {
        let largo = self.archivo.metadata().map_err(|e| Error::Lectura(e.to_string()))?.len();
        Ok(Lector { archivo: self.archivo.clone(), posicion: 0, largo })
    }

    /// Cuáles de estas marcas aparecen en los bytes del archivo. Lo lee entero, a trozos, una sola vez.
    pub fn marcas(&self, marcas: &[&[u8]]) -> Vec<bool> {
        use std::io::Read;
        let mut vistas = vec![false; marcas.len()];
        let Ok(mut lector) = self.lector() else { return vistas };
        let solape = marcas.iter().map(|m| m.len()).max().unwrap_or(0);
        let mut trozo = vec![0u8; (1 << 20) + solape];
        let mut guardado = 0;
        loop {
            let n = match lector.read(&mut trozo[guardado..]) {
                Ok(0) | Err(_) => return vistas,
                Ok(n) => n,
            };
            let visto = &trozo[..guardado + n];
            for (m, v) in marcas.iter().zip(vistas.iter_mut()) {
                *v = *v || visto.windows(m.len()).any(|x| x == *m);
            }
            if vistas.iter().all(|v| *v) {
                return vistas;
            }
            // Lo último, por si una marca queda partida entre dos trozos
            guardado = solape.min(visto.len());
            let largo = visto.len();
            trozo.copy_within(largo - guardado..largo, 0);
        }
    }
}

/// Lee la fuente desde su propia posición, sin mover la del archivo.
struct Lector {
    archivo: std::sync::Arc<std::fs::File>,
    posicion: u64,
    largo: u64,
}

impl std::io::Read for Lector {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        #[cfg(unix)]
        let n = std::os::unix::fs::FileExt::read_at(&*self.archivo, buf, self.posicion)?;
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(&*self.archivo, buf, self.posicion)?;
        self.posicion += n as u64;
        Ok(n)
    }
}

impl std::io::Seek for Lector {
    fn seek(&mut self, desde: std::io::SeekFrom) -> std::io::Result<u64> {
        let nueva = match desde {
            std::io::SeekFrom::Start(n) => Some(n),
            std::io::SeekFrom::End(n) => self.largo.checked_add_signed(n),
            std::io::SeekFrom::Current(n) => self.posicion.checked_add_signed(n),
        };
        self.posicion = nueva.ok_or(std::io::ErrorKind::InvalidInput)?;
        Ok(self.posicion)
    }
}

/// Abre el PDF con PDFium (un PDF con contraseña de apertura da `Error::Protegido`).
pub(crate) fn abrir<'a>(pdfium: &'a Pdfium, pdf: &Fuente) -> Result<PdfDocument<'a>, Error> {
    abrir_y_decir(pdfium, pdf).map(|(doc, _)| doc)
}

/// Abre el PDF y dice si ha hecho falta la contraseña. Primero sin ella: la contraseña solo se usa con los que la
/// piden (si se diera a uno que solo tiene restricciones, PDFium no lo abriría).
fn abrir_y_decir<'a>(pdfium: &'a Pdfium, pdf: &Fuente) -> Result<(PdfDocument<'a>, bool), Error> {
    let es_de_clave = |e: &PdfiumError| matches!(e, PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError));
    match pdfium.load_pdf_from_reader(pdf.lector()?, None) {
        Ok(doc) => Ok((doc, false)),
        Err(e) if es_de_clave(&e) => match pdf.clave.as_deref() {
            None => Err(Error::Protegido),
            Some(clave) => match pdfium.load_pdf_from_reader(pdf.lector()?, Some(clave)) {
                Ok(doc) => Ok((doc, true)),
                Err(e) if es_de_clave(&e) => Err(Error::ClaveIncorrecta),
                Err(e) => Err(Error::PdfDanado(format!("{e:?}"))),
            },
        },
        Err(e) => Err(Error::PdfDanado(format!("{e:?}"))),
    }
}

/// Cuántas páginas hay hasta la última que se puede abrir: un PDF estropeado puede decir que tiene muchas más.
fn total_paginas(doc: &PdfDocument) -> usize {
    (0..doc.pages().len()).rev().find(|i| doc.pages().get(*i).is_ok()).map_or(0, |i| i as usize + 1)
}

/// Todas las páginas hasta [`total_paginas`]; `None`, las que están rotas. No se usa el iterador de pdfium-render, que
/// termina en la primera que no se abre: se perderían todas las siguientes sin decir nada.
fn cada_pagina<'a, 'd>(doc: &'a PdfDocument<'d>) -> impl Iterator<Item = Option<PdfPage<'d>>> + use<'a, 'd> {
    (0..total_paginas(doc) as i32).map(move |i| doc.pages().get(i).ok())
}

/// De qué está hecha una página.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoPagina {
    ConTexto,
    /// Cubierta de imágenes y casi sin letras.
    Escaneada,
    Vacia,
}

/// Con menos letras que estas, una página cubierta de imágenes es un escaneo (aunque lleve un sello o un número).
const LETRAS_MINIMAS: usize = 20;

/// Cómo es cada página y una muestra de su texto para el idioma.
pub fn tipos_de_pagina(pdfium: &Pdfium, pdf: &Fuente) -> Result<Paginas, Error> {
    let (doc, con_clave) = abrir_y_decir(pdfium, pdf)?;
    let total = total_paginas(&doc);
    let mut tipos = Vec::with_capacity(total);
    let mut muestra = String::new();
    for (i, p) in cada_pagina(&doc).enumerate() {
        let Some(p) = p else {
            tipos.push(TipoPagina::Vacia);
            continue;
        };
        let texto = p.text().map(|t| t.all()).unwrap_or_default();
        let letras = texto.chars().filter(|c| c.is_alphanumeric()).count();
        let area = p.width().value * p.height().value;
        // Un escaneo puede venir cortado en tiras: se suman todas
        let imagenes: f32 = p
            .objects()
            .iter()
            .filter(|o| o.object_type() == PdfPageObjectType::Image)
            .filter_map(|o| o.bounds().ok())
            .map(|b| b.width().value * b.height().value)
            .sum();
        tipos.push(if letras < LETRAS_MINIMAS && imagenes > area * 0.5 {
            TipoPagina::Escaneada
        } else if letras > 0 {
            TipoPagina::ConTexto
        } else {
            TipoPagina::Vacia
        });
        // Para el idioma, como la conversión: desde un poco más allá del principio
        if i >= total / 10 && muestra.len() < 6000 {
            muestra.push_str(&texto);
            muestra.push(' ');
        }
    }
    Ok(Paginas { tipos, muestra, firmado: !doc.signatures().is_empty(), adjuntos: !doc.attachments().is_empty(), con_clave })
}

/// Lo que dice `tipos_de_pagina`.
pub struct Paginas {
    pub tipos: Vec<TipoPagina>,
    /// Texto para detectar el idioma.
    pub muestra: String,
    pub firmado: bool,
    pub adjuntos: bool,
    /// Se ha abierto con la contraseña.
    pub con_clave: bool,
}

/// Número de páginas del PDF (para el límite de páginas, antes de leerlo).
pub fn contar_paginas(pdfium: &Pdfium, pdf: &Fuente) -> Result<usize, Error> {
    Ok(total_paginas(&abrir(pdfium, pdf)?))
}

pub fn leer(
    pdfium: &Pdfium,
    pdf: &Fuente,
    img: OpcionesImagen,
    mut progreso: impl FnMut(usize, usize, bool),
    cancelado: &(dyn Fn() -> bool + Sync),
    ocr: Option<LectorOcr>,
) -> Result<Documento, Error> {
    let doc = abrir(pdfium, pdf)?;

    let meta = doc.metadata();
    let valor = |t| meta.get(t).map(|v| v.value().trim().to_string()).filter(|v| !v.is_empty());
    let titulo = valor(PdfDocumentMetadataTagType::Title);
    let autor = valor(PdfDocumentMetadataTagType::Author);

    let paginas_pdf = doc.pages();
    let total = total_paginas(&doc);
    if total == 0 {
        return Err(Error::PdfDanado("no se puede abrir ninguna página".into()));
    }
    // En un PDF roto, un marcador puede apuntar a una página que no se puede abrir
    let marcadores: Vec<Marcador> = leer_marcadores(&doc).into_iter().filter(|m| m.pagina < total).collect();
    let mut paginas: Vec<Pagina> = Vec::with_capacity(total);
    let mut siguiente_id = 1;
    let mut regiones: Vec<Vec<Region>> = Vec::with_capacity(total);
    // Primero, el OCR de las páginas escaneadas, varias a la vez (es lo lento); el progreso es el suyo
    let mut del_ocr = match ocr {
        Some(lector) => ocr_en_paralelo(&doc, lector, &mut progreso, cancelado)?,
        None => Vec::new(),
    };
    let hubo_ocr = del_ocr.iter().any(Option::is_some);
    for (i, pagina) in cada_pagina(&doc).enumerate() {
        if cancelado() {
            return Err(Error::Cancelado);
        }
        if !hubo_ocr {
            progreso(i + 1, total, false);
        }
        // Una página rota queda en blanco, y las demás conservan su número
        let Some(pagina) = pagina else {
            let (ancho, alto) = paginas.last().map_or((420.0, 595.0), |p| (p.ancho, p.alto));
            regiones.push(Vec::new());
            paginas.push(Pagina { numero: i + 1, ancho, alto, lineas: Vec::new(), imagenes: Vec::new(), ocr: None });
            continue;
        };
        let ancho = pagina.width().value;
        let alto = pagina.height().value;
        let mut lineas = leer_lineas(&pagina, alto)?;
        // Página escaneada (casi sin texto y cubierta por una imagen): su texto, del OCR
        let mut confianza_ocr = None;
        let mut figura_ocr: Option<[f32; 4]> = None;
        if let Some(resultado) = del_ocr.get_mut(i).and_then(Option::take) {
            match resultado {
                // Texto de verdad: bastante prosa (líneas largas), o poco texto pero sin nada más en la página (el
                // final de un capítulo). Una lámina, una foto o un mapa con etiquetas se queda como imagen.
                Ok((l, c, figura)) if c >= 0.75 && (letras_de_prosa(&l, ancho) >= 150 || (letras(&l) >= 20 && figura.is_none())) => {
                    if std::env::var_os("PDF_EPUB_DEPURAR").is_some() {
                        eprintln!("pág. {}: OCR, confianza {c:.2}, {} letras, figura {figura:?}", i + 1, letras(&l));
                    }
                    lineas = l;
                    confianza_ocr = Some(c);
                    figura_ocr = figura;
                }
                Ok(_) => {}
                // Sin OCR disponible: la página se queda como imagen
                Err(Error::Ocr(_)) => {}
                Err(e) => return Err(e),
            }
        }
        regiones.push(if confianza_ocr.is_some() {
            // El escaneo ya es el texto; no se repite como imagen, salvo la ilustración que haya
            let nativa = regiones_imagen(&pagina, ancho, alto).iter().filter_map(|r| r.nativa).fold(None, |m: Option<f32>, n| Some(m.map_or(n, |m| m.max(n))));
            figura_ocr
                .filter(|_| img.incluir)
                .map(|[x0, y0, x1, y1]| vec![Region { x0, y0, x1, y1, trazados: 0, nativa }])
                .unwrap_or_default()
        } else if img.incluir || (img.portada && i == 0) {
            let mut rs = regiones_imagen(&pagina, ancho, alto);
            // Un dibujo que cae dentro de una imagen ya sale en ella (y al revés)
            let vectoriales = regiones_vectoriales(&pagina, ancho, alto);
            let centro = |r: &Region| ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0);
            let vectoriales: Vec<Region> = vectoriales
                .into_iter()
                .filter(|v| !rs.iter().any(|r| { let (x, y) = centro(v); r.contiene(x, y) }))
                .collect();
            rs.retain(|r| !vectoriales.iter().any(|v| v.x0 <= r.x0 && v.y0 <= r.y0 && v.x1 >= r.x1 && v.y1 >= r.y1));
            rs.extend(vectoriales);
            rs.sort_by(|a, b| a.y0.total_cmp(&b.y0));
            rs
        } else {
            Vec::new()
        });
        paginas.push(Pagina { numero: i + 1, ancho, alto, lineas, imagenes: Vec::new(), ocr: confianza_ocr });
    }

    // Portada: la imagen grande de la primera página (sin repetirla luego en el texto) o la página entera
    let mut portada = None;
    if img.portada
        && let Ok(p) = paginas_pdf.get(0)
    {
        let area = paginas[0].ancho * paginas[0].alto;
        let grande = regiones[0]
            .iter()
            .enumerate()
            .filter(|(_, r)| r.nativa.is_some() && r.ancho() * r.alto() >= area * 0.2)
            .max_by(|a, b| (a.1.ancho() * a.1.alto()).total_cmp(&(b.1.ancho() * b.1.alto())))
            .map(|(k, r)| (k, *r));
        portada = match grande {
            Some((k, r)) => {
                regiones[0].remove(k);
                renderizar_zona(&p, r, 1600, img.calidad_jpeg.max(80))
            }
            None => {
                let entera = Region { x0: 0.0, y0: 0.0, x1: paginas[0].ancho, y1: paginas[0].alto, trazados: 0, nativa: None };
                // Página de portada compuesta (imagen pequeña y título): toda ella es la portada, no se repite
                let caracteres: usize = paginas[0].lineas.iter().map(|l| l.texto().chars().count()).sum();
                if caracteres < 200 && !regiones[0].is_empty() {
                    regiones[0].clear();
                    paginas[0].lineas.clear();
                }
                renderizar_zona(&p, entera, 1600, img.calidad_jpeg.max(80))
            }
        };
    }
    if !img.incluir {
        regiones.iter_mut().for_each(Vec::clear);
    }

    // Imágenes y dibujos, salvo los que se repiten en muchas páginas (marcos, logotipos, adornos)
    let firma = |r: &Region| ((r.x0 / 8.0) as i32, (r.y0 / 8.0) as i32, (r.x1 / 8.0) as i32, (r.y1 / 8.0) as i32);
    let mut veces: std::collections::HashMap<(i32, i32, i32, i32), usize> = std::collections::HashMap::new();
    for rs in &regiones {
        for r in rs {
            *veces.entry(firma(r)).or_default() += 1;
        }
    }
    let repetida = (total / 5).max(3);
    for (i, rs) in regiones.iter().enumerate() {
        let mut rs: Vec<Region> = rs.iter().filter(|r| veces[&firma(r)] < repetida).copied().collect();
        // Región casi de página entera: si la página apenas tiene texto, es un dibujo o una imagen a toda
        // página y va la página entera como imagen; si tiene texto, es un fondo o un marco y no cuenta
        let pag = &paginas[i];
        let area_pag = pag.ancho * pag.alto;
        if rs.iter().any(|r| r.ancho() * r.alto() > area_pag * 0.75) {
            let caracteres: usize = pag.lineas.iter().map(|l| l.texto().chars().count()).sum();
            if caracteres < 300 {
                let nativa = rs.iter().filter_map(|r| r.nativa).reduce(f32::max);
                rs = vec![Region { x0: 0.0, y0: 0.0, x1: pag.ancho, y1: pag.alto, trazados: 0, nativa }];
            } else {
                rs.retain(|r| r.ancho() * r.alto() <= area_pag * 0.75);
            }
        }
        // Texto girado o disperso (rótulos en vertical de una figura): casi todas las líneas son letras sueltas
        // y como texto no se puede leer. La página entera va como imagen
        if img.incluir {
            let lineas = &paginas[i].lineas;
            let sueltas = lineas.iter().filter(|l| l.texto().chars().filter(|c| !c.is_whitespace()).count() <= 2).count();
            if lineas.len() >= 30 && sueltas * 10 >= lineas.len() * 6 {
                rs = vec![Region { x0: 0.0, y0: 0.0, x1: pag.ancho, y1: pag.alto, trazados: 0, nativa: None }];
            }
        }
        if rs.is_empty() {
            continue;
        }
        if cancelado() {
            return Err(Error::Cancelado);
        }
        if let Ok(p) = paginas_pdf.get(i as i32) {
            regiones_como_imagen(&p, &mut paginas[i], &rs, img, &mut siguiente_id);
        }
    }

    romanos_del_ocr(&mut paginas);
    igualar_tamanos_ocr(&mut paginas);
    Ok(Documento { titulo, autor, paginas, marcadores, portada })
}

fn leer_marcadores(doc: &PdfDocument) -> Vec<Marcador> {
    let mut v = Vec::new();
    for m in doc.bookmarks().iter() {
        let Some(titulo) = m.title().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) else {
            continue;
        };
        let pagina = m
            .destination()
            .and_then(|d| d.page_index().ok())
            .or_else(|| {
                let accion = m.action()?;
                let local = accion.as_local_destination_action()?;
                local.destination().ok()?.page_index().ok()
            });
        let Some(pagina) = pagina else { continue };
        let mut nivel = 0u8;
        let mut p = m.parent();
        while let Some(padre) = p {
            nivel = nivel.saturating_add(1);
            p = padre.parent();
        }
        v.push(Marcador { titulo, nivel, pagina: pagina as usize });
    }
    v
}

fn es_negrita(c: &PdfPageTextChar) -> bool {
    if c.font_is_bold_reenforced() {
        return true;
    }
    if let Some(w) = c.font_weight() {
        if matches!(
            w,
            PdfFontWeight::Weight600 | PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900
        ) {
            return true;
        }
        if let PdfFontWeight::Custom(n) = w
            && n >= 600
        {
            return true;
        }
    }
    let n = c.font_name().to_lowercase();
    n.contains("bold") || n.contains("black") || n.contains("heavy") || n.contains("semibold") || n.contains("demi")
}

fn es_cursiva(c: &PdfPageTextChar) -> bool {
    if c.font_is_italic() {
        return true;
    }
    let n = c.font_name().to_lowercase();
    n.contains("italic") || n.contains("oblique") || n.contains("kursiv")
}

/// Agrupa los caracteres de la página en líneas, y cada línea en tramos del mismo estilo.
fn leer_lineas(pagina: &PdfPage, alto: f32) -> Result<Vec<Linea>, Error> {
    let texto = pagina.text().map_err(|e| Error::PdfDanado(format!("{e:?}")))?;
    let mut lineas: Vec<Linea> = Vec::new();
    let mut actual: Option<Linea> = None;
    let mut tamanos: Vec<f32> = Vec::new();

    let cerrar = |actual: &mut Option<Linea>, tamanos: &mut Vec<f32>, lineas: &mut Vec<Linea>| {
        if let Some(mut l) = actual.take()
            && l.tramos.iter().any(|t| !t.texto.trim().is_empty()) {
                tamanos.sort_by(f32::total_cmp);
                l.tam = tamanos.get(tamanos.len() / 2).copied().unwrap_or(l.tam);
                // Sin espacios sobrantes al principio y al final
                if let Some(t) = l.tramos.first_mut() {
                    t.texto = t.texto.trim_start().to_string();
                }
                if let Some(t) = l.tramos.last_mut() {
                    t.texto = t.texto.trim_end().to_string();
                }
                l.tramos.retain(|t| !t.texto.is_empty());
                lineas.push(l);
            }
        tamanos.clear();
    };

    for c in texto.chars().iter() {
        let Some(ch) = c.unicode_char() else { continue };
        if ch == '\r' || ch == '\n' {
            cerrar(&mut actual, &mut tamanos, &mut lineas);
            continue;
        }
        // Guion de corte de PDFium (fin de línea): se marca como guion normal
        let ch = match ch {
            '\u{2}' | '\u{AD}' => '-',
            '\u{0}'..='\u{1F}' => continue,
            '\u{FFFE}' | '\u{FFFF}' => continue,
            c => c,
        };
        let tam = c.scaled_font_size().value;
        let (x, y) = match c.origin() {
            Ok((x, y)) => (x.value, alto - y.value),
            Err(_) => continue,
        };
        let ancho_c = c.loose_bounds().map(|r| r.width().value).unwrap_or(tam * 0.5);

        // Salto de línea implícito: la línea base cambia mucho o el texto vuelve muy atrás
        if let Some(l) = &actual
            && !ch.is_whitespace()
            && ((y - l.y).abs() > l.tam.max(tam) * 0.6 || x < l.x1 - l.tam.max(tam) * 4.0)
        {
            cerrar(&mut actual, &mut tamanos, &mut lineas);
        }

        let negrita = !ch.is_whitespace() && es_negrita(&c);
        let cursiva = !ch.is_whitespace() && es_cursiva(&c);
        let l = actual.get_or_insert_with(|| Linea { tramos: Vec::new(), x0: x, x1: x, y, tam, hueco_max: 0.0 });
        if ch.is_whitespace() {
            // Los espacios heredan el estilo del tramo anterior
            if let Some(t) = l.tramos.last_mut()
                && !t.texto.ends_with(' ')
            {
                t.texto.push(' ');
            }
            continue;
        }
        tamanos.push(tam);
        l.x0 = l.x0.min(x);
        if !l.tramos.is_empty() {
            l.hueco_max = l.hueco_max.max(x - l.x1);
        }
        l.x1 = l.x1.max(x + ancho_c);
        match l.tramos.last_mut() {
            Some(t) if t.negrita == negrita && t.cursiva == cursiva && (t.tam - tam).abs() < 0.6 => t.texto.push(ch),
            _ => l.tramos.push(Tramo { texto: ch.to_string(), tam, negrita, cursiva }),
        }
    }
    cerrar(&mut actual, &mut tamanos, &mut lineas);
    Ok(lineas)
}

/// Zonas de las imágenes de la página. No se extraen en bruto: se renderiza su zona de la página, que
/// respeta volteos, giros, máscaras y transparencias (y no toca el documento, al contrario que
/// `get_processed_image`, que reescribe la matriz de la imagen y estropea los renders posteriores).
fn regiones_imagen(pagina: &PdfPage, ancho_pag: f32, alto_pag: f32) -> Vec<Region> {
    let mut v = Vec::new();
    for objeto in pagina.objects().iter() {
        let Some(img) = objeto.as_image_object() else { continue };
        let Ok(caja) = objeto.bounds() else { continue };
        let caja = caja.to_rect();
        // Dentro de la página (las imágenes a sangre se salen)
        let r = Region {
            x0: caja.left().value.max(0.0),
            x1: caja.right().value.min(ancho_pag),
            y0: (alto_pag - caja.top().value).max(0.0),
            y1: (alto_pag - caja.bottom().value).min(alto_pag),
            trazados: 0,
            nativa: None,
        };
        // Adornos y viñetas diminutas: fuera
        if r.ancho() < 30.0 || r.alto() < 30.0 {
            continue;
        }
        let (pw, ph) = (img.width().unwrap_or(0) as f32, img.height().unwrap_or(0) as f32);
        if pw < 8.0 || ph < 8.0 {
            continue;
        }
        let lado_pt = (caja.width().value.max(caja.height().value)).max(1.0);
        v.push(Region { nativa: Some(pw.max(ph) / lado_pt), ..r });
    }
    // Imágenes que se tocan o se solapan (teselas de una imagen partida, marco y foto): una sola
    let mut unidas: Vec<Region> = Vec::new();
    for r in v {
        let mut actual = r;
        while let Some(i) = unidas.iter().position(|u| u.toca(&actual, 2.0)) {
            let u = unidas.swap_remove(i);
            actual = Region {
                x0: actual.x0.min(u.x0),
                y0: actual.y0.min(u.y0),
                x1: actual.x1.max(u.x1),
                y1: actual.y1.max(u.y1),
                trazados: 0,
                nativa: match (actual.nativa, u.nativa) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                },
            };
        }
        unidas.push(actual);
    }
    unidas
}

/// Reescala y codifica: JPEG si es una foto opaca; PNG si tiene transparencia o pocos colores.
fn codificar(img: DynamicImage, op: OpcionesImagen, id: usize, pagina: usize) -> Option<Imagen> {
    let (w, h) = img.dimensions();
    if w < 8 || h < 8 {
        return None;
    }
    let img = if op.lado_max > 0 && w.max(h) > op.lado_max {
        img.resize(op.lado_max, op.lado_max, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let transparente = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 250);
    let formato = if transparente || es_dibujo(&img) { Formato::Png } else { Formato::Jpg };
    guardar(img, formato, op.calidad_jpeg, id, pagina, false)
}

/// Lo que hace el proceso aislado con cada imagen: sacarla sin codificar en cuanto se tiene.
type Salida = Box<dyn FnMut(Pixeles, Vec<u8>) + Send>;
static SALIDA: std::sync::Mutex<Option<Salida>> = std::sync::Mutex::new(None);

/// En el proceso aislado: a partir de aquí, cada imagen sale por `salida` sin codificar, en cuanto se tiene, y en el
/// libro queda sin datos (ocupa mucho menos; la app la codifica al recibirla).
pub fn sacar_imagenes(salida: Salida) {
    if let Ok(mut s) = SALIDA.lock() {
        *s = Some(salida);
    }
}

/// La imagen, codificada en `formato` o, en el proceso aislado, enviada sin codificar.
fn guardar(img: DynamicImage, formato: Formato, calidad: u8, id: usize, pagina: usize, portada: bool) -> Option<Imagen> {
    let (ancho, alto) = img.dimensions();
    let (canales, bytes) = match (formato, img) {
        (Formato::Jpg, img) => (3, img.into_rgb8().into_raw()),
        (Formato::Png, DynamicImage::ImageLuma8(i)) => (1, i.into_raw()),
        (Formato::Png, DynamicImage::ImageLumaA8(i)) => (2, i.into_raw()),
        (Formato::Png, DynamicImage::ImageRgb8(i)) => (3, i.into_raw()),
        (Formato::Png, img) => (4, img.into_rgba8().into_raw()),
    };
    let pixeles = Pixeles { id, portada, ancho, alto, canales, formato, calidad };
    let datos = match SALIDA.lock().ok()?.as_mut() {
        Some(salida) => {
            salida(pixeles, bytes);
            Vec::new()
        }
        None => pixeles.codificar(&bytes)?,
    };
    Some(Imagen { id, datos, extension: formato, ancho, alto, pagina, alt: None })
}

/// Pocos colores distintos en una muestra: dibujo, esquema o texto (mejor PNG que JPEG).
fn es_dibujo(img: &DynamicImage) -> bool {
    let rgb = img.to_rgb8();
    let mut colores = std::collections::HashSet::new();
    for (i, p) in rgb.pixels().enumerate() {
        if i % 7 == 0 {
            colores.insert(p.0);
            if colores.len() > 64 {
                return false;
            }
        }
    }
    true
}

/// Quita el margen casi blanco de alrededor de una imagen (deja un poco de aire).
fn sin_margen_blanco(img: image::RgbaImage) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let tinta = |x: u32, y: u32| {
        let p = img.get_pixel(x, y);
        p[3] > 20 && (p[0] < 235 || p[1] < 235 || p[2] < 235)
    };
    let fila = |y: u32| (0..w).step_by(2).any(|x| tinta(x, y));
    let columna = |x: u32| (0..h).step_by(2).any(|y| tinta(x, y));
    let (Some(y0), Some(y1)) = ((0..h).find(|&y| fila(y)), (0..h).rev().find(|&y| fila(y))) else { return img };
    let (Some(x0), Some(x1)) = ((0..w).find(|&x| columna(x)), (0..w).rev().find(|&x| columna(x))) else { return img };
    let aire = (w.max(h) / 60).max(4);
    let (x0, y0) = (x0.saturating_sub(aire), y0.saturating_sub(aire));
    let (x1, y1) = ((x1 + aire).min(w - 1), (y1 + aire).min(h - 1));
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return img;
    }
    image::imageops::crop_imm(&img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
}

/// OCR de las páginas escaneadas del documento. PDFium no admite hilos: este hilo renderiza las páginas y otros
/// las leen (`lector.hilos` a la vez). Cada posición es el resultado de esa página, o `None` si no es escaneada.
fn ocr_en_paralelo(
    doc: &PdfDocument,
    lector: LectorOcr,
    progreso: &mut impl FnMut(usize, usize, bool),
    cancelado: &(dyn Fn() -> bool + Sync),
) -> Result<Vec<Option<Result<PaginaOcr, Error>>>, Error> {
    use std::sync::{Mutex, mpsc};
    let total = total_paginas(doc);
    let resultados: Mutex<Vec<Option<Result<PaginaOcr, Error>>>> = Mutex::new((0..total).map(|_| None).collect());
    let (envio, recibo) = mpsc::sync_channel::<(usize, image::RgbImage, f32)>(lector.hilos * 2);
    let recibo = Mutex::new(recibo);
    std::thread::scope(|hilos| {
        let envio = envio; // se suelta al salir, aunque sea por un error: así terminan los hilos
        for _ in 0..lector.hilos.max(1) {
            hilos.spawn(|| {
                // La cola se bloquea solo para sacar la página, no mientras se lee
                let siguiente = || recibo.lock().ok()?.recv().ok();
                while let Some((i, img, ancho)) = siguiente() {
                    if cancelado() {
                        continue; // vacía la cola sin leer
                    }
                    let r = (lector.leer)(&img).map(|leidas| procesar_ocr(&img, leidas, ancho));
                    if let Ok(mut v) = resultados.lock() {
                        v[i] = Some(r);
                    }
                }
            });
        }
        for (i, pagina) in cada_pagina(doc).enumerate() {
            if cancelado() {
                return Err(Error::Cancelado);
            }
            progreso(i + 1, total, true);
            let Some(pagina) = pagina else { continue };
            let (ancho, alto) = (pagina.width().value, pagina.height().value);
            if !lector.todas && !es_escaneada(&pagina, ancho, alto) {
                continue;
            }
            let img = imagen_para_ocr(&pagina)?;
            if envio.send((i, img, ancho)).is_err() {
                break;
            }
        }
        Ok(())
    })?;
    if cancelado() {
        return Err(Error::Cancelado);
    }
    resultados.into_inner().map_err(|_| Error::Ocr("OCR interrumpido".into()))
}

/// ¿Página escaneada? Casi sin texto (menos de 20 letras) y con una imagen que cubre al menos el 40 %.
fn es_escaneada(pagina: &PdfPage, ancho: f32, alto: f32) -> bool {
    // Primero lo rápido: alguna imagen grande (sin mirar su recorte ni su matriz); luego, el texto
    let imagen_grande = pagina.objects().iter().any(|o| {
        o.object_type() == PdfPageObjectType::Image
            && o.bounds().is_ok_and(|b| b.width().value * b.height().value >= ancho * alto * 0.4)
    });
    imagen_grande
        && pagina.text().map(|t| t.all().chars().filter(|c| c.is_alphanumeric()).count()).unwrap_or(0) < 20
        && regiones_imagen(pagina, ancho, alto).iter().any(|r| r.ancho() * r.alto() >= ancho * alto * 0.4)
}

fn letras(lineas: &[Linea]) -> usize {
    lineas.iter().map(|l| l.texto().chars().filter(|c| c.is_alphanumeric()).count()).sum()
}

/// Letras en líneas largas (25 caracteres o más, y un tercio del ancho de la página): las de la prosa, no las de
/// las etiquetas o la leyenda de un mapa o un dibujo.
fn letras_de_prosa(lineas: &[Linea], ancho: f32) -> usize {
    lineas
        .iter()
        .filter(|l| l.x1 - l.x0 >= ancho / 3.0)
        .map(|l| l.texto())
        .filter(|t| t.chars().count() >= 25)
        .map(|t| t.chars().filter(|c| c.is_alphanumeric()).count())
        .sum()
}

/// Pasa una página por el OCR: sus líneas (en puntos, como las del PDF) y la confianza media.
/// La página como imagen para el OCR.
fn imagen_para_ocr(pagina: &PdfPage) -> Result<image::RgbImage, Error> {
    // Apaisada (dos páginas escaneadas juntas): más ancho, para que la letra quede del mismo tamaño
    let px = if pagina.width().value > pagina.height().value { ANCHO_OCR * 1.6 } else { ANCHO_OCR };
    let mapa = pagina
        .render_with_config(&PdfRenderConfig::new().set_target_width(px as i32))
        .map_err(|e| Error::PdfDanado(format!("{e:?}")))?;
    Ok(mapa.as_image().map_err(|e| Error::PdfDanado(format!("{e:?}")))?.to_rgb8())
}

/// Del OCR de la imagen de una página (de `ancho` puntos) a sus líneas en puntos, como las del PDF. También da la
/// confianza media y la zona (en puntos) de la ilustración que haya fuera del texto.
fn procesar_ocr(img: &image::RgbImage, mut leidas: Vec<LineaOcr>, ancho: f32) -> PaginaOcr {
    let escala = ancho / img.width() as f32; // puntos por píxel
    // Lo que el OCR lee con poca seguridad no es texto (los cromosomas de un cariotipo se leen «1111»): por
    // debajo de 0,8 cuenta como dibujo al buscar la ilustración, y por debajo de 0,6 se descarta (salvo los números
    // cortos, como el «II» de un capítulo, que se leen con poca seguridad y se arreglan luego con `romanos_del_ocr`)
    let seguras: Vec<LineaOcr> = leidas.iter().filter(|l| l.confianza >= 0.8).cloned().collect();
    let figura = figura_fuera_del_texto(img, &seguras).map(|z| z.map(|v| v * escala));
    leidas.retain(|l| {
        l.confianza >= 0.6 || (l.texto.chars().count() <= 4 && l.texto.chars().all(|c| "1Il|IVXLC".contains(c) || c.is_ascii_digit()))
    });
    let confianza = leidas.iter().map(|l| l.confianza * l.texto.chars().count() as f32).sum::<f32>()
        / leidas.iter().map(|l| l.texto.chars().count() as f32).sum::<f32>().max(1.0);
    // Negrita: trazo claramente más grueso que el del texto de la página (en proporción a la altura de la línea)
    let mut grosores: Vec<f32> =
        leidas.iter().filter(|l| l.texto.chars().count() > 20).map(|l| l.grosor / (l.y1 - l.y0).max(1.0)).collect();
    grosores.sort_by(f32::total_cmp);
    let grosor_texto = grosores.get(grosores.len() / 2).copied();
    let lineas = leidas
        .into_iter()
        .map(|l| {
            // La caja del detector abarca de las ascendentes a las descendentes, con algo de margen: su alto es más o
            // menos el tamaño de la letra, y la línea base está a un cuarto del borde inferior
            let propio = l.y1 - l.y0;
            let alto = propio * escala;
            let tam = (alto * FACTOR_TAM_OCR).max(1.0);
            // El texto normal llega a 1,2 veces la mediana; la negrita, de 1,27 en adelante
            let negrita = grosor_texto.is_some_and(|g| l.grosor / propio.max(1.0) > g * 1.25);
            Linea {
                tramos: vec![Tramo { texto: separar_numero(l.texto), tam, negrita, cursiva: false }],
                x0: l.x0 * escala,
                x1: l.x1 * escala,
                y: l.y1 * escala - alto * 0.25,
                tam,
                hueco_max: 0.0,
            }
        })
        .collect();
    (lineas, confianza, figura)
}

/// Números de capítulo romanos leídos por el OCR: con letra de remates, `I` y `1` (o `l`, `|`) son casi iguales.
/// Si los números sueltos de las páginas con OCR son sobre todo romanos (`III`, `IV`…), las líneas hechas solo de
/// esos trazos (`1`, `I1`, `l1`) son `I`, `II`, `III`.
fn romanos_del_ocr(paginas: &mut [Pagina]) {
    let sueltos = || {
        paginas.iter().filter(|p| p.ocr.is_some()).flat_map(|p| p.lineas.iter()).map(|l| l.texto()).filter(|t| t.chars().count() <= 6)
    };
    let romanos = sueltos().filter(|t| t.chars().all(|c| "IVXLC".contains(c)) && t.chars().any(|c| "VXLC".contains(c)) || t == "III").count();
    let arabigos = sueltos().filter(|t| t.chars().all(|c| c.is_ascii_digit()) && t.chars().any(|c| c != '1')).count();
    if romanos < 2 || romanos <= arabigos {
        return;
    }
    for l in paginas.iter_mut().filter(|p| p.ocr.is_some()).flat_map(|p| p.lineas.iter_mut()) {
        let t = l.texto();
        let n = t.chars().count();
        if (1..=3).contains(&n) && t.chars().all(|c| "1Il|".contains(c)) && t != "I".repeat(n) {
            l.tramos = vec![Tramo { texto: "I".repeat(n), ..l.tramos[0].clone() }];
        }
    }
}

/// Ilustración de una página escaneada: la tinta que queda fuera de las líneas de texto (sin contar los bordes,
/// donde los escaneos tienen sombras). Si es más del 0,5 % de la página, su zona en píxeles (sin los puntos
/// sueltos de los extremos: del percentil 1 al 99).
fn figura_fuera_del_texto(img: &image::RgbImage, lineas: &[LineaOcr]) -> Option<[f32; 4]> {
    let (w, h) = img.dimensions();
    let (bx, by) = (w / 30, h / 30);
    let mut texto = vec![false; (w * h) as usize];
    for l in lineas {
        let m = ((l.y1 - l.y0) * 0.3) as u32;
        let (x0, y0) = ((l.x0 as u32).saturating_sub(m), (l.y0 as u32).saturating_sub(m));
        let (x1, y1) = ((l.x1 as u32 + m).min(w), (l.y1 as u32 + m).min(h));
        for y in y0..y1 {
            texto[(y * w + x0) as usize..(y * w + x1) as usize].fill(true);
        }
    }
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for y in by..h - by {
        for x in bx..w - bx {
            let p = img.get_pixel(x, y);
            let luz = (p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10;
            if luz < 110 && !texto[(y * w + x) as usize] {
                xs.push(x);
                ys.push(y);
            }
        }
    }
    if (xs.len() as f32) < (w * h) as f32 * 0.005 {
        return None;
    }
    xs.sort_unstable();
    ys.sort_unstable();
    let pct = |v: &[u32], p: f32| v[((v.len() - 1) as f32 * p) as usize] as f32;
    Some([pct(&xs, 0.01), pct(&ys, 0.01), pct(&xs, 0.99) + 1.0, pct(&ys, 0.99) + 1.0])
}

/// El OCR a veces se come el espacio entre la palabra y el número de un encabezado: `CAPÍTOL1` → `CAPÍTOL 1`.
fn separar_numero(t: String) -> String {
    let letras = t.chars().take_while(|c| c.is_alphabetic()).count();
    let resto: String = t.chars().skip(letras).collect();
    if letras >= 4 && !resto.is_empty() && resto.chars().all(|c| c.is_ascii_digit()) {
        format!("{} {resto}", t.chars().take(letras).collect::<String>())
    } else {
        t
    }
}

/// El alto de la caja del OCR cambia con las letras de cada línea (con o sin `l`, `g`, acentos en mayúsculas…):
/// las líneas cerca del tamaño mediano del documento son del tamaño del texto, para que no parezca que la letra
/// cambia a cada línea (y eso abra párrafos o haga títulos). Los títulos de verdad más grandes se quedan.
fn igualar_tamanos_ocr(paginas: &mut [Pagina]) {
    let mut tams: Vec<f32> = paginas
        .iter()
        .filter(|p| p.ocr.is_some())
        .flat_map(|p| p.lineas.iter())
        .filter(|l| l.texto().chars().count() > 20)
        .map(|l| l.tam)
        .collect();
    if tams.is_empty() {
        return;
    }
    tams.sort_by(f32::total_cmp);
    let m = tams[tams.len() / 2];
    for l in paginas.iter_mut().filter(|p| p.ocr.is_some()).flat_map(|p| p.lineas.iter_mut()) {
        if l.tam > m * 0.8 && l.tam < m * 1.3 {
            l.tam = m;
            for t in &mut l.tramos {
                t.tam = m;
            }
        }
    }
}

/// Del alto de la caja del OCR al tamaño de letra (calibrado con páginas de texto real).
const FACTOR_TAM_OCR: f32 = 0.95;

/// Muestra del OCR en unas páginas del centro del documento: letras de prosa por página y confianza media. Sirve para
/// decidir si un PDF sin texto es un libro escaneado (mucho texto) o un cómic (poco).
pub fn muestra_ocr(pdfium: &Pdfium, pdf: &Fuente, lector: LectorOcr) -> Result<(f32, f32), Error> {
    let ocr_de_pagina = |p: &PdfPage| -> Result<PaginaOcr, Error> {
        let img = imagen_para_ocr(p)?;
        Ok(procesar_ocr(&img, (lector.leer)(&img)?, p.width().value))
    };
    let doc = abrir(pdfium, pdf)?;
    let paginas = doc.pages();
    let total = total_paginas(&doc);
    let elegidas: Vec<usize> = if total <= 3 { (0..total).collect() } else { vec![total / 4, total / 2, total * 3 / 4] };
    let (mut letras, mut confianza) = (0usize, 0f32);
    for &i in &elegidas {
        let Ok(p) = paginas.get(i as i32) else { continue };
        let (lineas, c, _) = ocr_de_pagina(&p)?;
        letras += letras_de_prosa(&lineas, p.width().value);
        confianza += c;
    }
    let n = elegidas.len().max(1) as f32;
    Ok((letras as f32 / n, confianza / n))
}

/// Renderiza una zona de la página como JPEG con el lado mayor a `lado` píxeles (o su resolución nativa).
fn renderizar_zona(pagina: &PdfPage, r: Region, lado: u32, calidad: u8) -> Option<Imagen> {
    let mut escala = lado as f32 / r.ancho().max(r.alto()).max(1.0);
    if let Some(n) = r.nativa {
        escala = escala.min(n.max(1.0));
    }
    let escala = escala.clamp(0.5, 6.0);
    let mapa = pagina.render_with_config(&PdfRenderConfig::new().scale_page_by_factor(escala)).ok()?;
    let lienzo = mapa.as_image().ok()?;
    let (w, h) = lienzo.dimensions();
    let px = |v: f32, max: u32| ((v * escala).round().max(0.0) as u32).min(max);
    let (x0, y0, x1, y1) = (px(r.x0, w), px(r.y0, h), px(r.x1, w), px(r.y1, h));
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return None;
    }
    let img = DynamicImage::ImageRgb8(lienzo.crop_imm(x0, y0, x1 - x0, y1 - y0).to_rgb8());
    guardar(img, Formato::Jpg, calidad, 0, 1, true)
}

/// Renderiza cada página entera como imagen (maquetación fija). `lado` es el lado mayor en píxeles.
pub fn renderizar_paginas(
    pdfium: &Pdfium,
    pdf: &Fuente,
    lado: u32,
    calidad: u8,
    mut progreso: impl FnMut(usize, usize),
    cancelado: &dyn Fn() -> bool,
) -> Result<Vec<Imagen>, Error> {
    let doc = abrir(pdfium, pdf)?;
    let total = total_paginas(&doc);
    let op = OpcionesImagen { incluir: true, lado_max: 0, calidad_jpeg: calidad, portada: false };
    let mut v: Vec<Imagen> = Vec::with_capacity(total);
    for (i, pagina) in cada_pagina(&doc).enumerate() {
        if cancelado() {
            return Err(Error::Cancelado);
        }
        progreso(i + 1, total);
        // Una página rota sale en blanco: cada página del EPUB tiene que ser la del mismo número del PDF, que es a la
        // que apuntan los marcadores
        let en_blanco = |v: &[Imagen]| {
            let (w, h) = v.last().map_or((600, 850), |a| (a.ancho, a.alto));
            codificar(DynamicImage::ImageLuma8(image::GrayImage::from_pixel(w, h, image::Luma([255]))), op, i + 1, i + 1)
        };
        let Some(pagina) = pagina else {
            v.extend(en_blanco(&v));
            continue;
        };
        // Lado mayor de la página = `lado` píxeles (vertical o apaisada). En documentos de pocas páginas (mapas,
        // infografías, carteles) más: la resolución de sus imágenes o unos 180 ppp si es vectorial, hasta 4096
        let lado = if total <= 4 {
            let largo = pagina.width().value.max(pagina.height().value).max(1.0);
            let nativa = regiones_imagen(&pagina, pagina.width().value, pagina.height().value)
                .iter()
                .filter_map(|r| r.nativa)
                .fold(0.0f32, f32::max);
            let util = if nativa > 0.0 { nativa * largo } else { largo * 2.5 };
            (util.min(4096.0) as u32).max(lado)
        } else {
            lado
        };
        let config = if pagina.height().value >= pagina.width().value {
            PdfRenderConfig::new().set_target_height(lado as i32)
        } else {
            PdfRenderConfig::new().set_target_width(lado as i32)
        };
        let mapa = pagina.render_with_config(&config).map_err(|e| Error::PdfDanado(format!("{e:?}")))?;
        let img = mapa.as_image().map_err(|e| Error::PdfDanado(format!("{e:?}")))?;
        v.extend(codificar(img, op, i + 1, i + 1).or_else(|| en_blanco(&v)));
    }
    Ok(v)
}

/// Caracteres de texto por página, de media, en una muestra de hasta 40 páginas repartidas por el documento.
/// Sirve para decidir si un PDF es de texto o de imágenes (cómic, escaneado) sin leerlo entero.
pub fn texto_por_pagina(pdfium: &Pdfium, pdf: &Fuente) -> Result<f32, Error> {
    let doc = abrir(pdfium, pdf)?;
    let paginas = doc.pages();
    let total = total_paginas(&doc);
    if total == 0 {
        return Ok(0.0);
    }
    let muestra = total.min(40);
    let mut caracteres = 0usize;
    for k in 0..muestra {
        let i = k * total / muestra;
        if let Ok(p) = paginas.get(i as i32)
            && let Ok(t) = p.text()
        {
            caracteres += t.all().chars().filter(|c| !c.is_whitespace()).count();
        }
    }
    Ok(caracteres as f32 / muestra as f32)
}
