//! El lado de Rust del prototipo: lo que hace el servicio aislado. Solo devuelve números, nunca texto del PDF.

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jint, jstring};
use std::fmt::Write;
use std::os::fd::FromRawFd;
use std::time::Instant;

fn archivo(fd: jint) -> std::fs::File {
    unsafe { std::fs::File::from_raw_fd(fd) }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_danimagan_prototipoaislado_Aislado_trabajar<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    pdf: jint,
    det: jint,
    secreto: JString<'a>,
) -> jstring {
    let secreto: String = env.get_string(&secreto).map(Into::into).unwrap_or_default();
    let mut r = String::new();
    let si_no = |puede: bool| if puede { "PUEDE" } else { "no puede" };
    let _ = writeln!(r, "uid {} pid {}", unsafe { libc::getuid() }, std::process::id());
    let _ = writeln!(r, "leer un archivo del usuario: {}", si_no(std::fs::read(&secreto).is_ok()));
    let _ = writeln!(r, "listar Download: {}", si_no(std::fs::read_dir("/sdcard/Download").is_ok()));
    let _ = writeln!(r, "escribir en Download: {}", si_no(std::fs::write("/sdcard/Download/escrito-desde-aislado.txt", "x").is_ok()));
    let _ = writeln!(r, "escribir en /data/local/tmp: {}", si_no(std::fs::write("/data/local/tmp/escrito-desde-aislado.txt", "x").is_ok()));
    let red = "1.1.1.1:443".parse().unwrap();
    let _ = writeln!(r, "conectarse a internet: {}", si_no(std::net::TcpStream::connect_timeout(&red, std::time::Duration::from_secs(3)).is_ok()));
    let _ = writeln!(r, "abrir un programa: {}", si_no(std::process::Command::new("/system/bin/ls").output().is_ok()));

    // Fase 3: el encierro de la app (seccomp, a todos los hilos), y otra vez
    let _ = writeln!(r, "-- encerrar con seccomp: {}", if aislado::encerrar_sin_mas() { "bien" } else { "FALLA" });
    let _ = writeln!(r, "abrir un programa: {}", si_no(std::process::Command::new("/system/bin/ls").output().is_ok()));
    let _ = writeln!(r, "fork: {}", si_no({
        let p = unsafe { libc::fork() };
        if p == 0 { unsafe { libc::_exit(0) } }
        p > 0
    }));
    let _ = writeln!(r, "crear un socket: {}", si_no(unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) } >= 0));
    let _ = writeln!(r, "conectarse a internet: {}", si_no(std::net::TcpStream::connect_timeout(&red, std::time::Duration::from_secs(3)).is_ok()));
    let _ = writeln!(r, "señal a otro proceso (1): {}", si_no(unsafe { libc::kill(1, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EPERM)));
    let _ = writeln!(r, "abrir para escribir /proc/self/comm: {}", si_no(std::fs::OpenOptions::new().write(true).open("/proc/self/comm").is_ok()));
    let hilo = std::thread::spawn(|| std::process::Command::new("/system/bin/ls").output().is_ok()).join().unwrap_or(false);
    let _ = writeln!(r, "abrir un programa desde otro hilo: {}", si_no(hilo));

    let t = Instant::now();
    let pdfium = match pdfium_render::prelude::Pdfium::bind_to_system_library() {
        Ok(b) => pdfium_render::prelude::Pdfium::new(b),
        Err(e) => {
            let _ = writeln!(r, "PDFium: NO CARGA ({e:?})");
            return env.new_string(r).unwrap().into_raw();
        }
    };
    let _ = writeln!(r, "cargar PDFium: {} ms", t.elapsed().as_millis());
    match pdfium.load_pdf_from_reader(archivo(pdf), None) {
        Ok(doc) => {
            let n = doc.pages().len();
            let t = Instant::now();
            let config = pdfium_render::prelude::PdfRenderConfig::new().set_target_width(1200);
            let ok = doc.pages().get(0).ok().and_then(|p| p.render_with_config(&config).ok().map(|b| b.width()));
            let _ = writeln!(r, "abrir el PDF por el descriptor: {n} páginas; dibujar la primera: {:?} px, {} ms", ok, t.elapsed().as_millis());
        }
        Err(e) => {
            let _ = writeln!(r, "abrir el PDF por el descriptor: FALLA ({e:?})");
        }
    }

    let t = Instant::now();
    let entorno = ort::init_from("libonnxruntime.so").map_err(|e| e.to_string()).and_then(|b| b.with_name("prototipo").build().map_err(|e| e.to_string()));
    match entorno {
        Ok(entorno) => {
            let _ = writeln!(r, "cargar ONNX Runtime: {} ms", t.elapsed().as_millis());
            let mut bytes = Vec::new();
            let _ = std::io::Read::read_to_end(&mut archivo(det), &mut bytes);
            let t = Instant::now();
            let s = ort::session::Session::builder(&entorno).and_then(|mut b| b.commit_from_memory(&bytes));
            let _ = writeln!(r, "modelo de detección ({} KB) desde el descriptor: {} ({} ms)", bytes.len() >> 10, if s.is_ok() { "bien".to_string() } else { format!("FALLA {:?}", s.err()) }, t.elapsed().as_millis());
        }
        Err(e) => {
            let _ = writeln!(r, "cargar ONNX Runtime: FALLA ({e})");
        }
    }
    env.new_string(r).unwrap().into_raw()
}

/// Para probar qué pasa si el proceso aislado se cuelga.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_danimagan_prototipoaislado_Aislado_colgarse<'a>(_: JNIEnv<'a>, _: JClass<'a>) {
    #[allow(clippy::empty_loop)]
    loop {
        std::hint::spin_loop();
    }
}
