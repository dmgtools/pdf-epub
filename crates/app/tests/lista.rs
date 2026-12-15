//! La ventana sin pantalla, de soltar los PDF a «Ya convertidos»: la lista previa (lo que se sabe de cada PDF, la
//! contraseña, la compartida, la configuración que cambia), la conversión, lo que llega mientras tanto y el resumen.
//! Cada PDF se lee en un proceso aislado de verdad (el ejecutable de la app), con el PDFium y el OCR de
//! `recursos/` (`herramientas/recursos.sh`). Con `CAPTURAS=<carpeta>`, guarda además las imágenes.

use pdf_epub_app::{EstadoArchivo, Pantalla, Ventana, ajustes, pruebas};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{EventLoopProxy, Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, EventLoopError, Model, PhysicalSize, PlatformError, Rgb8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

type Encargo = Box<dyn FnOnce() + Send>;

/// Lo que mandan los otros hilos, para hacerlo en este.
struct Buzon(Sender<Encargo>);

impl EventLoopProxy for Buzon {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(&self, e: Encargo) -> Result<(), EventLoopError> {
        self.0.send(e).map_err(|_| EventLoopError::EventLoopTerminated)
    }
}

struct SinPantalla(Rc<RefCell<Option<Rc<MinimalSoftwareWindow>>>>, Sender<Encargo>);

impl Platform for SinPantalla {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        *self.0.borrow_mut() = Some(w.clone());
        Ok(w)
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Buzon(self.1.clone())))
    }
}

struct Prueba {
    v: Ventana,
    ventana: Rc<MinimalSoftwareWindow>,
    encargos: Receiver<Encargo>,
}

impl Prueba {
    fn captura(&self, nombre: &str) {
        let Some(d) = std::env::var_os("CAPTURAS") else { return };
        let (ancho, alto) = (self.ventana.size().width, self.ventana.size().height);
        let mut b = SharedPixelBuffer::<Rgb8Pixel>::new(ancho, alto);
        slint::platform::update_timers_and_animations();
        self.ventana.request_redraw();
        self.ventana.draw_if_needed(|r| {
            r.render(b.make_mut_slice(), ancho as usize);
        });
        image::save_buffer(PathBuf::from(d).join(format!("{nombre}.png")), b.as_bytes(), ancho, alto, image::ColorType::Rgb8)
            .unwrap();
    }

    /// Hace lo que mandan los hilos hasta que se cumple algo.
    fn esperar(&self, que: &str, hasta: impl Fn(&Ventana) -> bool) {
        let empezado = Instant::now();
        while !hasta(&self.v) {
            assert!(empezado.elapsed() < Duration::from_secs(180), "no llega: {que}");
            if let Ok(e) = self.encargos.recv_timeout(Duration::from_millis(20)) {
                e();
            }
            slint::platform::update_timers_and_animations();
        }
    }

    /// Espera a que la lista tenga `filas` y esté revisada.
    fn revisada(&self, filas: usize) {
        self.esperar("la revisión", |v| {
            v.get_pantalla() == Pantalla::Lista && v.get_lista().row_count() == filas && v.get_revisando() == 0
        });
    }

    fn fila(&self, nombre: &str) -> (i32, pdf_epub_app::Archivo) {
        let m = self.v.get_lista();
        let i = (0..m.row_count()).find(|i| m.row_data(*i).unwrap().nombre == nombre).unwrap_or_else(|| panic!("falta {nombre}"));
        (i as i32, m.row_data(i).unwrap())
    }

    fn estado(&self, nombre: &str) -> EstadoArchivo {
        self.fila(nombre).1.estado
    }

    fn ajustar(&self, cambiar: impl FnOnce(&mut pdf_epub_app::Ajustes)) {
        let mut a = self.v.get_ajustes();
        cambiar(&mut a);
        self.v.set_ajustes(a);
        self.v.invoke_ajustes_cambiados();
    }
}

#[test]
fn de_soltarlos_a_ya_convertidos() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let recursos = raiz.join("recursos").join(if cfg!(windows) { "win-x64" } else { "linux-x64" });
    let pdfium = recursos.join(if cfg!(windows) { "pdfium.dll" } else { "libpdfium.so" });
    assert!(pdfium.is_file(), "falta PDFium: herramientas/recursos.sh {}", recursos.file_name().unwrap().display());
    let carpeta = std::env::temp_dir().join(format!("pdf-epub-lista-{}", std::process::id()));
    let (pdfs, sub, config) = (carpeta.join("pdf"), carpeta.join("pdf").join("sub"), carpeta.join("config"));
    for d in [&sub, &config] {
        std::fs::create_dir_all(d).unwrap();
    }
    // SAFETY: es la única prueba de este ejecutable y aún no hay otros hilos que lean variables
    unsafe { std::env::set_var(if cfg!(windows) { "APPDATA" } else { "XDG_CONFIG_HOME" }, &config) };
    for n in ["quijote", "quijote-escaneado", "quijote-protegido"] {
        std::fs::copy(raiz.join(format!("tests/corpus/{n}.pdf")), pdfs.join(format!("{n}.pdf"))).unwrap();
    }
    std::fs::write(pdfs.join("falso.pdf"), "MZ").unwrap();
    // Otros con la misma contraseña: uno en la lista y otros que llegan después
    let protegido = raiz.join("tests/corpus/quijote-protegido.pdf");
    std::fs::copy(&protegido, sub.join("protegido-2.pdf")).unwrap();
    let (tercero, cuarto) = (carpeta.join("protegido-3.pdf"), carpeta.join("protegido-4.pdf"));
    std::fs::copy(&protegido, &tercero).unwrap();
    std::fs::copy(&protegido, &cuarto).unwrap();
    // Uno que ya tiene su EPUB
    std::fs::write(pdfs.join("quijote.epub"), "el de antes").unwrap();

    let ventana = Rc::new(RefCell::new(None));
    let (mandar, encargos) = channel();
    slint::platform::set_platform(Box::new(SinPantalla(ventana.clone(), mandar))).unwrap();
    let v = Ventana::new().unwrap();
    v.set_ajustes(ajustes::por_defecto());
    let ocr = recursos.join("ocr");
    let taller = aislado::Taller {
        programa: env!("CARGO_BIN_EXE_pdf-epub-app").into(),
        pdfium,
        ocr: ocr.is_dir().then_some(ocr),
    };
    let control = pruebas::preparar(&v, taller);
    let ventana = ventana.borrow().clone().unwrap();
    ventana.set_size(PhysicalSize::new(760, 600));
    v.show().unwrap();
    v.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
    let p = Prueba { v, ventana, encargos };

    // Una carpeta sin PDF: lo dice Inicio
    control.anadir(&p.v, vec![config.clone()]);
    p.esperar("el aviso", |v| !v.get_mensaje_inicio().is_empty());
    assert_eq!(p.v.get_pantalla(), Pantalla::Inicio);

    // La carpeta entera, y otra vez uno de los suyos: no se repite
    control.anadir(&p.v, vec![pdfs.clone()]);
    p.revisada(5);
    control.anadir(&p.v, vec![pdfs.join("quijote-escaneado.pdf")]);
    p.revisada(5);
    assert_eq!(p.v.get_mensaje_inicio(), "");
    let quijote = p.fila("quijote.pdf").1;
    assert_eq!((quijote.estado, quijote.paginas, quijote.idioma.as_str(), quijote.ya_tiene), (EstadoArchivo::YaExistia, 5, "es", 1));
    let escaneado = p.fila("quijote-escaneado.pdf").1;
    assert_eq!((escaneado.estado, escaneado.escaneadas, escaneado.ocr), (EstadoArchivo::Escaneado, 5, true));
    assert_eq!(p.estado("quijote-protegido.pdf"), EstadoArchivo::Protegido);
    assert_eq!(p.estado("protegido-2.pdf"), EstadoArchivo::Protegido);
    assert_eq!(p.estado("falso.pdf"), EstadoArchivo::Error);
    assert_eq!((p.v.get_convertibles(), p.v.get_protegidos()), (1, 2));
    p.captura("l1-lista");

    // La configuración cambia la lista: «Si existe: sustituirlo» y el modo «páginas como imagen»
    p.ajustar(|a| a.si_existe = 1);
    assert_eq!((p.estado("quijote.pdf"), p.fila("quijote.pdf").1.ya_tiene), (EstadoArchivo::ConTexto, 2));
    p.ajustar(|a| a.modo = 2);
    assert_eq!(p.estado("quijote.pdf"), EstadoArchivo::ComoImagenes);
    p.ajustar(|a| a.modo = 0);
    // Sin OCR, el escaneado se revisa otra vez (y en automático, casi sin texto, va como imágenes)
    p.ajustar(|a| a.ocr = 1);
    p.revisada(5);
    assert_eq!(p.estado("quijote-escaneado.pdf"), EstadoArchivo::ComoImagenes);
    p.ajustar(|a| a.ocr = 0);
    p.revisada(5);
    assert_eq!(p.estado("quijote-escaneado.pdf"), EstadoArchivo::Escaneado);

    // Una contraseña mala: se dice, y no se prueba en el otro
    let (i, _) = p.fila("quijote-protegido.pdf");
    p.v.invoke_dar_clave(i, "otra".into(), true);
    p.revisada(5);
    let f = p.fila("quijote-protegido.pdf").1;
    assert_eq!((f.estado, f.clave_mala), (EstadoArchivo::Protegido, true));
    assert!(!p.fila("protegido-2.pdf").1.clave_mala);
    p.captura("l2-clave-mala");
    // La buena, solo para el suyo
    p.v.invoke_dar_clave(i, "inventada".into(), false);
    p.revisada(5);
    let f = p.fila("quijote-protegido.pdf").1;
    assert_eq!((f.estado, f.con_clave, f.clave_mala), (EstadoArchivo::ConTexto, true, false));
    assert_eq!(p.estado("protegido-2.pdf"), EstadoArchivo::Protegido);
    // Uno que llega después: sin contraseña compartida, sigue protegido
    control.anadir(&p.v, vec![tercero.clone()]);
    p.revisada(6);
    assert_eq!(p.estado("protegido-3.pdf"), EstadoArchivo::Protegido);
    // Con «Probar también en los demás»: vale para todos, también para los que lleguen
    let (i, _) = p.fila("protegido-2.pdf");
    p.v.invoke_dar_clave(i, "inventada".into(), true);
    p.revisada(6);
    assert_eq!((p.estado("protegido-2.pdf"), p.estado("protegido-3.pdf")), (EstadoArchivo::ConTexto, EstadoArchivo::ConTexto));
    control.anadir(&p.v, vec![cuarto.clone()]);
    p.revisada(7);
    assert_eq!(p.estado("protegido-4.pdf"), EstadoArchivo::ConTexto);
    p.captura("l3-con-clave");

    // Quitar: el falso y dos de los protegidos
    for n in ["falso.pdf", "protegido-3.pdf", "protegido-4.pdf"] {
        p.v.invoke_quitar(p.fila(n).0);
    }
    assert_eq!((p.v.get_lista().row_count(), p.v.get_convertibles()), (4, 4));

    // Convertir; lo que llega mientras tanto espera
    p.v.invoke_convertir();
    assert_eq!(p.v.get_pantalla(), Pantalla::Convirtiendo);
    control.anadir(&p.v, vec![tercero.clone()]);
    p.esperar("el que espera", |v| v.get_esperando() == 1);
    p.esperar("el resumen", |v| v.get_pantalla() == Pantalla::Resumen);
    let r = p.v.get_recuento();
    assert_eq!((r.convertidos + r.revisar_ocr, r.errores, r.protegidos), (4, 0, 0), "{:?}", p.v.get_resultado().iter().map(|a| a.detalle_error).collect::<Vec<_>>());
    assert_eq!((p.v.get_guardados(), p.v.get_carpetas_guardados(), p.v.get_carpeta_guardados().as_str()), (4, 2, "pdf"));
    assert!(std::fs::read(pdfs.join("quijote.epub")).unwrap().starts_with(b"PK"), "no se ha sustituido");
    assert!(pdfs.join("quijote-protegido.epub").is_file() && sub.join("protegido-2.epub").is_file());
    p.captura("l4-resumen");

    // «Seguir con los que esperan»: a una lista nueva, sin la contraseña de antes
    p.v.invoke_seguir_esperando();
    p.revisada(1);
    assert_eq!((p.estado("protegido-3.pdf"), p.v.get_esperando()), (EstadoArchivo::Protegido, 0));
    p.v.invoke_descartar_lista();
    assert_eq!((p.v.get_pantalla(), p.v.get_lista().row_count()), (Pantalla::Inicio, 0));

    // «Ya convertidos»: los cuatro, el último arriba
    assert_eq!(p.v.get_convertidos().row_count(), 4);
    p.v.set_pantalla(Pantalla::Convertidos);
    p.captura("l5-ya-convertidos");

    let _ = std::fs::remove_dir_all(&carpeta);
}
