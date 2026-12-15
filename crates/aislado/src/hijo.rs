//! El proceso aislado: recibe una orden, lee el PDF que ha heredado y devuelve el libro por partes.

use crate::mensajes::{Canal, Orden, Respuesta};
use crate::sistema;
use nucleo::{Encargo, Error, Evento, Leido};
use std::path::Path;

#[cfg(not(target_os = "android"))]
pub fn atender() {
    // Un fallo cierra el proceso sin escribir nada ni avisar al sistema, que podría guardar un volcado con texto del PDF
    std::panic::set_hook(Box::new(|_| std::process::exit(101)));
    let Some(canal) = sistema::preparar_aislado() else { std::process::exit(102) };
    atender_por(canal);
}

pub fn atender_por(mut canal: Canal) {
    let Ok((Orden::Leer { pdfium, encargo, archivo }, _)) = canal.recibir::<Orden>() else { std::process::exit(103) };
    // Antes de abrir el PDF, encerrado del todo: si no se puede, no se abre
    let legibles: Vec<&Path> = std::iter::once(pdfium.as_path()).chain(encargo.carpeta_ocr.as_deref()).collect();
    let leido = if sistema::encerrar(&legibles) { leer(&mut canal, &pdfium, &encargo, archivo) } else { Err(Error::SinAislar) };
    if std::env::var_os("PDF_EPUB_DEPURAR").is_some()
        && let Ok(estado) = std::fs::read_to_string("/proc/self/status")
    {
        estado.lines().filter(|l| l.starts_with("VmPeak") || l.starts_with("VmHWM")).for_each(|l| eprintln!("{l}"));
    }
    let enviado = match leido {
        Ok(leido) => enviar_libro(&mut canal, leido),
        Err(e) => canal.enviar(&Respuesta::Error(e), &[]),
    };
    if enviado.is_err() {
        std::process::exit(104);
    }
}

fn leer(canal: &mut Canal, pdfium: &Path, encargo: &Encargo, archivo: u64) -> Result<Leido, Error> {
    let fuente = nucleo::pdf::Fuente::de_archivo(sistema::heredado(archivo).ok_or_else(|| Error::Lectura(String::new()))?);
    // En Android, PDFium va dentro del APK: se carga por su nombre
    #[cfg(target_os = "android")]
    let pdfium = {
        let _ = pdfium;
        nucleo::pdf::cargar_pdfium(None)?
    };
    #[cfg(not(target_os = "android"))]
    let pdfium = nucleo::pdf::enlazar_pdfium(pdfium)?;
    let mut progreso = |e: Evento| {
        let (ocr, pagina, de) = match e {
            Evento::Pagina { pagina, de } => (false, pagina, de),
            Evento::Ocr { pagina, de } => (true, pagina, de),
            _ => return,
        };
        let n = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
        // Si el programa ya no escucha, el proceso se cierra al enviar el libro
        let _ = canal.enviar(&Respuesta::Avance { ocr, pagina: n(pagina), de: n(de) }, &[]);
    };
    // Cancelar o pasarse de tiempo lo decide el programa, que cierra este proceso
    nucleo::leer_libro(&pdfium, &fuente, encargo, &mut progreso, &|| false)
}

/// Las imágenes y los capítulos, uno a uno, y después lo demás.
fn enviar_libro(canal: &mut Canal, mut leido: Leido) -> std::io::Result<()> {
    let imagen = |canal: &mut Canal, portada: bool, mut im: nucleo::libro::Imagen| {
        let datos = std::mem::take(&mut im.datos);
        canal.enviar(&if portada { Respuesta::Portada(im) } else { Respuesta::Imagen(im) }, &datos)
    };
    match &mut leido {
        Leido::Texto { libro, .. } => {
            if let Some(p) = libro.portada.take() {
                imagen(canal, true, p)?;
            }
            for im in std::mem::take(&mut libro.imagenes) {
                imagen(canal, false, im)?;
            }
            for c in std::mem::take(&mut libro.capitulos) {
                canal.enviar(&Respuesta::Capitulo(c), &[])?;
            }
        }
        Leido::Fijo(libro) => {
            for im in std::mem::take(&mut libro.paginas) {
                imagen(canal, false, im)?;
            }
        }
    }
    canal.enviar(&Respuesta::Leido(leido), &[])
}
