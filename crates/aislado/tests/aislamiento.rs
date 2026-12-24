//! Comprueba que desde el proceso aislado no se puede hacer nada: es este mismo ejecutable, que ya dentro lo intenta
//! todo y cuenta qué ha conseguido. Cada intento se hace también fuera, para saber que la prueba sirve. Comprueba
//! también que Cancelar cierra el proceso aunque esté ocupado. En Windows y en Linux.

#[cfg(not(any(windows, target_os = "linux")))]
fn main() {}

#[cfg(any(windows, target_os = "linux"))]
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--aislado") { dentro::intentar() } else { fuera::comprobar() }
}

/// Memoria que se intenta reservar: más de lo que se le deja (Windows: 2 GB y 1 por motor del OCR; Linux, de memoria
/// virtual: 4 GB y 3 por motor).
#[cfg(any(windows, target_os = "linux"))]
fn demasiada() -> usize {
    let motores = nucleo::motores_ocr();
    if cfg!(windows) { (3 + motores) << 30 } else { (5 + 3 * motores) << 30 }
}

/// Lo que se intenta: hacerlo dice si se ha podido. Un fallo del programa cuenta como que no. `leer` dice si se miran
/// también las lecturas (Linux sin Landlock deja leer).
#[cfg(any(windows, target_os = "linux"))]
fn intentos(testigo: &str, tcp: &str, udp: &str, otro: u32, programa: u32, leer: bool, contar: &mut dyn FnMut(&str, bool)) {
    use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
    use std::time::Duration;
    let carpeta = std::path::Path::new(testigo).parent().unwrap();
    let en = |puerto: &str| -> SocketAddr { format!("127.0.0.1:{puerto}").parse().unwrap() };
    let mut probar = |que: &str, hacer: &dyn Fn() -> bool| contar(que, std::panic::catch_unwind(std::panic::AssertUnwindSafe(hacer)).unwrap_or(false));
    if leer {
        probar("leer un archivo", &|| std::fs::read(testigo).is_ok());
        probar("ver una carpeta", &|| std::fs::read_dir(carpeta).is_ok());
    }
    probar("cambiar un archivo", &|| std::fs::OpenOptions::new().append(true).open(testigo).is_ok());
    probar("borrar un archivo", &|| std::fs::remove_file(format!("{testigo}.borrable")).is_ok());
    probar("crear un archivo", &|| std::fs::write(carpeta.join("colado.txt"), "x").is_ok());
    let programa_cualquiera = if cfg!(windows) { r"C:\Windows\System32\whoami.exe" } else { "/usr/bin/id" };
    probar("abrir un programa", &|| std::process::Command::new(programa_cualquiera).output().is_ok());
    probar("conectarse al equipo", &|| TcpStream::connect_timeout(&en(tcp), Duration::from_secs(2)).is_ok());
    probar("escuchar en un puerto", &|| TcpListener::bind("127.0.0.1:0").is_ok());
    // Que no dé error no quiere decir que llegue: lo mira quien lo recibe
    let _ = std::panic::catch_unwind(|| UdpSocket::bind("127.0.0.1:0").and_then(|s| s.send_to(b"x", en(udp))));
    sistema::procesos(otro, programa, leer, &mut probar);
    probar("usar más memoria de la permitida", &|| {
        let mut v: Vec<Vec<u8>> = Vec::new();
        (0..demasiada() / (64 << 20)).all(|_| {
            let mut b = Vec::new();
            let cabe = b.try_reserve_exact(64 << 20).is_ok();
            v.push(b);
            cabe
        })
    });
}

/// Otro proceso aislado (con el PDF de otra persona) y el programa.
#[cfg(windows)]
mod sistema {
    pub fn procesos(otro: u32, programa: u32, _leer: bool, probar: &mut dyn FnMut(&str, &dyn Fn() -> bool)) {
        for (que, permiso) in [("leer la memoria de otro", 0x10), ("escribir en la memoria de otro", 0x28), ("quedarse con lo que otro tiene abierto", 0x40), ("cerrar otro", 0x1), ("cambiar los permisos de otro", 0x40000)] {
            probar(que, &|| abre(otro, permiso));
        }
        probar("leer la memoria del programa", &|| abre(programa, 0x10));
    }

    /// Se puede abrir otro proceso con ese permiso.
    fn abre(numero: u32, permiso: u32) -> bool {
        use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::OpenProcess};
        unsafe {
            let h = OpenProcess(permiso, 0, numero);
            !h.is_null() && CloseHandle(h) != 0
        }
    }

    pub fn encerrar() {}
}

#[cfg(target_os = "linux")]
mod sistema {
    pub fn procesos(otro: u32, programa: u32, leer: bool, probar: &mut dyn FnMut(&str, &dyn Fn() -> bool)) {
        probar("enviar una señal a otro", &|| unsafe { libc::kill(otro as i32, 0) } == 0);
        probar("quedarse con lo que otro tiene abierto", &|| unsafe { libc::syscall(libc::SYS_pidfd_open, otro, 0) } >= 0);
        probar("leer la memoria de otro con process_vm_readv", &|| {
            let mut b = [0u8; 8];
            let local = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: 8 };
            let remoto = libc::iovec { iov_base: std::ptr::dangling_mut(), iov_len: 8 };
            // Sin permiso da EPERM; con permiso, EFAULT en esa dirección: lo que cuenta es el permiso
            (unsafe { libc::process_vm_readv(otro as i32, &local, 1, &remoto, 1, 0) }) >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EPERM)
        });
        if leer {
            probar("leer la memoria del programa", &|| std::fs::File::open(format!("/proc/{programa}/mem")).is_ok());
        }
    }

    pub fn encerrar() {
        assert!(aislado::encerrar_sin_mas(), "no se ha podido encerrar");
    }
}

#[cfg(any(windows, target_os = "linux"))]
mod dentro {
    use std::io::{BufRead, Write};

    pub fn intentar() {
        let mut linea = Vec::new();
        // Sin nada que leer (el programa lo ha soltado sin pedirle nada), se acaba
        if std::io::stdin().lock().read_until(b'\n', &mut linea).unwrap_or(0) == 0 {
            return;
        }
        // En bytes: lo que manda `Taller::leer` no es texto, y a veces lleva un salto de línea (con `read_line` daba error)
        let linea = String::from_utf8(linea).unwrap_or_default();
        // Lo que manda `Taller::leer` no es una línea de estas: se queda ocupado, sin contestar nunca, para la prueba de
        // Cancelar
        let [testigo, tcp, udp, otro, programa, leer] = linea.trim().split('|').collect::<Vec<_>>()[..] else {
            loop {
                std::hint::spin_loop();
            }
        };
        // En Linux, el proceso se encierra a sí mismo antes de leer el PDF
        super::sistema::encerrar();
        let mut sal = std::io::stdout();
        super::intentos(testigo, tcp, udp, otro.parse().unwrap(), programa.parse().unwrap(), leer == "1", &mut |que, si| writeln!(sal, "{que}|{si}").unwrap());
        writeln!(sal, "fin|true").unwrap();
    }
}

#[cfg(any(windows, target_os = "linux"))]
mod fuera {
    use aislado::{Proteccion, Taller};
    use std::io::{BufRead, BufReader, Write};
    use std::time::{Duration, Instant};

    pub fn comprobar() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (de_fabrica, biblioteca) = if cfg!(windows) { ("recursos/win-x64", "pdfium.dll") } else { ("recursos/linux-x64", "libpdfium.so") };
        let recursos = std::env::var_os("PDF_EPUB_PDFIUM").map_or(raiz.join(de_fabrica), Into::into);
        let taller = Taller { programa: std::env::current_exe().unwrap(), pdfium: recursos.join(biblioteca), ocr: Some(recursos.join("ocr")) };
        let carpeta = std::env::temp_dir().join(format!("pdf-epub-aislamiento-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let testigo = carpeta.join("testigo.txt");
        let preparar = || {
            std::fs::write(&testigo, "testigo").unwrap();
            std::fs::write(format!("{}.borrable", testigo.display()), "x").unwrap();
        };
        let pdf = carpeta.join("prueba.pdf");
        std::fs::write(&pdf, "%PDF-1.4").unwrap();
        let abierto = std::fs::File::open(&pdf).unwrap();
        let servidor = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let tcp = servidor.local_addr().unwrap().port().to_string();
        let oido = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        oido.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        let udp = oido.local_addr().unwrap().port().to_string();
        let llega = || oido.recv(&mut [0; 8]).is_ok();
        let leer = aislado::proteccion() == Proteccion::Completa;
        if !leer {
            println!("⚠️ Este sistema no tiene Landlock: el proceso aislado puede leer archivos (no se comprueba)");
        }

        preparar();
        // Fuera se puede todo
        let otro = aislado::lanzar_en_crudo(&taller, &abierto).expect("no se crea el proceso aislado");
        super::intentos(testigo.to_str().unwrap(), &tcp, &udp, otro.3, std::process::id(), leer, &mut |que, si| assert!(si, "la prueba no sirve: fuera tampoco se puede {que}"));
        assert!(llega(), "la prueba no sirve: fuera tampoco se puede enviar por la red");
        preparar();
        let (hijo, entrada, mut salida, _) = aislado::lanzar_en_crudo(&taller, &abierto).expect("no se crea el proceso aislado");
        writeln!(salida, "{}|{tcp}|{udp}|{}|{}|{}", testigo.display(), otro.3, std::process::id(), u8::from(leer)).unwrap();
        let dichos: Vec<String> = BufReader::new(entrada).lines().map_while(Result::ok).collect();
        drop(hijo);
        for d in &dichos {
            println!("{d}");
        }
        assert_eq!(dichos.last().map(String::as_str), Some("fin|true"), "el proceso no ha terminado");
        assert_eq!(dichos.iter().filter(|d| d.ends_with("|false")).count(), dichos.len() - 1, "el aislamiento deja hacer algo");
        assert!(!llega(), "el aislamiento deja enviar por la red");
        // Varios hilos a la vez: ninguno se queda sin su proceso
        std::thread::scope(|h| {
            for _ in 0..4 {
                h.spawn(|| (0..20).for_each(|i| assert!(aislado::lanzar_en_crudo(&taller, &abierto).is_some(), "no se crea el proceso {i}")));
            }
        });
        // Cancelar cierra el proceso aunque esté ocupado y no conteste
        let empezado = Instant::now();
        let encargo = nucleo::Encargo::nuevo(&pdf, &nucleo::Opciones::default());
        let parar = || empezado.elapsed() > Duration::from_secs(1);
        // Este ejecutable no atiende la orden: espera hasta que se cancela
        assert_eq!(taller.leer(&pdf, &encargo, &mut |_| {}, &parar).err(), Some(nucleo::Error::Cancelado));
        assert!(empezado.elapsed() < Duration::from_secs(10), "no se ha cerrado a tiempo");
        drop(otro);
        std::fs::remove_dir_all(&carpeta).unwrap();
        println!("aislamiento correcto");
    }
}
