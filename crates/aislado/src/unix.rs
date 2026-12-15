//! El proceso aislado en Linux: el mismo ejecutable, que hereda el PDF como el descriptor 3 y se encierra a sí mismo
//! (`linux.rs`) antes de leerlo.

use crate::mensajes::Canal;
use crate::{ARGUMENTO, Taller};
use std::fs::File;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

/// El descriptor con el que el proceso recibe el PDF.
const PDF: i32 = 3;

pub struct Hijo {
    proceso: Mutex<Child>,
    pub numero: u32,
}

impl Hijo {
    pub fn matar(&self) {
        if let Ok(mut h) = self.proceso.lock() {
            let _ = h.kill();
            let _ = h.wait();
        }
    }

    /// Lo más que ha llegado a usar de memoria: aquí no se sabe.
    pub fn memoria(&self) -> Option<usize> {
        None
    }
}

/// Soltarlo lo cierra, como en Windows (allí lo hace el objeto de trabajo).
impl Drop for Hijo {
    fn drop(&mut self) {
        self.matar();
    }
}

/// El proceso lanzado, con lo que tiene que saber para leer el PDF.
pub struct Lanzado {
    pub hijo: Hijo,
    pub canal: Canal,
    pub pdfium: PathBuf,
    pub ocr: Option<PathBuf>,
    /// El número del PDF dentro del proceso.
    pub archivo: u64,
}

pub fn lanzar(t: &Taller, pdf: &File) -> Option<Lanzado> {
    let fd = pdf.as_raw_fd();
    let mut orden = Command::new(&t.programa);
    // Sin el entorno del programa y sin su salida de errores (desde una terminal, podría escribir en ella), salvo para
    // depurar
    let depurar = std::env::var_os("PDF_EPUB_DEPURAR").is_some();
    orden.arg(ARGUMENTO).env_clear().current_dir("/").stdin(Stdio::piped()).stdout(Stdio::piped());
    if depurar {
        orden.env("PDF_EPUB_DEPURAR", "1");
    } else {
        orden.stderr(Stdio::null());
    }
    // Ya en el proceso nuevo, antes de ejecutar el programa: el PDF pasa a ser el descriptor 3, que no se cierra al
    // ejecutarlo. Los demás del programa, sí (Rust los abre todos así)
    unsafe {
        orden.pre_exec(move || {
            let r = if fd == PDF {
                libc::fcntl(fd, libc::F_SETFD, 0)
            } else {
                libc::dup2(fd, PDF)
            };
            if r == -1 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
        });
    }
    let mut h = orden.spawn().ok()?;
    let canal = Canal::nuevo(File::from(OwnedFd::from(h.stdout.take()?)), File::from(OwnedFd::from(h.stdin.take()?)));
    let numero = h.id();
    Some(Lanzado { hijo: Hijo { proceso: Mutex::new(h), numero }, canal, pdfium: t.pdfium.clone(), ocr: t.ocr.clone(), archivo: PDF as u64 })
}

pub fn quitar_identidad() {}

pub fn avisar(_que: &str) {}

pub fn avisado(_que: &str) -> bool {
    false
}

/// Ya dentro, antes de leer el PDF: se encierra. Solo puede leer PDFium, el OCR y lo que necesita del sistema.
pub fn encerrar(leer: &[&std::path::Path]) -> bool {
    crate::linux::encerrar(leer, Some(memoria()))
}

/// Memoria virtual que puede reservar: 4 GB y 3 GB más por cada motor del OCR (de 7 a 16 GB). Es la reservada, no la
/// usada: los hilos del OCR reservan mucha más de la que usan. Medido con un escaneado de 150 páginas: 1,75 GB con un
/// motor, 3,1 GB con dos y 8,4 GB con cuatro (de 8 hilos cada uno).
fn memoria() -> u64 {
    (4 + 3 * nucleo::motores_ocr() as u64) << 30
}

pub fn preparar_aislado() -> Option<Canal> {
    let copia = |f: std::os::fd::BorrowedFd| Some(File::from(f.try_clone_to_owned().ok()?));
    Some(Canal::nuevo(copia(std::io::stdin().as_fd())?, copia(std::io::stdout().as_fd())?))
}

/// El PDF que ha heredado, solo una vez.
pub fn heredado(numero: u64) -> Option<File> {
    static TOMADO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    (numero == PDF as u64 && !TOMADO.swap(true, std::sync::atomic::Ordering::SeqCst)).then(|| unsafe { File::from_raw_fd(PDF) })
}
