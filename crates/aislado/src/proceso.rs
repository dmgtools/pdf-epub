//! El proceso aislado visto desde el programa: lo lanza con el PDF, le pide que lo lea, recoge el libro y lo cierra en
//! cuanto se cancela o se pasa de tiempo, aunque esté a mitad de una página.

use crate::Taller;
use crate::mensajes::{Canal, Orden, Respuesta};
use crate::sistema;
use nucleo::libro::{Formato, Imagen};
use nucleo::{Diagnostico, Encargo, Error, Evento, Leido};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Cada cuánto se mira si hay que parar.
const VIGILAR: Duration = Duration::from_millis(50);

pub fn leer(
    t: &Taller,
    ruta: &Path,
    encargo: &Encargo,
    progreso: &mut dyn FnMut(Evento),
    parar: &(dyn Fn() -> bool + Sync),
) -> Result<Leido, Error> {
    en_proceso(t, ruta, encargo, parar, |pdfium, encargo, archivo| Orden::Leer { pdfium, encargo, archivo }, |canal, orden| {
        hablar(canal, orden, progreso)
    })
}

/// Lo analiza sin convertirlo, en un proceso aislado nuevo.
pub fn analizar(t: &Taller, ruta: &Path, encargo: &Encargo, parar: &(dyn Fn() -> bool + Sync)) -> Result<Diagnostico, Error> {
    en_proceso(t, ruta, encargo, parar, |pdfium, encargo, archivo| Orden::Analizar { pdfium, encargo, archivo }, |canal, orden| {
        canal.enviar(orden, &[])?;
        loop {
            match canal.recibir()? {
                (Respuesta::Analisis(d), _) => return Ok(Ok(d)),
                (Respuesta::Error(e), _) => return Ok(Err(e)),
                // El avance de la muestra del OCR no se enseña
                (Respuesta::Avance { .. }, _) => {}
                _ => return Err(std::io::ErrorKind::InvalidData.into()),
            }
        }
    })
}

/// Lanza el proceso con el PDF, le da la orden y lo cierra al terminar o en cuanto `parar` diga que sí, aunque esté a
/// mitad de algo.
fn en_proceso<T>(
    t: &Taller,
    ruta: &Path,
    encargo: &Encargo,
    parar: &(dyn Fn() -> bool + Sync),
    orden: impl FnOnce(std::path::PathBuf, Encargo, u64) -> Orden,
    hablar: impl FnOnce(&mut Canal, &Orden) -> std::io::Result<Result<T, Error>>,
) -> Result<T, Error> {
    let pdf = std::fs::File::open(ruta).map_err(|e| Error::Lectura(e.to_string()))?;
    let sistema::Lanzado { hijo, mut canal, pdfium, ocr, archivo } = sistema::lanzar(t, &pdf).ok_or(Error::SinAislar)?;
    drop(pdf);
    // El OCR, en la carpeta que el proceso puede leer (no en la que diga la configuración)
    let orden = orden(pdfium, Encargo { carpeta_ocr: ocr, ..encargo.clone() }, archivo);
    let terminado = AtomicBool::new(false);
    let r = std::thread::scope(|hilos| {
        hilos.spawn(|| {
            while !terminado.load(Ordering::Relaxed) {
                if parar() {
                    hijo.matar();
                    return;
                }
                std::thread::sleep(VIGILAR);
            }
        });
        let r = hablar(&mut canal, &orden);
        terminado.store(true, Ordering::Relaxed);
        r
    });
    hijo.matar();
    if std::env::var_os("PDF_EPUB_DEPURAR").is_some()
        && let Some(m) = hijo.memoria()
    {
        eprintln!("memoria del proceso aislado: {} MB como mucho", m >> 20);
    }
    match r {
        Ok(r) => r,
        // Se ha cerrado: porque se le ha parado o por su cuenta (un fallo, la memoria, un PDF malicioso)
        Err(_) if parar() => Err(Error::Cancelado),
        // Ha mandado algo que no es como tiene que ser
        Err(e) if matches!(e.kind(), std::io::ErrorKind::InvalidData | std::io::ErrorKind::FileTooLarge) => Err(Error::Rechazado),
        Err(_) => Err(Error::Detenido),
    }
}

/// Una imagen ya codificada, con su formato y su tamaño.
type Codificada = (Formato, u32, u32, Vec<u8>);

/// Lo más que pueden ocupar las imágenes de un libro, ya codificadas: muy por encima de cualquiera de verdad.
const MAXIMO_IMAGENES: usize = 4 << 30;

/// Le da la orden y recoge el libro. Lo que llega no es de fiar: el proceso ha leído el PDF.
fn hablar(canal: &mut Canal, orden: &Orden, progreso: &mut dyn FnMut(Evento)) -> std::io::Result<Result<Leido, Error>> {
    let malo = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    canal.enviar(orden, &[])?;
    // Las imágenes ya codificadas, por (es la portada, número). Si llega otra con el mismo, vale la última
    let mut imagenes: HashMap<(bool, usize), Codificada> = HashMap::new();
    let mut ocupado = 0usize;
    let mut capitulos = Vec::new();
    loop {
        match canal.recibir()? {
            (Respuesta::Avance { ocr, pagina, de }, _) => {
                let (pagina, de) = (pagina as usize, de as usize);
                progreso(if ocr { Evento::Ocr { pagina, de } } else { Evento::Pagina { pagina, de } });
            }
            // Se codifica aquí, desde los píxeles: no se lee ningún formato de imagen que venga del proceso
            (Respuesta::Pixeles(p), datos) => {
                let codificada = p.codificar(&datos).ok_or_else(malo)?;
                ocupado += codificada.len();
                if let Some(antes) = imagenes.insert((p.portada, p.id), (p.formato, p.ancho, p.alto, codificada)) {
                    ocupado -= antes.3.len();
                }
                if ocupado > MAXIMO_IMAGENES {
                    return Err(std::io::ErrorKind::FileTooLarge.into());
                }
            }
            (Respuesta::Capitulo(c), _) => capitulos.push(c),
            (Respuesta::Error(e), _) => return Ok(Err(e)),
            (Respuesta::Analisis(_), _) => return Err(malo()),
            (Respuesta::Leido(leido), _) => {
                let mut leido = *leido;
                // Cada imagen del libro, con la suya: del mismo formato y tamaño
                let mut poner = |im: &mut Imagen, portada: bool| -> Option<()> {
                    let (formato, ancho, alto, datos) = imagenes.remove(&(portada, im.id))?;
                    (im.datos.is_empty() && (formato, ancho, alto) == (im.extension, im.ancho, im.alto)).then(|| im.datos = datos)
                };
                match &mut leido {
                    Leido::Texto { libro, .. } if libro.capitulos.is_empty() => {
                        libro.capitulos = capitulos;
                        if let Some(p) = &mut libro.portada {
                            poner(p, true).ok_or_else(malo)?;
                        }
                        for im in &mut libro.imagenes {
                            poner(im, false).ok_or_else(malo)?;
                        }
                    }
                    Leido::Fijo(libro) if capitulos.is_empty() => {
                        for im in &mut libro.paginas {
                            poner(im, false).ok_or_else(malo)?;
                        }
                    }
                    _ => return Err(malo()),
                }
                return Ok(Ok(leido));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nucleo::libro::{Libro, Pixeles};
    use std::fs::File;

    /// Lo que haría `hablar` con un proceso de mentira que contesta `respuestas`.
    fn con(nombre: &str, respuestas: &[(Respuesta, Vec<u8>)]) -> std::io::Result<Result<Leido, Error>> {
        let base = std::env::temp_dir().join(format!("pdf-epub-hablar-{}-{nombre}", std::process::id()));
        let (dichas, oidas) = (base.with_extension("dichas"), base.with_extension("oidas"));
        let mut escribir = Canal::nuevo(File::open("/dev/null").or_else(|_| File::open("NUL")).unwrap(), File::create(&dichas).unwrap());
        for (r, datos) in respuestas {
            escribir.enviar(r, datos).unwrap();
        }
        let mut canal = Canal::nuevo(File::open(&dichas).unwrap(), File::create(&oidas).unwrap());
        let ruta = std::path::Path::new("libro.pdf");
        let orden = Orden::Leer { pdfium: ruta.into(), encargo: Encargo::nuevo(ruta, &nucleo::Opciones::default()), archivo: 0 };
        let r = hablar(&mut canal, &orden, &mut |_| {});
        let _ = (std::fs::remove_file(dichas), std::fs::remove_file(oidas));
        r
    }

    fn pixeles(id: usize) -> Pixeles {
        Pixeles { id, portada: false, ancho: 8, alto: 8, canales: 3, formato: Formato::Jpg, calidad: 80 }
    }

    /// El libro tal como lo manda el proceso: con la imagen 1 sin datos.
    fn leido(ancho: u32) -> Respuesta {
        let imagen = Imagen { id: 1, datos: Vec::new(), extension: Formato::Jpg, ancho, alto: 8, pagina: 1, alt: None };
        let libro = Libro {
            titulo: "x".into(),
            autor: None,
            idioma: nucleo::Idioma::Castellano,
            identificador: "x".into(),
            portada: None,
            capitulos: vec![],
            indice: vec![],
            imagenes: vec![imagen],
            notas: vec![],
            paginas_pdf: 1,
        };
        Respuesta::Leido(Box::new(Leido::Texto { libro, paginas_ocr: 0, confianza_ocr: None }))
    }

    #[test]
    fn la_imagen_se_codifica_aqui() {
        let r = con("bien", &[(Respuesta::Pixeles(pixeles(1)), vec![200; 8 * 8 * 3]), (leido(8), vec![])]).unwrap().unwrap();
        let Leido::Texto { libro, .. } = r else { panic!() };
        assert!(libro.imagenes[0].datos.starts_with(&[0xFF, 0xD8, 0xFF]));
    }

    #[test]
    fn lo_que_no_cuadra_se_rechaza() {
        let mal = |r: std::io::Result<Result<Leido, Error>>| matches!(r, Err(e) if e.kind() == std::io::ErrorKind::InvalidData);
        // Píxeles de menos
        assert!(mal(con("cortos", &[(Respuesta::Pixeles(pixeles(1)), vec![0; 10]), (leido(8), vec![])])));
        // Una imagen del libro sin sus píxeles
        assert!(mal(con("sin-pixeles", &[(leido(8), vec![])])));
        // Con otro tamaño que el que dice el libro
        assert!(mal(con("otro-tamano", &[(Respuesta::Pixeles(pixeles(1)), vec![0; 8 * 8 * 3]), (leido(9), vec![])])));
        // Lo que no es ni píxeles: el formato de un PNG, como si fuera de 3 canales
        assert!(mal(con("png", &[(Respuesta::Pixeles(pixeles(1)), b"\x89PNG\r\n\x1a\n".to_vec()), (leido(8), vec![])])));
    }
}

