//! OCR de páginas escaneadas con los modelos oficiales PP-OCRv6 tiny (PaddlePaddle) sobre ONNX Runtime.
//!
//! ONNX Runtime se carga **solo cuando hace falta** (la primera página escaneada) desde la carpeta `ocr/`, junto
//! al ejecutable, que también tiene los modelos (`det.onnx`, `rec.onnx`) y el diccionario (`dict.txt`).
//! Sin esa carpeta la app funciona igual con los PDF de texto; los escaneados van como páginas fijas.
//!
//! Dos pasos, como PaddleOCR:
//! 1. **Detección** (DB): un mapa de probabilidad de «aquí hay texto»; sus manchas son las líneas.
//! 2. **Reconocimiento** (CTC): cada línea recortada a 48 px de alto da una secuencia de caracteres.

use crate::Error;
pub use crate::pdf::LineaOcr;
use image::{RgbImage, imageops::FilterType};
use ort::session::Session;
use ort::value::Tensor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Parámetros de los modelos (de su `inference.yml`).
const UMBRAL_PIXEL: f32 = 0.2;
const UMBRAL_CAJA: f32 = 0.4;
const DILATAR: f32 = 1.4;
const ALTO_LINEA: u32 = 48;
/// Líneas por lote al reconocer (de anchura parecida, para rellenar poco).
const LOTE: usize = 12;

pub struct Ocr {
    det: Session,
    rec: Session,
    /// Índice 0: el «blanco» de CTC; después, los caracteres del diccionario (y el espacio al final).
    caracteres: Vec<String>,
    /// Qué caracteres se pueden leer: los de castellano, catalán e inglés (el modelo sabe 50 idiomas, y sin
    /// esto una raya suelta se lee como un ideograma chino).
    permitido: Vec<bool>,
}

/// Caracteres de los libros en castellano, catalán e inglés: ASCII, latín-1, latín extendido A y la puntuación
/// general (rayas, comillas, puntos suspensivos…).
fn es_latino(c: &str) -> bool {
    let mut it = c.chars();
    let (Some(c), None) = (it.next(), it.next()) else { return false };
    matches!(c as u32, 0x20..=0x7E | 0xA0..=0x17F | 0x2010..=0x2027 | 0x2030..=0x205E | 0x20AC)
}

/// El entorno de ONNX Runtime: uno por proceso.
static ENTORNO: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();

/// Los modelos y el diccionario ya leídos. En Android, el proceso aislado no puede abrir la carpeta del OCR: los
/// recibe abiertos y los lee antes de encerrarse.
pub struct Modelos {
    pub det: Vec<u8>,
    pub rec: Vec<u8>,
    pub dict: String,
}

static MODELOS: OnceLock<Modelos> = OnceLock::new();

/// A partir de aquí, el OCR usa estos modelos y no los de ninguna carpeta.
pub fn usar_modelos(m: Modelos) {
    let _ = MODELOS.set(m);
}

pub(crate) fn hay_modelos() -> bool {
    MODELOS.get().is_some()
}

/// Busca la carpeta del OCR: la indicada, la variable `PDF_EPUB_OCR`, o `ocr/` junto al ejecutable.
pub fn carpeta(indicada: Option<&Path>) -> Option<PathBuf> {
    let mut candidatas: Vec<PathBuf> = Vec::new();
    if let Some(c) = indicada {
        candidatas.push(c.to_path_buf());
    }
    if let Some(c) = std::env::var_os("PDF_EPUB_OCR") {
        candidatas.push(PathBuf::from(c));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        candidatas.push(dir.join("ocr"));
        if let Some(padre) = dir.parent() {
            candidatas.push(padre.join("ocr"));
        }
    }
    candidatas.into_iter().find(|c| c.join("det.onnx").is_file() && c.join("rec.onnx").is_file() && c.join("dict.txt").is_file())
}

fn nombre_biblioteca() -> &'static str {
    if cfg!(target_os = "windows") {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    }
}

impl Ocr {
    /// Carga ONNX Runtime y los modelos de la carpeta `ocr/`; cada lectura usa hasta `hilos` hilos.
    pub fn cargar(carpeta_ocr: &Path, hilos: usize) -> Result<Ocr, Error> {
        let falla = |e: String| Error::Ocr(e);
        let entorno = ENTORNO.get_or_init(|| {
            let biblioteca = carpeta_ocr.join(nombre_biblioteca());
            let ruta = if biblioteca.is_file() { biblioteca } else { PathBuf::from(nombre_biblioteca()) };
            ort::init_from(&ruta)
                .map_err(|e| e.to_string())?
                .with_name("pdf-epub")
                .build()
                .map_err(|e| e.to_string())
        });
        let entorno = entorno.as_ref().map_err(|e| falla(e.clone()))?;
        let hilos = hilos.max(1);
        let sesion = |modelo: &str| -> Result<Session, Error> {
            Session::builder(entorno)
                .and_then(|b| b.with_intra_threads(hilos).map_err(Into::into))
                .and_then(|b| b.with_intra_op_spinning(false).map_err(Into::into))
                // Cada página llega con otro tamaño: sin esto, cada motor guarda memoria para cada uno (1 GB menos en
                // un libro escaneado, igual de rápido y con el mismo resultado)
                .and_then(|b| b.with_memory_pattern(false).map_err(Into::into))

                .and_then(|mut b| match MODELOS.get() {
                    Some(m) => b.commit_from_memory(if modelo == "det.onnx" { &m.det } else { &m.rec }),
                    None => b.commit_from_file(carpeta_ocr.join(modelo)),
                })
                .map_err(|e| falla(format!("{modelo}: {e}")))
        };
        let det = sesion("det.onnx")?;
        let rec = sesion("rec.onnx")?;
        let dicc = match MODELOS.get() {
            Some(m) => m.dict.clone(),
            None => std::fs::read_to_string(carpeta_ocr.join("dict.txt")).map_err(|e| falla(e.to_string()))?,
        };
        let mut caracteres = vec![String::new()];
        caracteres.extend(dicc.lines().map(str::to_string));
        caracteres.push(" ".to_string());
        let permitido = caracteres.iter().enumerate().map(|(i, c)| i == 0 || es_latino(c)).collect();
        Ok(Ocr { det, rec, caracteres, permitido })
    }

    /// Lee una página: sus líneas de arriba abajo.
    pub fn leer(&mut self, img: &RgbImage) -> Result<Vec<LineaOcr>, Error> {
        let cajas = self.detectar(img)?;
        self.reconocer(img, cajas)
    }

    /// Detección: cajas de las líneas de texto, en píxeles de `img`.
    fn detectar(&mut self, img: &RgbImage) -> Result<Vec<[f32; 4]>, Error> {
        let (w, h) = img.dimensions();
        // Múltiplos de 32 (lo pide la red) y como mucho 4000 px de lado
        let escala = (4000.0 / w.max(h) as f32).min(1.0);
        let a32 = |v: u32| ((((v as f32 * escala) / 32.0).round() as u32).max(1) * 32).max(32);
        let (rw, rh) = (a32(w), a32(h));
        let red = if (rw, rh) == (w, h) { img.clone() } else { image::imageops::resize(img, rw, rh, FilterType::Triangle) };
        // BGR normalizado, como en el entrenamiento
        let (media, desv) = ([0.485f32, 0.456, 0.406], [0.229f32, 0.224, 0.225]);
        let plano = (rw * rh) as usize;
        let mut datos = vec![0f32; 3 * plano];
        for (i, p) in red.pixels().enumerate() {
            for c in 0..3 {
                let v = p[2 - c] as f32 / 255.0;
                datos[c * plano + i] = (v - media[c]) / desv[c];
            }
        }
        let entrada = Tensor::from_array(([1usize, 3, rh as usize, rw as usize], datos)).map_err(|e| Error::Ocr(e.to_string()))?;
        let salida = self.det.run(ort::inputs![entrada]).map_err(|e| Error::Ocr(e.to_string()))?;
        let (_, mapa) = salida[0].try_extract_tensor::<f32>().map_err(|e| Error::Ocr(e.to_string()))?;

        // Manchas (componentes conexas) del mapa por encima del umbral
        let (mw, mh) = (rw as usize, rh as usize);
        let mut visto = vec![false; plano];
        let mut pila: Vec<usize> = Vec::new();
        let mut cajas = Vec::new();
        let (fx, fy) = (w as f32 / rw as f32, h as f32 / rh as f32);
        for inicio in 0..plano {
            if visto[inicio] || mapa[inicio] <= UMBRAL_PIXEL {
                continue;
            }
            let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
            let (mut suma, mut n) = (0f32, 0usize);
            visto[inicio] = true;
            pila.push(inicio);
            while let Some(i) = pila.pop() {
                let (x, y) = (i % mw, i / mw);
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
                suma += mapa[i];
                n += 1;
                let mut vecino = |j: usize| {
                    if !visto[j] && mapa[j] > UMBRAL_PIXEL {
                        visto[j] = true;
                        pila.push(j);
                    }
                };
                if x > 0 {
                    vecino(i - 1);
                }
                if x + 1 < mw {
                    vecino(i + 1);
                }
                if y > 0 {
                    vecino(i - mw);
                }
                if y + 1 < mh {
                    vecino(i + mw);
                }
            }
            let (bw, bh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
            if bw.min(bh) < 3.0 || suma / (n as f32) < UMBRAL_CAJA {
                continue;
            }
            // El mapa marca el centro de las letras: se ensancha como hace PaddleOCR (área × 1,4 / perímetro)
            let d = bw * bh * DILATAR / (2.0 * (bw + bh));
            cajas.push([
                ((x0 as f32 - d) * fx).max(0.0),
                ((y0 as f32 - d) * fy).max(0.0),
                ((x1 as f32 + 1.0 + d) * fx).min(w as f32),
                ((y1 as f32 + 1.0 + d) * fy).min(h as f32),
            ]);
        }
        Ok(unir_cajas(cajas))
    }

    /// Reconocimiento: el texto de cada caja (las vacías se descartan).
    fn reconocer(&mut self, img: &RgbImage, cajas: Vec<[f32; 4]>) -> Result<Vec<LineaOcr>, Error> {
        // Recortes a 48 px de alto
        let mut recortes: Vec<(usize, RgbImage)> = Vec::with_capacity(cajas.len());
        for (k, c) in cajas.iter().enumerate() {
            // Las cajas cortas (un número de capítulo) se leen mal sin nada alrededor: un poco de margen a los lados
            let margen = if c[2] - c[0] < 3.0 * (c[3] - c[1]) { (c[3] - c[1]) * 0.5 } else { 0.0 };
            let c = [(c[0] - margen).max(0.0), c[1], (c[2] + margen).min(img.width() as f32), c[3]];
            let (x, y) = (c[0] as u32, c[1] as u32);
            let (cw, ch) = ((c[2] - c[0]).round() as u32, (c[3] - c[1]).round() as u32);
            if cw < 4 || ch < 4 {
                continue;
            }
            let recorte = image::imageops::crop_imm(img, x, y, cw.min(img.width() - x), ch.min(img.height() - y)).to_image();
            let ancho = ((ALTO_LINEA as f32 * cw as f32 / ch as f32).ceil() as u32).clamp(8, 3200);
            recortes.push((k, image::imageops::resize(&recorte, ancho, ALTO_LINEA, FilterType::Triangle)));
        }
        // Por anchura, para que cada lote rellene poco
        recortes.sort_by_key(|(_, r)| r.width());
        let mut lineas: Vec<LineaOcr> = Vec::with_capacity(recortes.len());
        for lote in recortes.chunks(LOTE) {
            // Como mínimo 320 px (proporción 1:6,67, la del entrenamiento): las líneas cortas («II») se leen mejor
            let ancho = lote.iter().map(|(_, r)| r.width()).max().unwrap_or(8).max(320) as usize;
            let alto = ALTO_LINEA as usize;
            let plano = alto * ancho;
            let mut datos = vec![0f32; lote.len() * 3 * plano];
            for (b, (_, r)) in lote.iter().enumerate() {
                for (x, y, p) in r.enumerate_pixels() {
                    for c in 0..3 {
                        let v = p[2 - c] as f32 / 255.0;
                        datos[b * 3 * plano + c * plano + y as usize * ancho + x as usize] = (v - 0.5) / 0.5;
                    }
                }
            }
            let entrada = Tensor::from_array(([lote.len(), 3, alto, ancho], datos)).map_err(|e| Error::Ocr(e.to_string()))?;
            let salida = self.rec.run(ort::inputs![entrada]).map_err(|e| Error::Ocr(e.to_string()))?;
            let (forma, probs) = salida[0].try_extract_tensor::<f32>().map_err(|e| Error::Ocr(e.to_string()))?;
            let (pasos, clases) = (forma[1] as usize, forma[2] as usize);
            for (b, (k, _)) in lote.iter().enumerate() {
                // CTC voraz: lo más probable en cada paso, sin repetidos ni blancos
                let mut texto = String::new();
                let (mut suma, mut n) = (0f32, 0usize);
                let mut anterior = 0usize;
                for t in 0..pasos {
                    let fila = &probs[(b * pasos + t) * clases..(b * pasos + t + 1) * clases];
                    let (mejor, p) = fila
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| self.permitido.get(*i).copied().unwrap_or(false))
                        .fold((0, f32::MIN), |m, (i, &p)| if p > m.1 { (i, p) } else { m });
                    if mejor != 0
                        && mejor != anterior
                        && let Some(c) = self.caracteres.get(mejor)
                    {
                        texto.push_str(c);
                        suma += p;
                        n += 1;
                    }
                    anterior = mejor;
                }
                let texto = texto.trim().to_string();
                if texto.is_empty() {
                    continue;
                }
                let c = cajas[*k];
                let grosor = grosor_del_trazo(img, &c);
                lineas.push(LineaOcr { x0: c[0], y0: c[1], x1: c[2], y1: c[3], texto, confianza: suma / n.max(1) as f32, grosor });
            }
        }
        Ok(ordenar(lineas))
    }
}

/// Grosor medio del trazo dentro de una caja: la longitud media de los tramos horizontales de tinta (más oscuros
/// que el punto medio entre el papel y la tinta de la caja).
fn grosor_del_trazo(img: &RgbImage, c: &[f32; 4]) -> f32 {
    let (x0, y0) = (c[0] as u32, c[1] as u32);
    let (x1, y1) = ((c[2] as u32).min(img.width()), (c[3] as u32).min(img.height()));
    let luz = |x: u32, y: u32| {
        let p = img.get_pixel(x, y);
        (p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10
    };
    let (mut min, mut max) = (255u32, 0u32);
    for y in y0..y1 {
        for x in x0..x1 {
            let l = luz(x, y);
            min = min.min(l);
            max = max.max(l);
        }
    }
    let umbral = (min + max) / 2;
    let (mut tinta, mut tramos) = (0u32, 0u32);
    for y in y0..y1 {
        let mut dentro = false;
        for x in x0..x1 {
            let oscuro = luz(x, y) < umbral;
            if oscuro {
                tinta += 1;
                if !dentro {
                    tramos += 1;
                }
            }
            dentro = oscuro;
        }
    }
    tinta as f32 / tramos.max(1) as f32
}

/// Une las cajas de una misma línea que están cerca (una raya de diálogo suelta, palabras muy espaciadas): se
/// leen mejor juntas. El hueco máximo es la altura de la línea.
fn unir_cajas(mut cajas: Vec<[f32; 4]>) -> Vec<[f32; 4]> {
    cajas.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut unidas: Vec<[f32; 4]> = Vec::with_capacity(cajas.len());
    for c in cajas {
        let alto = c[3] - c[1];
        let hermana = unidas.iter_mut().rev().find(|u| {
            let (ua, solape) = (u[3] - u[1], c[3].min(u[3]) - c[1].max(u[1]));
            solape > ua.min(alto) * 0.6 && c[0] - u[2] < ua.max(alto) && c[0] >= u[0]
        });
        match hermana {
            Some(u) => {
                u[1] = u[1].min(c[1]);
                u[2] = u[2].max(c[2]);
                u[3] = u[3].max(c[3]);
            }
            None => unidas.push(c),
        }
    }
    unidas
}

/// Orden de lectura: las cajas que comparten línea (se solapan en vertical más de la mitad) van juntas, de
/// izquierda a derecha; las líneas, de arriba abajo.
fn ordenar(mut cajas: Vec<LineaOcr>) -> Vec<LineaOcr> {
    cajas.sort_by(|a, b| (a.y0 + a.y1).total_cmp(&(b.y0 + b.y1)));
    let mut filas: Vec<Vec<LineaOcr>> = Vec::new();
    for c in cajas {
        let centro = (c.y0 + c.y1) / 2.0;
        match filas.last_mut() {
            Some(f) if {
                let (y0, y1) = f.iter().fold((f32::MAX, f32::MIN), |m, o| (m.0.min(o.y0), m.1.max(o.y1)));
                let solape = c.y1.min(y1) - c.y0.max(y0);
                centro > y0 && centro < y1 && solape > (c.y1 - c.y0).min(y1 - y0) * 0.5
            } => f.push(c),
            _ => filas.push(vec![c]),
        }
    }
    filas
        .into_iter()
        .flat_map(|mut f| {
            f.sort_by(|a, b| a.x0.total_cmp(&b.x0));
            f
        })
        .collect()
}
