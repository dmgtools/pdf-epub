//! Comprueba en Windows que desde el proceso aislado no se puede hacer nada: es este mismo ejecutable, que ya dentro lo
//! intenta todo y cuenta qué ha conseguido. Cada intento se hace también fuera, para saber que la prueba sirve.
//! Comprueba también que Cancelar cierra el proceso aunque esté ocupado.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--aislado") { dentro::intentar() } else { fuera::comprobar() }
}

/// Memoria que se intenta usar: 1 GB más de lo que se le deja.
#[cfg(windows)]
fn demasiada() -> usize {
    (3 + nucleo::motores_ocr()) << 30
}

/// Lo que se intenta: hacerlo dice si se ha podido. Un fallo del programa cuenta como que no.
#[cfg(windows)]
fn intentos(testigo: &str, tcp: &str, udp: &str, otro: u32, programa: u32, contar: &mut dyn FnMut(&str, bool)) {
    use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
    use std::time::Duration;
    let carpeta = std::path::Path::new(testigo).parent().unwrap();
    let en = |puerto: &str| -> SocketAddr { format!("127.0.0.1:{puerto}").parse().unwrap() };
    let mut probar = |que: &str, hacer: &dyn Fn() -> bool| contar(que, std::panic::catch_unwind(std::panic::AssertUnwindSafe(hacer)).unwrap_or(false));
    probar("leer un archivo", &|| std::fs::read(testigo).is_ok());
    probar("cambiar un archivo", &|| std::fs::OpenOptions::new().append(true).open(testigo).is_ok());
    probar("borrar un archivo", &|| std::fs::remove_file(format!("{testigo}.borrable")).is_ok());
    probar("crear un archivo", &|| std::fs::write(carpeta.join("colado.txt"), "x").is_ok());
    probar("ver una carpeta", &|| std::fs::read_dir(carpeta).is_ok());
    probar("abrir un programa", &|| std::process::Command::new(r"C:\Windows\System32\whoami.exe").output().is_ok());
    probar("conectarse al equipo", &|| TcpStream::connect_timeout(&en(tcp), Duration::from_secs(2)).is_ok());
    probar("escuchar en un puerto", &|| TcpListener::bind("127.0.0.1:0").is_ok());
    // Que no dé error no quiere decir que llegue: lo mira quien lo recibe
    let _ = std::panic::catch_unwind(|| UdpSocket::bind("127.0.0.1:0").and_then(|s| s.send_to(b"x", en(udp))));
    // Otro proceso aislado, con el PDF de otra persona
    for (que, permiso) in [("leer la memoria de otro", 0x10), ("escribir en la memoria de otro", 0x28), ("quedarse con lo que otro tiene abierto", 0x40), ("cerrar otro", 0x1), ("cambiar los permisos de otro", 0x40000)] {
        probar(que, &|| abre(otro, permiso));
    }
    probar("leer la memoria del programa", &|| abre(programa, 0x10));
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

/// Se puede abrir otro proceso con ese permiso.
#[cfg(windows)]
fn abre(numero: u32, permiso: u32) -> bool {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::OpenProcess};
    unsafe {
        let h = OpenProcess(permiso, 0, numero);
        !h.is_null() && CloseHandle(h) != 0
    }
}

#[cfg(windows)]
mod dentro {
    use std::io::{BufRead, Write};

    pub fn intentar() {
        let mut linea = String::new();
        let _ = std::io::stdin().lock().read_line(&mut linea);
        // Lo que manda `Taller::leer` no es una línea de estas: se queda ocupado, sin contestar nunca, para la prueba de
        // Cancelar
        let [testigo, tcp, udp, otro, programa] = linea.trim().split('|').collect::<Vec<_>>()[..] else {
            loop {
                std::hint::spin_loop();
            }
        };
        let mut sal = std::io::stdout();
        super::intentos(testigo, tcp, udp, otro.parse().unwrap(), programa.parse().unwrap(), &mut |que, si| writeln!(sal, "{que}|{si}").unwrap());
        writeln!(sal, "fin|true").unwrap();
    }
}

#[cfg(windows)]
mod fuera {
    use aislado::Taller;
    use std::io::{BufRead, BufReader, Write};
    use std::time::{Duration, Instant};

    pub fn comprobar() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let recursos = std::env::var_os("PDF_EPUB_PDFIUM").map_or(raiz.join("recursos/win-x64"), Into::into);
        let taller = Taller { programa: std::env::current_exe().unwrap(), pdfium: recursos.join("pdfium.dll"), ocr: Some(recursos.join("ocr")) };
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

        preparar();
        // Fuera se puede todo
        let otro = aislado::lanzar_en_crudo(&taller, &abierto).expect("no se crea el proceso aislado");
        super::intentos(testigo.to_str().unwrap(), &tcp, &udp, otro.3, std::process::id(), &mut |que, si| assert!(si, "la prueba no sirve: fuera tampoco se puede {que}"));
        assert!(llega(), "la prueba no sirve: fuera tampoco se puede enviar por la red");
        preparar();
        let (hijo, entrada, mut salida, _) = aislado::lanzar_en_crudo(&taller, &abierto).expect("no se crea el proceso aislado");
        writeln!(salida, "{}|{tcp}|{udp}|{}|{}", testigo.display(), otro.3, std::process::id()).unwrap();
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
