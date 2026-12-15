//! El proceso aislado: recibe una orden, lee el PDF que ha heredado y devuelve el libro por partes (o, si se le pide,
//! solo lo analiza).

use crate::mensajes::{Canal, Orden, Respuesta};
use crate::sistema;
use nucleo::{Encargo, Error, Evento, Leido};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[cfg(not(target_os = "android"))]
pub fn atender() {
    // Un fallo cierra el proceso sin escribir nada ni avisar al sistema, que podría guardar un volcado con texto del PDF
    std::panic::set_hook(Box::new(|_| std::process::exit(101)));
    let Some(canal) = sistema::preparar_aislado() else { std::process::exit(102) };
    atender_por(canal);
}

pub fn atender_por(mut canal: Canal) {
    let Ok((orden, _)) = canal.recibir::<Orden>() else { std::process::exit(103) };
    let analizar = matches!(orden, Orden::Analizar { .. });
    let (Orden::Leer { pdfium, encargo, archivo } | Orden::Analizar { pdfium, encargo, archivo }) = orden;
    // Antes de abrir el PDF, encerrado del todo: si no se puede, no se abre
    let legibles: Vec<&Path> = std::iter::once(pdfium.as_path()).chain(encargo.carpeta_ocr.as_deref()).collect();
    let canal: Compartido = Arc::new(Mutex::new(canal));
    if !sistema::encerrar(&legibles) {
        let _ = enviar(&canal, &Respuesta::Error(Error::SinAislar), &[]);
        return;
    }
    if analizar {
        let r = abrir(&pdfium, &encargo, archivo).and_then(|(pdfium, fuente)| nucleo::diagnosticar(&pdfium, &fuente, &encargo));
        let enviado = match r {
            Ok(d) => enviar(&canal, &Respuesta::Analisis(d), &[]),
            Err(e) => enviar(&canal, &Respuesta::Error(e), &[]),
        };
        if enviado.is_err() {
            std::process::exit(104);
        }
        return;
    }
    let leido = leer(&canal, &pdfium, &encargo, archivo);
    if std::env::var_os("PDF_EPUB_DEPURAR").is_some()
        && let Ok(estado) = std::fs::read_to_string("/proc/self/status")
    {
        estado.lines().filter(|l| l.starts_with("VmPeak") || l.starts_with("VmHWM")).for_each(|l| eprintln!("{l}"));
    }
    let enviado = match leido {
        Ok(leido) => enviar_libro(&canal, leido),
        Err(e) => enviar(&canal, &Respuesta::Error(e), &[]),
    };
    if enviado.is_err() {
        std::process::exit(104);
    }
}

/// Lo usan a la vez el avance, las imágenes y el final.
type Compartido = Arc<Mutex<Canal>>;

fn enviar(canal: &Compartido, r: &Respuesta, datos: &[u8]) -> std::io::Result<()> {
    canal.lock().map_err(|_| std::io::Error::other("bloqueado"))?.enviar(r, datos)
}

fn leer(canal: &Compartido, pdfium: &Path, encargo: &Encargo, archivo: u64) -> Result<Leido, Error> {
    // Cada imagen sale sin codificar en cuanto se tiene (si el programa ya no escucha, el proceso se cierra al final)
    let salida = Arc::clone(canal);
    nucleo::pdf::sacar_imagenes(Box::new(move |p, datos| {
        let _ = enviar(&salida, &Respuesta::Pixeles(p), &datos);
    }));
    let (pdfium, fuente) = abrir(pdfium, encargo, archivo)?;
    let mut progreso = |e: Evento| {
        let (ocr, pagina, de) = match e {
            Evento::Pagina { pagina, de } => (false, pagina, de),
            Evento::Ocr { pagina, de } => (true, pagina, de),
            _ => return,
        };
        let n = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
        // Si el programa ya no escucha, el proceso se cierra al enviar el libro
        let _ = enviar(canal, &Respuesta::Avance { ocr, pagina: n(pagina), de: n(de) }, &[]);
    };
    // Cancelar o pasarse de tiempo lo decide el programa, que cierra este proceso
    nucleo::leer_libro(&pdfium, &fuente, encargo, &mut progreso, &|| false)
}

/// PDFium y el PDF que ha heredado, con su contraseña si la tiene.
fn abrir(pdfium: &Path, encargo: &Encargo, archivo: u64) -> Result<(nucleo::Pdfium, nucleo::pdf::Fuente), Error> {
    let fuente = nucleo::pdf::Fuente::de_archivo(sistema::heredado(archivo).ok_or_else(|| Error::Lectura(String::new()))?);
    // En Android, PDFium va dentro del APK: se carga por su nombre
    #[cfg(target_os = "android")]
    let pdfium = {
        let _ = pdfium;
        nucleo::pdf::cargar_pdfium(None)?
    };
    #[cfg(not(target_os = "android"))]
    let pdfium = nucleo::pdf::enlazar_pdfium(pdfium)?;
    Ok((pdfium, fuente.con_clave(encargo.clave.clone())))
}

/// Los capítulos, uno a uno, y después lo demás (las imágenes ya han salido: aquí van sin datos).
fn enviar_libro(canal: &Compartido, mut leido: Leido) -> std::io::Result<()> {
    if let Leido::Texto { libro, .. } = &mut leido {
        for c in std::mem::take(&mut libro.capitulos) {
            enviar(canal, &Respuesta::Capitulo(c), &[])?;
        }
    }
    enviar(canal, &Respuesta::Leido(Box::new(leido)), &[])
}
