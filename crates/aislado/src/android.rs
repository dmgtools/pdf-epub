//! El proceso aislado en Android: un servicio de la app con `android:isolatedProcess` (otro usuario, sin permisos, sin
//! red y sin acceso a los archivos), uno nuevo para cada PDF. Recibe abiertos el PDF, los modelos del OCR y un socket
//! por el que habla con el programa, y se encierra además con seccomp (sin abrir programas ni tocar otros procesos)
//! antes de leer el PDF.
//!
//! Lanzarlo y soltarlo lo hace Java: la app le da a este módulo un [`Lanzador`] al arrancar.

use crate::Taller;
use crate::mensajes::Canal;
use std::fs::File;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// Lo que hace Java: lanzar el servicio aislado y soltarlo (Android lo cierra en cuanto se suelta, aunque esté
/// ocupado).
pub trait Lanzador: Send + Sync {
    /// Lanza un servicio aislado nuevo y le da el socket, el PDF y, si los hay, los modelos del OCR (detección,
    /// reconocimiento y diccionario). Devuelve con qué soltarlo.
    fn lanzar(&self, canal: BorrowedFd, pdf: BorrowedFd, ocr: Option<[BorrowedFd; 3]>) -> Option<i32>;
    fn soltar(&self, id: i32);
}

static LANZADOR: OnceLock<Box<dyn Lanzador>> = OnceLock::new();

/// Al arrancar la app.
pub fn usar_lanzador(l: Box<dyn Lanzador>) {
    let _ = LANZADOR.set(l);
}

pub struct Hijo {
    id: i32,
    /// Para cortar la conversación al cerrarlo: así no se queda esperando.
    socket: Mutex<Option<UnixStream>>,
    /// Aquí no se sabe.
    pub numero: u32,
}

impl Hijo {
    pub fn matar(&self) {
        if let Some(l) = LANZADOR.get() {
            l.soltar(self.id);
        }
        if let Some(s) = self.socket.lock().ok().and_then(|mut s| s.take()) {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }

    pub fn memoria(&self) -> Option<usize> {
        None
    }
}

/// Soltarlo lo cierra, como en Windows y Linux.
impl Drop for Hijo {
    fn drop(&mut self) {
        self.matar();
    }
}

pub struct Lanzado {
    pub hijo: Hijo,
    pub canal: Canal,
    pub pdfium: PathBuf,
    pub ocr: Option<PathBuf>,
    pub archivo: u64,
}

/// Los modelos del OCR que se le dan abiertos.
const MODELOS: [&str; 3] = ["det.onnx", "rec.onnx", "dict.txt"];

pub fn lanzar(t: &Taller, pdf: &File) -> Option<Lanzado> {
    let (nuestro, suyo) = UnixStream::pair().ok()?;
    let ocr: Option<Vec<File>> = t.ocr.as_ref().and_then(|c| MODELOS.iter().map(|m| File::open(c.join(m)).ok()).collect());
    let id = LANZADOR.get()?.lanzar(suyo.as_fd(), pdf.as_fd(), ocr.as_ref().map(|m| [m[0].as_fd(), m[1].as_fd(), m[2].as_fd()]))?;
    // Ya los tiene él (Android los copia al pasarlos)
    drop(suyo);
    let lanzado = (|| {
        let entrada = File::from(OwnedFd::from(nuestro.try_clone().ok()?));
        let salida = File::from(OwnedFd::from(nuestro.try_clone().ok()?));
        Some(Lanzado {
            hijo: Hijo { id, socket: Mutex::new(Some(nuestro)), numero: 0 },
            canal: Canal::nuevo(entrada, salida),
            pdfium: PathBuf::new(),
            // El proceso no ve ninguna carpeta: usa los modelos que ha recibido
            ocr: ocr.map(|_| PathBuf::from("ocr")),
            archivo: 0,
        })
    })();
    if lanzado.is_none() {
        LANZADOR.get()?.soltar(id);
    }
    lanzado
}

pub fn quitar_identidad() {}

pub fn avisar(_que: &str) {}

pub fn avisado(_que: &str) -> bool {
    false
}

/// Ya dentro, antes de leer el PDF: seccomp.
pub fn encerrar(leer: &[&std::path::Path]) -> bool {
    crate::linux::encerrar(leer, None)
}

/// El PDF que ha recibido el servicio, hasta que se lee.
static PDF: Mutex<Option<OwnedFd>> = Mutex::new(None);

pub fn heredado(_numero: u64) -> Option<File> {
    PDF.lock().ok()?.take().map(File::from)
}

/// En el servicio aislado (lo llama la app desde Java, una sola vez por proceso): lee los modelos del OCR, si los ha
/// recibido, y atiende la orden que llega por el socket.
pub fn atender(canal: OwnedFd, pdf: OwnedFd, ocr: Option<[OwnedFd; 3]>) {
    // Un fallo cierra el proceso sin más: el programa lo ve como «detenido»
    std::panic::set_hook(Box::new(|_| std::process::exit(101)));
    if let Some([det, rec, dict]) = ocr {
        let leer = |fd: OwnedFd| {
            let mut v = Vec::new();
            std::io::Read::read_to_end(&mut File::from(fd), &mut v).ok().map(|_| v)
        };
        if let (Some(det), Some(rec), Some(dict)) = (leer(det), leer(rec), leer(dict).and_then(|d| String::from_utf8(d).ok())) {
            nucleo::ocr::usar_modelos(nucleo::ocr::Modelos { det, rec, dict });
        }
    }
    if let Ok(mut p) = PDF.lock() {
        *p = Some(pdf);
    }
    let Ok(entrada) = canal.try_clone() else { std::process::exit(102) };
    crate::hijo::atender_por(Canal::nuevo(File::from(entrada), File::from(canal)));
}
