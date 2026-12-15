//! «Conversor PDF a EPUB» en Windows y Linux: la ventana, el menú contextual, el modo en segundo plano y la maqueta.
//!
//! Uso: `pdf-epub-app [--menu] [--subcarpetas | --sin-subcarpetas] [archivo.pdf | carpeta]...`: abre la ventana y,
//! si se le pasan archivos, empieza a convertirlos. Si ya hay una ventana abierta, le pasa los archivos y se cierra.
//! `--menu` es como la llaman el menú contextual y «Abrir con»: con «En segundo plano» en Configuración, convierte
//! sin abrir la ventana, con un icono junto al reloj. `--subcarpetas` y `--sin-subcarpetas` cambian, solo para esos
//! archivos, si se entra en las subcarpetas («Con subcarpetas» y «Solo esta carpeta» del menú contextual).
//!
//! Para la maqueta: `--demo <pantalla>` muestra una pantalla con datos de ejemplo, y `--capturas <carpeta>` guarda
//! una imagen de cada pantalla en claro y en oscuro. El aspecto es el de cada sistema (Fluent en Windows y Linux,
//! Material en Android); para ver en el escritorio cómo queda en Android:
//! `PDF_EPUB_ESTILO=material cargo run -p pdf-epub-app -- --capturas <carpeta>`.

use crate::*;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::rc::Rc;

/// Arranca la app de escritorio (lo llama `main.rs`).
pub fn ejecutar() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let primero = args.first().map(|a| a.to_string_lossy().into_owned());
    // Windows: mientras dure el proceso, el mutex «pdf-epub-app» dice que la app está abierta. El instalador (Inno
    // Setup, AppMutex) lo mira para pedir que se cierre y, al actualizar desde la app, para esperar a que termine
    aislado::avisar(aislado::APP_ABIERTA);
    match primero.as_deref() {
        Some("--capturas") | Some("--demo") => return maqueta(&args),
        Some("-h") | Some("--help") => {
            println!("Uso: pdf-epub-app [--menu] [--subcarpetas | --sin-subcarpetas] [archivo.pdf | carpeta]...");
            return Ok(());
        }
        Some("-V") | Some("--version") => {
            println!("pdf-epub-app {}", nucleo::VERSION);
            return Ok(());
        }
        // Para el desinstalador: quita el menú contextual, «Abrir con», (en Linux) el lanzador del usuario y (en
        // Windows) la identidad del proceso aislado, con sus archivos de trabajo
        Some("--quitar-integracion") => {
            integracion::quitar_todo();
            aislado::quitar_identidad();
            return Ok(());
        }
        // Para el instalador de Windows, al terminar: el menú contextual y «Abrir con» apuntando aquí y, con «sistema»
        // (al instalar o reinstalar, no al actualizar desde la app), la app en el idioma del sistema, aunque antes se
        // hubiera elegido otro en Configuración
        Some("--integrar") => {
            let mut a = ajustes::cargar();
            if args.get(1).is_some_and(|i| i == "sistema") && a.idioma_app != 0 {
                a.idioma_app = 0;
                ajustes::guardar(&a)?;
            }
            integracion::integrar_ya(a.menu_contextual, sistema::idioma_elegido(a.idioma_app))?;
            return Ok(());
        }
        // Para los paquetes .deb y .rpm: el lanzador del sistema
        #[cfg(all(unix, not(target_os = "android")))]
        Some("--lanzador") => {
            let exe = args.get(1).map(|a| a.to_string_lossy().into_owned()).unwrap_or("/usr/bin/pdf-epub-app".into());
            print!("{}", integracion::lanzador_para(&exe));
            return Ok(());
        }
        _ => {}
    }
    let pedido = instancia::Pedido::de_argumentos(&args);

    // Una sola ventana: si ya hay una abierta (o se está abriendo), se le pasan los archivos y esta se cierra
    let Some(principal) = instancia::arrancar(&pedido) else { return Ok(()) };

    // En Linux, el nombre de la app en Wayland y X11 es el de su .desktop: así el escritorio le pone su icono
    #[cfg(all(unix, not(target_os = "android")))]
    if let Err(e) = slint::BackendSelector::new().with_winit_window_attributes_hook(|a| {
        use slint::winit_030::winit::platform::{wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11};
        let a = WindowAttributesExtWayland::with_name(a, "pdf-epub", "pdf-epub");
        WindowAttributesExtX11::with_name(a, "pdf-epub", "pdf-epub")
    }).select() {
        eprintln!("no se puede preparar la ventana: {e}");
    }

    let ventana = Ventana::new()?;
    let a = ajustes::cargar();
    sistema::aplicar_idioma(a.idioma_app);
    ventana.set_ajustes(a);
    leer_tamano_texto(&ventana);
    ventana.set_version(nucleo::VERSION.into());
    ventana.set_en_android(false);
    ventana.set_proteccion(match aislado::proteccion() {
        aislado::Proteccion::Completa => 0,
        aislado::Proteccion::LeeArchivos => 1,
    });

    let trabajo = Rc::new(trabajo::Trabajo::nuevo(&ventana));
    conectar(&ventana, &trabajo);
    // Menú contextual y «Abrir con»: se ponen (o se quitan) según la configuración, con la ruta de este ejecutable
    integracion::aplicar(&ventana);

    // Programa que abre los EPUB, para la ayuda de «Abrir el EPUB» (en Linux, xdg-mime tarda unos milisegundos)
    let debil = ventana.as_weak();
    std::thread::spawn(move || {
        if let Some(programa) = sistema::programa_epub() {
            let _ = debil.upgrade_in_event_loop(move |v| v.global::<Textos>().set_programa_epub(programa.into()));
        }
    });

    // Lo que manden otras ventanas que se abran después: a la cola (y esta ventana delante, salvo en segundo plano)
    let debil = ventana.as_weak();
    instancia::escuchar(move |pedido| {
        let debil = debil.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(v) = debil.upgrade() {
                atender(&v, pedido);
            }
        });
    });

    if let Some(carpeta) = std::env::var_os("PDF_EPUB_AUTOPRUEBA") {
        autoprueba(&ventana, PathBuf::from(carpeta));
    }
    atender(&ventana, pedido);
    slint::run_event_loop_until_quit()?;
    let _ = ventana.hide();
    bandeja::terminar();

    // Al salir: otra ventana ya puede ser la principal, y que no quede ningún EPUB a medias
    instancia::olvidar();
    drop(principal);
    trabajo.esperar(std::time::Duration::from_secs(5));
    // Si se acaba de instalar una versión nueva (Linux), se abre ya, cuando esta ha soltado la ventana principal
    #[cfg(feature = "actualizador")]
    if let Some(app) = actualizaciones::reabrir() {
        actualizaciones::abrir_la_nueva(&app);
    }
    Ok(())
}

/// Lo que pide esta ventana al abrirse o lo que le pasa otra: archivos a la cola y la ventana delante. Si viene del
/// menú contextual o de «Abrir con», con «En segundo plano» en Configuración y sin la ventana a la vista, se
/// convierte con el icono junto al reloj y sin enseñar la ventana.
fn atender(v: &Ventana, pedido: instancia::Pedido) {
    let en_segundo_plano = pedido.desde_menu
        && v.get_ajustes().segundo_plano
        && !pedido.rutas.is_empty()
        && (!v.window().is_visible() || bandeja::activo());
    if en_segundo_plano {
        bandeja::empezar(v);
    } else {
        bandeja::terminar();
        poner_delante(v);
    }
    let subcarpetas = match pedido.subcarpetas {
        None => -1,
        Some(false) => 0,
        Some(true) => 1,
    };
    v.invoke_soltar_rutas(rutas_a_modelo(&pedido.rutas), subcarpetas);
}

fn rutas_a_modelo(rutas: &[PathBuf]) -> slint::ModelRc<slint::SharedString> {
    let v: Vec<slint::SharedString> = rutas.iter().map(|r| r.to_string_lossy().into_owned().into()).collect();
    slint::ModelRc::from(Rc::new(slint::VecModel::from(v)))
}

/// En Windows, el icono de la barra de título y el de la barra de tareas salen del ejecutable (recurso 1, que mete
/// build.rs), con el tamaño justo para la escala de la pantalla: así Windows usa la imagen de 16, 24 o 32 px
/// dibujada para ese tamaño en vez de reducir la grande.
#[cfg(windows)]
fn icono_windows(v: &Ventana) {
    use slint::winit_030::WinitWindowAccessor;
    use slint::winit_030::winit::dpi::PhysicalSize;
    use slint::winit_030::winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use slint::winit_030::winit::window::Icon;
    v.window().with_winit_window(|w| {
        let escala = w.scale_factor();
        let lado = |px: f64| {
            let n = (px * escala).round() as u32;
            Some(PhysicalSize::new(n, n))
        };
        if let Ok(pequeno) = Icon::from_resource(1, lado(16.0)) {
            w.set_window_icon(Some(pequeno));
        }
        if let Ok(grande) = Icon::from_resource(1, lado(32.0)) {
            w.set_taskbar_icon(Some(grande));
        }
    });
}

/// Enseña la ventana y la pone delante (también cuando otra ventana le pasa archivos).
pub fn poner_delante(v: &Ventana) {
    use slint::winit_030::WinitWindowAccessor;
    let _ = v.show();
    #[cfg(windows)]
    icono_windows(v);
    v.window().with_winit_window(|w| {
        w.set_minimized(false);
        w.focus_window();
    });
}

/// Tamaño del texto del sistema: al abrir y cada vez que la ventana vuelve a estar delante, por si se ha cambiado
/// (como hacen el Explorador de Windows y las apps del sistema). La ventana lo aplica si en Configuración está «El del
/// sistema».
fn leer_tamano_texto(v: &Ventana) {
    let t = sistema::tamano_texto();
    v.set_tamano_sistema(t.porcentaje);
    v.set_tamano_ya_aplicado(t.ya_aplicado);
}

/// Eventos de winit: el tamaño del texto del sistema al volver a la ventana, y arrastrar y soltar.
///
/// Archivos y carpetas que se arrastran desde el explorador. La DropArea de Slint 1.19 no los recibe con winit, así
/// que se escuchan los eventos de winit: `HoveredFile` mientras pasan por encima (la zona de Inicio se resalta) y un
/// `DroppedFile` por cada archivo soltado. Los que llegan seguidos se juntan en una sola conversión.
///
/// winit solo da esos eventos en Windows y X11: en Linux con Wayland, el arrastre se escucha aparte
/// (`soltar_wayland`), en cuanto la ventana existe.
fn arrastrar_y_soltar(v: &Ventana, trabajo: &Rc<trabajo::Trabajo>) {
    use slint::winit_030::winit::event::WindowEvent;
    use slint::winit_030::{EventResult, WinitWindowAccessor};
    use std::cell::RefCell;

    let soltados: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let (t, d) = (trabajo.clone(), v.as_weak());
    #[cfg(all(unix, not(target_os = "android")))]
    let wayland_pendiente = std::cell::Cell::new(true);
    v.window().on_winit_window_event(move |_, evento| {
        let Some(v) = d.upgrade() else { return EventResult::Propagate };
        #[cfg(all(unix, not(target_os = "android")))]
        if wayland_pendiente.replace(false) {
            soltar_en_wayland(&v);
        }
        match evento {
            WindowEvent::Focused(true) => leer_tamano_texto(&v),
            WindowEvent::HoveredFile(_) => v.set_arrastrando_archivos(v.get_admite_soltar()),
            WindowEvent::HoveredFileCancelled => v.set_arrastrando_archivos(false),
            WindowEvent::DroppedFile(ruta) => {
                v.set_arrastrando_archivos(false);
                let primero = soltados.borrow().is_empty();
                soltados.borrow_mut().push(ruta.clone());
                if primero {
                    // Los demás archivos del mismo arrastre llegan justo detrás: se espera un momento y van todos juntos
                    let (t, d, soltados) = (t.clone(), d.clone(), soltados.clone());
                    slint::Timer::single_shot(std::time::Duration::from_millis(100), move || {
                        let rutas = std::mem::take(&mut *soltados.borrow_mut());
                        if let Some(v) = d.upgrade()
                            && v.get_admite_soltar()
                        {
                            t.convertir(rutas, &v.get_ajustes());
                        }
                    });
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

/// En Linux con Wayland: arrastrar y soltar con el protocolo de Wayland (en X11 no hace nada: ya lo hace winit).
#[cfg(all(unix, not(target_os = "android")))]
fn soltar_en_wayland(v: &Ventana) {
    use slint::winit_030::WinitWindowAccessor;
    use slint::winit_030::winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    let Some(display) = v.window().with_winit_window(|w| match w.display_handle().map(|h| h.as_raw()) {
        Ok(RawDisplayHandle::Wayland(h)) => Some(h.display.as_ptr()),
        _ => None,
    }).flatten() else {
        return;
    };
    let d = v.as_weak();
    let aviso = move |suceso| {
        let _ = d.upgrade_in_event_loop(move |v| match suceso {
            soltar_wayland::Suceso::Encima(archivos) => v.set_arrastrando_archivos(archivos && v.get_admite_soltar()),
            soltar_wayland::Suceso::Soltados(rutas) => {
                v.set_arrastrando_archivos(false);
                if v.get_admite_soltar() {
                    v.invoke_soltar_rutas(rutas_a_modelo(&rutas), -1);
                }
            }
        });
    };
    // SAFETY: el wl_display es el del bucle de eventos de winit, que dura lo que la app
    unsafe { soltar_wayland::empezar(display, aviso) };
}

/// Conecta los botones y avisos de la ventana con el trabajo de verdad.
fn conectar(v: &Ventana, trabajo: &Rc<trabajo::Trabajo>) {
    // Lo que es igual en Android: cola, Cancelar, Configuración y Resumen. Al cambiar la configuración, además,
    // se ponen o se quitan el menú contextual y «Abrir con»
    comun::conectar(v, trabajo, integracion::aplicar);

    arrastrar_y_soltar(v, trabajo);

    // Elegir PDF… y Elegir carpeta… (diálogos del sistema, sin bloquear la ventana)
    let (t, d) = (trabajo.clone(), v.as_weak());
    v.on_elegir_pdf(move || {
        let (t, d) = (t.clone(), d.clone());
        let v = d.unwrap();
        let textos = v.global::<Textos>();
        let dialogo = rfd::AsyncFileDialog::new()
            .set_title(textos.get_elegir_pdf().as_str())
            .add_filter(textos.get_archivos_pdf().as_str(), &["pdf", "PDF"])
            .set_parent(&v.window().window_handle());
        let _ = slint::spawn_local(async move {
            if let Some(archivos) = dialogo.pick_files().await {
                let v = d.unwrap();
                t.convertir(archivos.iter().map(|a| a.path().to_path_buf()).collect(), &v.get_ajustes());
            }
        });
    });
    let (t, d) = (trabajo.clone(), v.as_weak());
    v.on_elegir_carpeta(move || {
        let (t, d) = (t.clone(), d.clone());
        let v = d.unwrap();
        let dialogo = rfd::AsyncFileDialog::new()
            .set_title(v.global::<Textos>().get_elegir_carpeta().as_str())
            .set_parent(&v.window().window_handle());
        let _ = slint::spawn_local(async move {
            if let Some(carpetas) = dialogo.pick_folders().await {
                let v = d.unwrap();
                t.convertir(carpetas.iter().map(|a| a.path().to_path_buf()).collect(), &v.get_ajustes());
            }
        });
    });

    // Cerrar la ventana durante una conversión: se cancela y se sale cuando no quede nada a medias
    let t = trabajo.clone();
    v.window().on_close_requested(move || {
        if t.ocupado() {
            t.cancelar_y_salir();
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            let _ = slint::quit_event_loop();
            slint::CloseRequestResponse::HideWindow
        }
    });
}

/// Autoprueba (`PDF_EPUB_AUTOPRUEBA=<carpeta>`, para la CI y para comprobar la app sin tocarla): cada medio
/// segundo guarda una captura de la ventana en `<carpeta>/<n>-<pantalla>.png` y, al llegar al Resumen, guarda el
/// resumen en `<carpeta>/resumen.txt` y se cierra.
fn autoprueba(ventana: &Ventana, carpeta: PathBuf) {
    let _ = std::fs::create_dir_all(&carpeta);
    let debil = ventana.as_weak();
    let n = std::cell::Cell::new(0u32);
    let temporizador = slint::Timer::default();
    temporizador.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(500), move || {
        let Some(v) = debil.upgrade() else { return };
        let pantalla = format!("{:?}", v.get_pantalla()).to_lowercase();
        if let Ok(img) = v.window().take_snapshot()
            && let Some(png) = image::RgbaImage::from_raw(img.width(), img.height(), img.as_bytes().to_vec())
        {
            let _ = png.save(carpeta.join(format!("{:03}-{pantalla}.png", n.get())));
        }
        n.set(n.get() + 1);
        if v.get_pantalla() == Pantalla::Resumen {
            let _ = std::fs::write(carpeta.join("resumen.txt"), trabajo::resumen_en_texto(&v));
            let _ = slint::quit_event_loop();
        }
    });
    std::mem::forget(temporizador);
}

/// `--demo` y `--capturas`: la maqueta con datos de ejemplo.
fn maqueta(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let arg = |i: usize| args.get(i).map(|a| a.to_string_lossy().into_owned());
    let ventana = Ventana::new()?;
    ventana.set_version(nucleo::VERSION.into());
    ventana.set_proteccion(0);
    ventana.set_ajustes(ajustes::por_defecto());
    if let Some(idioma) = std::env::var("PDF_EPUB_IDIOMA").ok().filter(|i| ["es", "ca", "en"].contains(&i.as_str())) {
        sistema::aplicar_idioma(match idioma.as_str() { "ca" => 2, "en" => 3, _ => 1 });
    } else {
        sistema::aplicar_idioma(1);
    }
    // PDF_EPUB_TAMANO=150 simula un sistema con el texto al 150 %
    if let Some(n) = std::env::var("PDF_EPUB_TAMANO").ok().and_then(|n| n.parse::<i32>().ok()) {
        ventana.set_tamano_sistema(n.clamp(80, 225));
    }
    // Con el estilo de Android, la maqueta muestra los textos de Android (sin arrastrar ni menú contextual)
    ventana.set_en_android(cfg!(target_os = "android") || demo::ESTILO == "material");
    if arg(0).as_deref() == Some("--capturas") {
        let carpeta = PathBuf::from(arg(1).unwrap_or_else(|| "capturas".into()));
        std::fs::create_dir_all(&carpeta)?;
        demo::capturas(&ventana, carpeta);
    } else {
        demo::preparar(&ventana, &arg(1).unwrap_or_else(|| "inicio".into()));
    }
    ventana.run()?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use i_slint_backend_testing::ElementHandle;
    use slint::platform::{PointerEventButton, WindowEvent};
    use std::cell::Cell;

    /// Un solo clic de ratón (pulsar y soltar) en el centro del control con esa etiqueta.
    fn clic(v: &Ventana, etiqueta: &str) {
        let e = ElementHandle::find_by_accessible_label(v, etiqueta).next().unwrap_or_else(|| panic!("no está: {etiqueta}"));
        let (p, t) = (e.absolute_position(), e.size());
        let position = slint::LogicalPosition::new(p.x + t.width / 2.0, p.y + t.height / 2.0);
        let w = v.window();
        w.dispatch_event(WindowEvent::PointerMoved { position });
        w.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        w.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    }

    /// Los botones de icono responden a un solo clic (antes, el primero solo les daba el foco).
    ///
    /// Buscar controles por su etiqueta necesita la interfaz compilada con información de depuración:
    /// `SLINT_EMIT_DEBUG_INFO=1 cargo test -p pdf-epub-app -- --include-ignored`
    #[test]
    #[ignore = "necesita SLINT_EMIT_DEBUG_INFO=1 al compilar"]
    fn un_clic_basta() {
        i_slint_backend_testing::init_no_event_loop();
        let v = Ventana::new().unwrap();
        sistema::aplicar_idioma(1); // en castellano, sea cual sea el idioma del sistema
        v.show().unwrap();

        assert_eq!(v.get_pantalla(), Pantalla::Inicio);
        clic(&v, "Configuración");
        assert_eq!(v.get_pantalla(), Pantalla::Configuracion);
        // «Acerca de» es un Button normal (no tenía el fallo): se va directamente, para probar su flecha de volver
        v.set_pantalla(Pantalla::Acerca);
        clic(&v, "Volver");
        assert_eq!(v.get_pantalla(), Pantalla::Configuracion);
        clic(&v, "Volver");
        assert_eq!(v.get_pantalla(), Pantalla::Inicio);

        // Resumen: el botón de abrir el EPUB de una fila
        demo::preparar(&v, "resumen");
        let abierto = Rc::new(Cell::new(-1));
        let a = abierto.clone();
        v.on_abrir_epub(move |i| a.set(i));
        clic(&v, "Abrir el EPUB");
        assert_eq!(abierto.get(), 0);
    }

    /// Al dejar el ratón sobre «Abrir el EPUB» sale la ayuda, con el programa que abre los EPUB si se sabe.
    #[test]
    #[ignore = "necesita SLINT_EMIT_DEBUG_INFO=1 al compilar"]
    fn ayuda_al_pasar_el_raton() {
        use i_slint_backend_testing::{ElementHandle, ElementRoot};
        use slint::platform::WindowEvent;
        i_slint_backend_testing::init_no_event_loop();
        let v = Ventana::new().unwrap();
        sistema::aplicar_idioma(1);
        v.show().unwrap();
        v.global::<Textos>().set_programa_epub("Calibre".into());
        demo::preparar(&v, "resumen");

        // El texto de la ayuda, con el nombre del programa
        assert_eq!(
            v.global::<Textos>().get_ayuda_abrir_epub(),
            "Abrir el EPUB con Calibre, el programa predeterminado para leer libros"
        );
        // La ventanita de ayuda (ToolTipImpl) solo existe mientras se ve
        let hay_ayuda = |v: &Ventana| {
            v.root_element()
                .query_descendants()
                .match_predicate(|e| e.id().is_some_and(|id| id.starts_with("ToolTipImpl")))
                .find_first()
                .is_some()
        };
        assert!(!hay_ayuda(&v));
        let boton = ElementHandle::find_by_accessible_label(&v, "Abrir el EPUB").next().expect("no está el botón");
        let (p, t) = (boton.absolute_position(), boton.size());
        let position = slint::LogicalPosition::new(p.x + t.width / 2.0, p.y + t.height / 2.0);
        v.window().dispatch_event(WindowEvent::PointerMoved { position });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(2));
        slint::platform::update_timers_and_animations();
        assert!(hay_ayuda(&v), "no sale la ayuda");
        // Al apartar el ratón, se va
        v.window().dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(5.0, 5.0) });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        slint::platform::update_timers_and_animations();
        assert!(!hay_ayuda(&v), "la ayuda no se va");

    }

    /// RePág y AvPág desplazan una página la pantalla que tiene desplazamiento (aquí, Configuración), sin pasarse
    /// de arriba ni de abajo.
    #[test]
    #[ignore = "necesita SLINT_EMIT_DEBUG_INFO=1 al compilar"]
    fn repag_y_avpag() {
        use slint::platform::Key;
        i_slint_backend_testing::init_no_event_loop();
        let v = Ventana::new().unwrap();
        sistema::aplicar_idioma(1);
        v.window().set_size(slint::LogicalSize::new(800.0, 500.0));
        v.show().unwrap();
        clic(&v, "Configuración");
        assert_eq!(v.get_pantalla(), Pantalla::Configuracion);

        // Altura en la ventana del primer control con esa etiqueta, si se ve (lo que queda fuera no se encuentra)
        let altura = |v: &Ventana, etiqueta: &str| {
            ElementHandle::find_by_accessible_label(v, etiqueta).next().map(|e| e.absolute_position().y)
        };
        let tecla = |v: &Ventana, k: Key| {
            v.window().dispatch_event(WindowEvent::KeyPressed { text: k.into() });
            v.window().dispatch_event(WindowEvent::KeyReleased { text: k.into() });
        };
        let arriba = altura(&v, "Conversión").expect("no se ve el principio");
        assert!(altura(&v, "Acerca de").is_none(), "la ventana de prueba es tan alta que no hay nada que desplazar");
        tecla(&v, Key::PageUp);
        assert_eq!(altura(&v, "Conversión"), Some(arriba), "RePág arriba del todo no debe mover nada");
        tecla(&v, Key::PageDown);
        assert!(altura(&v, "Conversión").is_none(), "AvPág no ha bajado una página");
        // Muchas veces: llega al final («Acerca de») y se queda ahí, sin pasarse
        for _ in 0..20 {
            tecla(&v, Key::PageDown);
        }
        let fin = altura(&v, "Acerca de").expect("AvPág no llega al final");
        tecla(&v, Key::PageDown);
        assert_eq!(altura(&v, "Acerca de"), Some(fin), "AvPág se pasa del final");
        // Y vuelve arriba del todo
        for _ in 0..20 {
            tecla(&v, Key::PageUp);
        }
        assert_eq!(altura(&v, "Conversión"), Some(arriba), "RePág no vuelve arriba del todo");
    }
}
