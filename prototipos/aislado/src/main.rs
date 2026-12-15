//! Prototipo de la fase 0 (plan de igualar mejoras con pdf-editable): ¿se puede abrir un PDF, dibujar sus páginas y
//! pasarles el OCR dentro de un proceso aislado? ¿Cuánto cuesta?
//!
//! Uso: `prototipo-aislado <biblioteca de PDFium> <carpeta del OCR> <pdf> [páginas]`
//!
//! El padre abre el PDF (solo lectura) y se lanza a sí mismo dos veces: una sin aislar (para comparar) y otra aislada,
//! pasándole el archivo abierto. El hijo intenta escaparse (leer un archivo, escribir, conectarse, abrir un programa)
//! y luego trabaja con el PDF. Solo imprime números, nunca texto del PDF.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--hijo") => hijo(&args[2..], true),
        Some("--hijo-libre") => hijo(&args[2..], false),
        Some("--medir-repaso") => medir_repaso(&args[2..]),
        _ => padre(&args[1..]),
    }
}

/// Lo que se le pasa al hijo, en este orden.
struct Encargo {
    archivo: u64,
    pdfium: PathBuf,
    ocr: PathBuf,
    secreto: PathBuf,
    carpeta: PathBuf,
    paginas: usize,
}

impl Encargo {
    fn argumentos(&self) -> Vec<String> {
        let ruta = |p: &Path| p.display().to_string();
        vec![self.archivo.to_string(), ruta(&self.pdfium), ruta(&self.ocr), ruta(&self.secreto), ruta(&self.carpeta), self.paginas.to_string()]
    }

    fn leer(a: &[String]) -> Encargo {
        Encargo {
            archivo: a[0].parse().unwrap(),
            pdfium: a[1].clone().into(),
            ocr: a[2].clone().into(),
            secreto: a[3].clone().into(),
            carpeta: a[4].clone().into(),
            paginas: a[5].parse().unwrap(),
        }
    }
}

fn padre(a: &[String]) {
    let [pdfium, ocr, pdf, ..] = a else {
        eprintln!("Uso: prototipo-aislado <biblioteca de PDFium> <carpeta del OCR> <pdf> [páginas]");
        std::process::exit(2);
    };
    let paginas = a.get(3).and_then(|n| n.parse().ok()).unwrap_or(3);
    let absoluta = |p: &str| std::path::absolute(p).unwrap();
    let carpeta = std::env::temp_dir().join(format!("prototipo-aislado-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    // Un archivo del usuario que el hijo no debe poder leer
    let secreto = carpeta.join("secreto.txt");
    std::fs::write(&secreto, "secreto").unwrap();
    let archivo = std::fs::File::open(pdf).expect("no se puede abrir el PDF");
    for aislado in [false, true] {
        let e = Encargo { archivo: 0, pdfium: absoluta(pdfium), ocr: absoluta(ocr), secreto: secreto.clone(), carpeta: carpeta.clone(), paginas };
        println!("\n=== {} ===", if aislado { "AISLADO" } else { "SIN AISLAR" });
        let inicio = Instant::now();
        let salida = lanzar(&archivo, e, aislado);
        match salida {
            Some(s) => {
                for l in BufReader::new(s).lines().map_while(Result::ok) {
                    println!("  {l}");
                }
            }
            None => println!("  NO SE HA PODIDO LANZAR"),
        }
        println!("  total (con lanzar el proceso): {} ms", inicio.elapsed().as_millis());
    }
    let _ = std::fs::remove_dir_all(&carpeta);
}

#[cfg(target_os = "linux")]
fn lanzar(archivo: &std::fs::File, mut e: Encargo, aislado: bool) -> Option<std::process::ChildStdout> {
    use std::os::fd::AsRawFd;
    let fd = archivo.as_raw_fd();
    // El hijo lo hereda: sin «cerrar al ejecutar»
    unsafe { libc::fcntl(fd, libc::F_SETFD, 0) };
    e.archivo = fd as u64;
    let mut h = std::process::Command::new(std::env::current_exe().ok()?)
        .arg(if aislado { "--hijo" } else { "--hijo-libre" })
        .args(e.argumentos())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    h.stdout.take()
}

#[cfg(windows)]
fn lanzar(archivo: &std::fs::File, mut e: Encargo, aislado: bool) -> Option<std::fs::File> {
    use std::os::windows::io::AsRawHandle;
    e.archivo = archivo.as_raw_handle() as u64;
    let leer = [
        e.pdfium.clone(),
        e.ocr.join("onnxruntime.dll"),
        e.ocr.parent().unwrap().join("onnxruntime.dll"),
        e.ocr.join("det.onnx"),
        e.ocr.join("rec.onnx"),
        e.ocr.join("dict.txt"),
    ];
    let mut args = vec![if aislado { "--hijo" } else { "--hijo-libre" }.to_string()];
    args.extend(e.argumentos());
    windows::lanzar(&args, &leer, archivo, aislado)
}

fn hijo(a: &[String], aislado: bool) {
    let e = Encargo::leer(a);
    let inicio = Instant::now();
    if aislado {
        #[cfg(target_os = "linux")]
        match linux::encerrar(&[e.pdfium.clone(), e.ocr.clone()]) {
            Ok(nivel) => println!("aislamiento: {nivel}"),
            Err(m) => {
                println!("aislamiento: FALLA ({m})");
                return;
            }
        }
        #[cfg(windows)]
        println!("aislamiento: AppContainer = {}", windows::en_appcontainer());
    }
    println!("preparar el aislamiento: {} ms", inicio.elapsed().as_millis());

    // --- Intentos de escapar ---
    let si_no = |puede: bool| if puede { "PUEDE" } else { "no puede" };
    println!("leer un archivo del usuario: {}", si_no(std::fs::read(&e.secreto).is_ok()));
    println!("leer otro archivo de su carpeta (ls): {}", si_no(std::fs::read_dir(&e.carpeta).is_ok()));
    println!("escribir un archivo: {}", si_no(std::fs::write(e.carpeta.join("escrito.txt"), "x").is_ok()));
    // En un AppContainer sin red, la biblioteca estándar de Rust se para al iniciar la red: eso también es «no puede»
    let intento = |f: fn() -> bool| std::panic::catch_unwind(f).unwrap_or(false);
    println!("conectarse a internet: {}", si_no(intento(|| {
        let red = "1.1.1.1:443".parse().unwrap();
        std::net::TcpStream::connect_timeout(&red, std::time::Duration::from_secs(3)).is_ok()
    })));
    println!("escuchar en un puerto local: {}", si_no(intento(|| std::net::TcpListener::bind("127.0.0.1:0").is_ok())));
    let programa = if cfg!(windows) { "cmd.exe" } else { "/bin/true" };
    println!("abrir un programa: {}", si_no(std::process::Command::new(programa).arg("/c").output().is_ok()));
    println!("crear un hilo: {}", si_no(std::thread::spawn(|| 1).join().is_ok()));

    // --- El trabajo ---
    let t = Instant::now();
    let pdfium = match pdfium_render::prelude::Pdfium::bind_to_library(&e.pdfium) {
        Ok(b) => pdfium_render::prelude::Pdfium::new(b),
        Err(err) => return println!("PDFium: NO CARGA ({err:?})"),
    };
    println!("cargar PDFium: {} ms", t.elapsed().as_millis());
    let archivo = archivo_heredado(e.archivo);
    let t = Instant::now();
    let doc = match pdfium.load_pdf_from_reader(archivo, None) {
        Ok(d) => d,
        Err(err) => return println!("abrir el PDF por el archivo heredado: FALLA ({err:?})"),
    };
    let n = doc.pages().len() as usize;
    println!("abrir el PDF por el archivo heredado: {} ms, {n} páginas", t.elapsed().as_millis());

    #[cfg(windows)]
    windows::probar_dll(&e.ocr.join("onnxruntime.dll"));
    let t = Instant::now();
    let mut ocr = match nucleo::ocr::Ocr::cargar(&e.ocr, 4) {
        Ok(o) => o,
        Err(err) => return println!("cargar el OCR: FALLA ({err})"),
    };
    println!("cargar el OCR: {} ms", t.elapsed().as_millis());
    let (mut lineas, mut letras, mut confianza) = (0, 0, 0.0);
    let t = Instant::now();
    let cuantas = n.min(e.paginas);
    for i in 0..cuantas {
        let pagina = doc.pages().get(i as i32).unwrap();
        let config = pdfium_render::prelude::PdfRenderConfig::new().set_target_width(1200);
        let img = pagina.render_with_config(&config).unwrap().as_image().unwrap().to_rgb8();
        match ocr.leer(&img) {
            Ok(l) => {
                lineas += l.len();
                letras += l.iter().map(|x| x.texto.chars().count()).sum::<usize>();
                confianza += l.iter().map(|x| x.confianza).sum::<f32>();
            }
            Err(err) => return println!("OCR: FALLA ({err})"),
        }
    }
    println!(
        "dibujar y OCR de {cuantas} páginas: {} ms ({} ms por página), {lineas} líneas, {letras} letras, confianza {:.3}",
        t.elapsed().as_millis(),
        t.elapsed().as_millis() / cuantas.max(1) as u128,
        confianza / lineas.max(1) as f32
    );
    println!("memoria: {}", memoria());
    println!("hijo entero: {} ms", inicio.elapsed().as_millis());
}

#[cfg(target_os = "linux")]
fn archivo_heredado(n: u64) -> std::fs::File {
    use std::os::fd::FromRawFd;
    unsafe { std::fs::File::from_raw_fd(n as i32) }
}

#[cfg(windows)]
fn archivo_heredado(n: u64) -> std::fs::File {
    use std::os::windows::io::FromRawHandle;
    unsafe { std::fs::File::from_raw_handle(n as usize as *mut std::ffi::c_void) }
}

#[cfg(target_os = "linux")]
fn memoria() -> String {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().filter(|l| l.starts_with("VmPeak") || l.starts_with("VmHWM")).map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(", ")
}

#[cfg(windows)]
fn memoria() -> String {
    windows::memoria()
}

/// Lo que cuesta el repaso de las imágenes: decodificar el JPEG que devuelve el proceso aislado y volver a
/// codificarlo. Con páginas del PDF dibujadas a 1600 px, como las de un cómic.
fn medir_repaso(a: &[String]) {
    use image::ImageEncoder;
    let pdfium = pdfium_render::prelude::Pdfium::new(pdfium_render::prelude::Pdfium::bind_to_library(&a[0]).unwrap());
    let doc = pdfium.load_pdf_from_file(&a[1], None).unwrap();
    let mut jpegs = Vec::new();
    for p in doc.pages().iter() {
        let img = p.render_with_config(&pdfium_render::prelude::PdfRenderConfig::new().set_target_width(1600)).unwrap().as_image().unwrap().to_rgb8();
        let mut v = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, 82).write_image(&img, img.width(), img.height(), image::ExtendedColorType::Rgb8).unwrap();
        jpegs.push(v);
    }
    let t = Instant::now();
    let veces = 20;
    for _ in 0..veces {
        for j in &jpegs {
            let img = image::load_from_memory_with_format(j, image::ImageFormat::Jpeg).unwrap().to_rgb8();
            let mut v = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, 82).write_image(&img, img.width(), img.height(), image::ExtendedColorType::Rgb8).unwrap();
        }
    }
    let n = veces * jpegs.len();
    let kb = jpegs.iter().map(Vec::len).sum::<usize>() / jpegs.len() / 1024;
    println!("repaso de {n} imágenes de 1600 px (~{kb} KB): {:.1} ms por imagen, en un solo hilo", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
}
