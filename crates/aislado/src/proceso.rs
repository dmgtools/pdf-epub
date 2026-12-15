//! El proceso aislado visto desde el programa: lo lanza con el PDF, le pide que lo lea, recoge el libro y lo cierra en
//! cuanto se cancela o se pasa de tiempo, aunque esté a mitad de una página.

use crate::Taller;
use crate::mensajes::{Canal, Orden, Respuesta};
use crate::sistema;
use nucleo::libro::{Formato, Imagen};
use nucleo::{Encargo, Error, Evento, Leido};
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
    let pdf = std::fs::File::open(ruta).map_err(|e| Error::Lectura(e.to_string()))?;
    let sistema::Lanzado { hijo, mut canal, pdfium, ocr, archivo } = sistema::lanzar(t, &pdf).ok_or(Error::SinAislar)?;
    drop(pdf);
    // El OCR, en la carpeta que el proceso puede leer (no en la que diga la configuración)
    let encargo = Encargo { carpeta_ocr: ocr, ..encargo.clone() };
    let terminado = AtomicBool::new(false);
    let leido = std::thread::scope(|hilos| {
        hilos.spawn(|| {
            while !terminado.load(Ordering::Relaxed) {
                if parar() {
                    hijo.matar();
                    return;
                }
                std::thread::sleep(VIGILAR);
            }
        });
        let r = hablar(&mut canal, &Orden::Leer { pdfium, encargo, archivo }, progreso);
        terminado.store(true, Ordering::Relaxed);
        r
    });
    hijo.matar();
    if std::env::var_os("PDF_EPUB_DEPURAR").is_some()
        && let Some(m) = hijo.memoria()
    {
        eprintln!("memoria del proceso aislado: {} MB como mucho", m >> 20);
    }
    match leido {
        Ok(r) => r,
        // Se ha cerrado: porque se le ha parado o por su cuenta (un fallo, la memoria, un PDF malicioso)
        Err(_) if parar() => Err(Error::Cancelado),
        Err(_) => Err(Error::Detenido),
    }
}

/// Le da la orden y recoge el libro. Lo que llega no es de fiar: el proceso ha leído el PDF.
fn hablar(canal: &mut Canal, orden: &Orden, progreso: &mut dyn FnMut(Evento)) -> std::io::Result<Result<Leido, Error>> {
    let malo = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    canal.enviar(orden, &[])?;
    let (mut portada, mut imagenes, mut capitulos) = (None, Vec::new(), Vec::new());
    loop {
        match canal.recibir()? {
            (Respuesta::Avance { ocr, pagina, de }, _) => {
                let (pagina, de) = (pagina as usize, de as usize);
                progreso(if ocr { Evento::Ocr { pagina, de } } else { Evento::Pagina { pagina, de } });
            }
            (Respuesta::Portada(im), datos) if portada.is_none() => portada = Some(con_datos(im, datos).ok_or_else(malo)?),
            (Respuesta::Imagen(im), datos) => imagenes.push(con_datos(im, datos).ok_or_else(malo)?),
            (Respuesta::Capitulo(c), _) => capitulos.push(c),
            (Respuesta::Error(e), _) => return Ok(Err(e)),
            (Respuesta::Leido(mut leido), _) => {
                match &mut leido {
                    Leido::Texto { libro, .. } if libro.portada.is_none() && libro.imagenes.is_empty() && libro.capitulos.is_empty() => {
                        (libro.portada, libro.imagenes, libro.capitulos) = (portada, imagenes, capitulos);
                    }
                    Leido::Fijo(libro) if portada.is_none() && capitulos.is_empty() && libro.paginas.is_empty() => libro.paginas = imagenes,
                    _ => return Err(malo()),
                }
                return Ok(Ok(leido));
            }
            _ => return Err(malo()),
        }
    }
}

/// La imagen con sus bytes, si empiezan como los de su formato.
fn con_datos(mut im: Imagen, datos: Vec<u8>) -> Option<Imagen> {
    let firma: &[u8] = match im.extension {
        Formato::Jpg => &[0xFF, 0xD8, 0xFF],
        Formato::Png => b"\x89PNG\r\n\x1a\n",
    };
    datos.starts_with(firma).then(|| {
        im.datos = datos;
        im
    })
}
