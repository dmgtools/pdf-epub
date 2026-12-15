//! La conversión de verdad: lo que se suelta o se elige va primero a la lista previa, donde cada PDF se revisa en un
//! proceso aislado (unos pocos a la vez); al pulsar «Convertir», un hilo convierte los que se pueden, y la ventana lo
//! muestra mientras (Convirtiendo) y al terminar (Resumen).
//!
//! Los hilos no tocan la interfaz: mandan avisos al hilo de la ventana con `invoke_from_event_loop`, en orden. Todo
//! lo de la ventana vive en `TANDA`, solo en ese hilo. Las contraseñas solo están en memoria y se olvidan en cuanto
//! la lista se convierte o se descarta.

use crate::{Archivo, EstadoArchivo, Fase, Motivo, Pantalla, Recuento, Textos, Ventana, ajustes, sistema};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// Cuántos PDF se revisan a la vez (cada uno en su proceso aislado). En el móvil, menos: cada uno ocupa memoria.
const REVISORES: usize = if cfg!(target_os = "android") { 2 } else { 3 };
/// Lo más que puede tardar la revisión de un PDF: si no, es que algo va mal (o es malicioso).
const MAXIMO_REVISION: Duration = Duration::from_secs(10 * 60);

/// Lo que la ventana pide al hilo de conversión: los PDF de la lista, cada uno con sus opciones.
enum Orden {
    Convertir(Vec<(PathBuf, nucleo::Opciones)>),
}

/// Un PDF que revisar. `tanda` es la de la lista: si la lista se descarta, la revisión se para.
struct Revision {
    id: u64,
    ruta: PathBuf,
    op: nucleo::Opciones,
    tanda: u64,
}

/// Lo que los hilos cuentan a la ventana.
enum Aviso {
    /// PDF que se añaden a la lista (o que esperan, si se está convirtiendo), en orden.
    Nuevos(Vec<PathBuf>),
    /// En lo que se ha soltado o elegido no hay ningún PDF.
    NingunPdf,
    Revisado { id: u64, resultado: Result<nucleo::Diagnostico, nucleo::Error> },
    Empieza(usize),
    Paso { i: usize, fase: Fase, pagina: usize, de: usize },
    Termina { i: usize, estado: nucleo::Estado },
    /// La conversión ha terminado (o se ha cancelado).
    Fin { cancelado: bool },
}

/// Un PDF de la lista previa.
struct Entrada {
    ruta: PathBuf,
    bytes: u64,
    /// La última revisión pedida (0: no se ha pedido, porque pasa el límite de tamaño): el resultado de otra se ignora.
    revision: u64,
    /// `None` mientras se revisa (o si no se ha pedido).
    diagnostico: Option<Result<nucleo::Diagnostico, nucleo::Error>>,
    /// Con qué OCR se ha revisado: si cambia, se revisa otra vez.
    ocr: bool,
    clave: Option<String>,
    /// La contraseña la ha escrito para este PDF (si no, es la compartida): si es mala, se dice.
    clave_propia: bool,
    /// «Probar también en los demás PDF protegidos»
    compartir: bool,
    clave_mala: bool,
    /// «Convertir igualmente»: sin el límite de páginas ni el de tamaño (el de tiempo sigue).
    sin_limites: bool,
}

/// Lo que se está revisando o convirtiendo, visto desde la ventana.
struct Tanda {
    ventana: slint::Weak<Ventana>,

    // Lista previa
    lista: Vec<Entrada>,
    filas: Rc<VecModel<Archivo>>,
    /// La contraseña buena que se prueba en los demás protegidos (y en los que lleguen después).
    clave_compartida: Option<String>,
    revisiones: mpsc::Sender<Revision>,
    /// Cambia al descartar o convertir la lista: las revisiones de antes se paran.
    tanda_lista: Arc<AtomicU64>,
    siguiente_revision: u64,
    /// Lo que ha llegado durante una conversión: espera a que termine.
    esperando: Vec<PathBuf>,
    /// «Ya convertidos»: los EPUB guardados desde que se abrió la app (el más nuevo, arriba).
    convertidos: Rc<VecModel<Archivo>>,
    rutas_convertidos: Vec<PathBuf>,

    // Conversión
    activa: bool,
    cola: Rc<VecModel<Archivo>>,
    rutas: Vec<PathBuf>,
    destinos: Vec<Option<PathBuf>>,
    hechos: usize,
    inicio: Instant,
    /// Filas del resumen (índices en `cola`) y las que se ven con el filtro puesto.
    resumen: Vec<usize>,
    mostrados: Vec<usize>,
    /// La ventana se ha cerrado durante la conversión: se sale al terminar de cancelar.
    salir_al_terminar: bool,
    /// Tandas terminadas desde que se abrió la app
    terminadas: u32,
}

thread_local! {
    static TANDA: RefCell<Option<Tanda>> = const { RefCell::new(None) };
}

/// Los hilos de revisión y de conversión, y cómo hablarles.
pub struct Trabajo {
    ordenes: mpsc::Sender<Orden>,
    expandir: mpsc::Sender<(Vec<PathBuf>, bool)>,
    cancelado: Arc<AtomicBool>,
    ocupado: Arc<AtomicBool>,
}

impl Trabajo {
    /// Arranca los hilos (PDFium se carga en cada proceso aislado, cuando hace falta).
    pub fn nuevo(ventana: &Ventana) -> Trabajo {
        let cola = Rc::new(VecModel::<Archivo>::default());
        let filas = Rc::new(VecModel::<Archivo>::default());
        let convertidos = Rc::new(VecModel::<Archivo>::default());
        ventana.set_cola(ModelRc::from(cola.clone()));
        ventana.set_lista(ModelRc::from(filas.clone()));
        ventana.set_convertidos(ModelRc::from(convertidos.clone()));

        // Revisores: varios hilos que toman las revisiones de la misma fila
        let (revisiones, pendientes) = mpsc::channel::<Revision>();
        let pendientes = Arc::new(Mutex::new(pendientes));
        let tanda_lista = Arc::new(AtomicU64::new(1));
        for n in 0..REVISORES {
            let (p, t) = (pendientes.clone(), tanda_lista.clone());
            std::thread::Builder::new()
                .name(format!("revision-{n}"))
                .spawn(move || revisar(&p, &t))
                .expect("no se puede crear el hilo de revisión");
        }

        TANDA.with(|t| {
            *t.borrow_mut() = Some(Tanda {
                ventana: ventana.as_weak(),
                lista: Vec::new(),
                filas,
                clave_compartida: None,
                revisiones,
                tanda_lista,
                siguiente_revision: 1,
                esperando: Vec::new(),
                convertidos,
                rutas_convertidos: Vec::new(),
                activa: false,
                cola,
                rutas: Vec::new(),
                destinos: Vec::new(),
                hechos: 0,
                inicio: Instant::now(),
                resumen: Vec::new(),
                mostrados: Vec::new(),
                salir_al_terminar: false,
                terminadas: 0,
            })
        });

        // Lo soltado o elegido se convierte en la lista de PDF en otro hilo (una carpeta grande tarda)
        let (expandir, pedidos) = mpsc::channel::<(Vec<PathBuf>, bool)>();
        std::thread::Builder::new()
            .name("expandir".into())
            .spawn(move || {
                while let Ok((rutas, subcarpetas)) = pedidos.recv() {
                    let pdfs = nucleo::expandir(&rutas, subcarpetas);
                    avisar(if pdfs.is_empty() { Aviso::NingunPdf } else { Aviso::Nuevos(pdfs) });
                }
            })
            .expect("no se puede crear el hilo de las carpetas");

        let (ordenes, recibo) = mpsc::channel();
        let cancelado = Arc::new(AtomicBool::new(false));
        let ocupado = Arc::new(AtomicBool::new(false));
        let (c, o) = (cancelado.clone(), ocupado.clone());
        std::thread::Builder::new()
            .name("conversion".into())
            .spawn(move || hilo_de_conversion(recibo, c, o))
            .expect("no se puede crear el hilo de conversión");
        Trabajo { ordenes, expandir, cancelado, ocupado }
    }

    /// Añade archivos o carpetas a la lista previa (o a los que esperan, si se está convirtiendo).
    pub fn anadir(&self, rutas: Vec<PathBuf>, ajustes: &crate::Ajustes) {
        if !rutas.is_empty() {
            let _ = self.expandir.send((rutas, ajustes.subcarpetas));
        }
    }

    /// «Convertir N»: los PDF de la lista que se pueden convertir, cada uno con su contraseña y sus límites.
    pub fn convertir_lista(&self) {
        TANDA.with(|t| {
            let mut t = t.borrow_mut();
            let Some(t) = t.as_mut() else { return };
            let Some(v) = t.ventana.upgrade() else { return };
            if t.activa || hay_revisando(t) {
                return;
            }
            let op = ajustes::opciones(&v.get_ajustes());
            let encargos: Vec<(PathBuf, nucleo::Opciones)> = t
                .lista
                .iter()
                .zip(t.filas.iter())
                .filter(|(_, fila)| se_convierte(fila.estado))
                .map(|(e, _)| {
                    let mut op = op.clone();
                    op.clave = e.clave.clone();
                    if e.sin_limites {
                        op.limites.paginas = None;
                        op.limites.bytes = None;
                    }
                    (e.ruta.clone(), op)
                })
                .collect();
            if encargos.is_empty() {
                return;
            }
            // La lista se olvida (con las contraseñas): ya va en los encargos
            olvidar_lista(t);
            self.cancelado.store(false, Ordering::SeqCst);
            t.activa = true;
            t.cola.set_vec(encargos.iter().map(|(r, _)| archivo_en_espera(r)).collect::<Vec<_>>());
            t.rutas = encargos.iter().map(|(r, _)| r.clone()).collect();
            t.destinos = vec![None; t.rutas.len()];
            t.hechos = 0;
            t.inicio = Instant::now();
            v.set_cancelando(false);
            v.set_total(t.rutas.len() as i32);
            v.set_hechos(0);
            actualizar_progreso(t, &v, 0.0);
            v.set_pantalla(Pantalla::Convirtiendo);
            let _ = self.ordenes.send(Orden::Convertir(encargos));
        });
    }

    pub fn cancelar(&self) {
        self.cancelado.store(true, Ordering::SeqCst);
    }

    /// ¿Hay una conversión en marcha?
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn ocupado(&self) -> bool {
        TANDA.with(|t| t.borrow().as_ref().is_some_and(|t| t.activa)) || self.ocupado.load(Ordering::SeqCst)
    }

    /// La ventana se cierra durante una conversión: se cancela y se sale cuando el núcleo haya borrado el
    /// `.epub.part` a medias.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn cancelar_y_salir(&self) {
        TANDA.with(|t| {
            if let Some(t) = t.borrow_mut().as_mut() {
                t.salir_al_terminar = true;
            }
        });
        self.cancelar();
    }

    /// Antes de salir del todo: para las revisiones y espera un poco a que el hilo termine lo que tenga a medias.
    pub fn esperar(&self, maximo: Duration) {
        TANDA.with(|t| {
            if let Some(t) = t.borrow_mut().as_mut() {
                olvidar_lista(t);
            }
        });
        self.cancelar();
        let inicio = Instant::now();
        while self.ocupado.load(Ordering::SeqCst) && inicio.elapsed() < maximo {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Manda un aviso a la ventana (en su hilo, en orden).
fn avisar(aviso: Aviso) {
    let _ = slint::invoke_from_event_loop(move || TANDA.with(|t| recibir(&mut t.borrow_mut(), aviso)));
}

/// Quien lee cada PDF: un proceso aislado nuevo para cada uno (en Android, un servicio aislado).
type Lector = aislado::Taller;

/// El proceso aislado que se usa en vez del de siempre (solo en las pruebas: el ejecutable de la app).
static TALLER: std::sync::OnceLock<aislado::Taller> = std::sync::OnceLock::new();

#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn usar_taller(t: aislado::Taller) {
    let _ = TALLER.set(t);
}

fn preparar(op: &nucleo::Opciones) -> Result<Lector, nucleo::Error> {
    match TALLER.get() {
        Some(t) => Ok(t.clone()),
        None => aislado::Taller::nuevo(None, op.carpeta_ocr.as_deref()),
    }
}

/// Un hilo de revisión: analiza cada PDF en un proceso aislado nuevo, sin convertirlo.
fn revisar(pendientes: &Mutex<mpsc::Receiver<Revision>>, tanda: &AtomicU64) {
    let mut lector: Option<Result<Lector, nucleo::Error>> = None;
    loop {
        let Ok(r) = pendientes.lock().map_err(|_| ()).and_then(|p| p.recv().map_err(|_| ())) else { return };
        let vigente = || tanda.load(Ordering::SeqCst) == r.tanda;
        if !vigente() {
            continue;
        }
        let inicio = Instant::now();
        let parar = || !vigente() || inicio.elapsed() > MAXIMO_REVISION;
        let resultado = match nucleo::es_pdf(&r.ruta) {
            Ok(false) => Err(nucleo::Error::NoEsPdf),
            Err(e) => Err(e),
            Ok(true) => match lector.get_or_insert_with(|| preparar(&r.op)) {
                Ok(l) => l.analizar(&r.ruta, &nucleo::Encargo::nuevo(&r.ruta, &r.op), &parar),
                Err(e) => Err(e.clone()),
            },
        };
        let resultado = match resultado {
            Err(nucleo::Error::Cancelado) if vigente() => Err(nucleo::Error::Limite(nucleo::Limite::Tiempo)),
            r => r,
        };
        if vigente() {
            avisar(Aviso::Revisado { id: r.id, resultado });
        }
    }
}

fn hilo_de_conversion(ordenes: mpsc::Receiver<Orden>, cancelado: Arc<AtomicBool>, ocupado: Arc<AtomicBool>) {
    let mut lector: Option<Result<Lector, nucleo::Error>> = None;
    while let Ok(Orden::Convertir(encargos)) = ordenes.recv() {
        ocupado.store(true, Ordering::SeqCst);
        for (i, (ruta, op)) in encargos.into_iter().enumerate() {
            if cancelado.load(Ordering::SeqCst) {
                break;
            }
            avisar(Aviso::Empieza(i));
            let estado = match lector.get_or_insert_with(|| preparar(&op)) {
                Ok(lector) => {
                    // El progreso se manda como mucho cada 50 ms (y siempre al cambiar de fase)
                    let mut ultimo = Instant::now() - Duration::from_secs(1);
                    let mut fase_anterior = None;
                    let mut progreso = |e: nucleo::Evento| {
                        let (fase, pagina, de) = match e {
                            nucleo::Evento::Pagina { pagina, de } => (Fase::Leyendo, pagina, de),
                            nucleo::Evento::Ocr { pagina, de } => (Fase::Ocr, pagina, de),
                            nucleo::Evento::Escribiendo => (Fase::Escribiendo, 1, 1),
                            _ => return,
                        };
                        if fase_anterior != Some(fase) || ultimo.elapsed() >= Duration::from_millis(50) {
                            fase_anterior = Some(fase);
                            ultimo = Instant::now();
                            avisar(Aviso::Paso { i, fase, pagina, de });
                        }
                    };
                    convertir(lector, &ruta, &op, &mut progreso, &cancelado)
                }
                Err(e) => nucleo::Estado::Fallo(e.clone()),
            };
            avisar(Aviso::Termina { i, estado });
        }
        avisar(Aviso::Fin { cancelado: cancelado.load(Ordering::SeqCst) });
        cancelado.store(false, Ordering::SeqCst);
        ocupado.store(false, Ordering::SeqCst);
    }
}

fn convertir(t: &Lector, ruta: &Path, op: &nucleo::Opciones, progreso: &mut dyn FnMut(nucleo::Evento), cancelado: &AtomicBool) -> nucleo::Estado {
    nucleo::convertir_con(ruta, op, progreso, cancelado, &mut |ruta, encargo, progreso, parar| t.leer(ruta, encargo, progreso, parar))
}

fn nombre_de(ruta: &Path) -> slint::SharedString {
    ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().into()
}

fn archivo_en_espera(ruta: &Path) -> Archivo {
    Archivo {
        nombre: nombre_de(ruta),
        carpeta: ruta.parent().map(|p| p.display().to_string()).unwrap_or_default().into(),
        estado: EstadoArchivo::EnEspera,
        fase: Fase::Leyendo,
        motivo: Motivo::Ninguno,
        ..Default::default()
    }
}

/// El motivo de un error, para que la ventana lo diga en su idioma (y el texto del núcleo, si no hay otro).
fn motivo(e: &nucleo::Error) -> (Motivo, slint::SharedString) {
    use nucleo::{Error, Limite};
    let texto = e.to_string();
    let t = texto.to_lowercase();
    let m = match e {
        Error::NoEsPdf => Motivo::NoEsPdf,
        Error::PdfDanado(_) => Motivo::Danado,
        Error::Escritura(_) if t.contains("os error 28") || t.contains("os error 112") || t.contains("space") => Motivo::SinEspacio,
        Error::Escritura(_) if t.contains("os error 13") || t.contains("os error 5)") || t.contains("denied") => Motivo::SinPermiso,
        Error::Escritura(_) => Motivo::Escritura,
        Error::Lectura(_) => Motivo::Lectura,
        Error::Ocr(_) => Motivo::Ocr,
        Error::SinPdfium => Motivo::SinPdfium,
        Error::Limite(Limite::Tamano) => Motivo::LimiteTamano,
        Error::Limite(Limite::Paginas) => Motivo::LimitePaginas,
        Error::Limite(Limite::Tiempo) => Motivo::LimiteTiempo,
        Error::Detenido => Motivo::Detenido,
        Error::SinAislar => Motivo::SinAislar,
        Error::Rechazado => Motivo::Rechazado,
        _ => Motivo::Otro,
    };
    (m, texto.into())
}

/// Lo que ha salido de un archivo, en los términos de la ventana. Devuelve también el EPUB que se puede abrir.
fn resultado(a: &mut Archivo, estado: nucleo::Estado) -> Option<PathBuf> {
    use nucleo::{Error, Estado};
    match estado {
        Estado::Convertido { destino, detalles: d } => {
            a.estado = if d.fijo {
                EstadoArchivo::ComoImagenes
            } else if d.revisar() {
                EstadoArchivo::RevisarOcr
            } else {
                EstadoArchivo::Convertido
            };
            a.paginas = d.paginas as i32;
            a.imagenes = if d.fijo { d.paginas as i32 } else { d.imagenes as i32 };
            a.paginas_ocr = d.paginas_ocr as i32;
            a.bytes = d.bytes as f32;
            a.segundos = d.segundos;
            Some(destino)
        }
        Estado::YaExistia { destino } | Estado::Simulado { destino } => {
            a.estado = EstadoArchivo::YaExistia;
            Some(destino)
        }
        Estado::Fallo(Error::Cancelado) => {
            a.estado = EstadoArchivo::EnEspera; // no sale en el resumen
            None
        }
        Estado::Fallo(Error::Protegido | Error::ClaveIncorrecta) => {
            a.estado = EstadoArchivo::Protegido;
            None
        }
        Estado::Fallo(e) => {
            a.estado = EstadoArchivo::Error;
            (a.motivo, a.detalle_error) = motivo(&e);
            None
        }
    }
}

// ——— Lista previa ———

/// ¿Se convierte una fila de la lista en este estado?
fn se_convierte(e: EstadoArchivo) -> bool {
    matches!(e, EstadoArchivo::ConTexto | EstadoArchivo::Escaneado | EstadoArchivo::Mixto | EstadoArchivo::ComoImagenes)
}

fn hay_revisando(t: &Tanda) -> bool {
    t.lista.iter().any(|e| e.revision != 0 && e.diagnostico.is_none())
}

/// ¿Pasa el límite de tamaño (sin «Convertir igualmente»)? Entonces ni se revisa hasta que se pida.
fn pasa_tamano(e: &Entrada, op: &nucleo::Opciones) -> bool {
    !e.sin_limites && op.limites.bytes.is_some_and(|m| e.bytes > m)
}

/// La fila de la lista: qué le pasa al PDF con la configuración de ahora.
fn fila(e: &Entrada, op: &nucleo::Opciones) -> Archivo {
    let mut a = Archivo { bytes: e.bytes as f32, ..archivo_en_espera(&e.ruta) };
    match &e.diagnostico {
        None if e.revision == 0 => {
            a.estado = EstadoArchivo::Limite;
            a.limite = op.limites.bytes.map_or(0, |m| (m >> 20) as i32);
        }
        None => a.estado = EstadoArchivo::Revisando,
        Some(Err(nucleo::Error::Protegido)) => {
            a.estado = EstadoArchivo::Protegido;
            a.clave_mala = e.clave_mala;
        }
        Some(Err(error)) => {
            a.estado = EstadoArchivo::Error;
            (a.motivo, a.detalle_error) = motivo(error);
        }
        Some(Ok(d)) => {
            a.paginas = d.paginas as i32;
            a.escaneadas = d.escaneadas as i32;
            a.idioma = op.idioma.or(d.idioma).map_or("", |i| i.codigo()).into();
            a.ocr = op.ocr;
            a.firmado = d.firmado;
            a.adjuntos = d.adjuntos || d.javascript;
            a.con_clave = d.con_clave;
            if nucleo::ruta_epub(&e.ruta).exists() {
                a.ya_tiene = match op.si_existe {
                    nucleo::SiExiste::Dejar => 1,
                    nucleo::SiExiste::Sustituir => 2,
                    nucleo::SiExiste::Numerar => 3,
                };
                if a.ya_tiene == 3 {
                    a.nuevo_nombre = nombre_de(&nucleo::ruta_epub_numerada(&e.ruta));
                }
            }
            let max_paginas = op.limites.paginas.filter(|m| !e.sin_limites && d.paginas > *m);
            a.estado = if a.ya_tiene == 1 {
                EstadoArchivo::YaExistia
            } else if let Some(m) = max_paginas {
                a.limite_paginas = true;
                a.limite = m.min(i32::MAX as usize) as i32;
                EstadoArchivo::Limite
            } else if d.saldra_fijo(op.modo) {
                EstadoArchivo::ComoImagenes
            } else if d.escaneadas == 0 {
                EstadoArchivo::ConTexto
            } else if d.escaneadas * 2 >= d.paginas {
                EstadoArchivo::Escaneado
            } else {
                EstadoArchivo::Mixto
            };
        }
    }
    a
}

/// Pide (otra vez) la revisión de la entrada `i`.
fn pedir_revision(t: &mut Tanda, i: usize, op: &nucleo::Opciones) {
    let id = t.siguiente_revision;
    t.siguiente_revision += 1;
    let e = &mut t.lista[i];
    e.revision = id;
    e.diagnostico = None;
    e.ocr = op.ocr;
    let mut op = op.clone();
    op.clave = e.clave.clone();
    let _ = t.revisiones.send(Revision { id, ruta: e.ruta.clone(), op, tanda: t.tanda_lista.load(Ordering::SeqCst) });
}

/// Vuelve a calcular las filas y los números de abajo (lo que se convertirá, lo que se revisa…).
fn poner_lista(t: &Tanda, v: &Ventana) {
    let op = ajustes::opciones(&v.get_ajustes());
    let filas: Vec<Archivo> = t.lista.iter().map(|e| fila(e, &op)).collect();
    poner_numeros(t, v, &filas);
    t.filas.set_vec(filas);
}

/// Cambia solo la fila `i`.
fn poner_fila(t: &Tanda, v: &Ventana, i: usize) {
    let op = ajustes::opciones(&v.get_ajustes());
    t.filas.set_row_data(i, fila(&t.lista[i], &op));
    let filas: Vec<Archivo> = t.filas.iter().collect();
    poner_numeros(t, v, &filas);
}

fn poner_numeros(t: &Tanda, v: &Ventana, filas: &[Archivo]) {
    v.set_convertibles(filas.iter().filter(|a| se_convierte(a.estado)).count() as i32);
    v.set_revisando(t.lista.iter().filter(|e| e.revision != 0 && e.diagnostico.is_none()).count() as i32);
    v.set_protegidos(filas.iter().filter(|a| a.estado == EstadoArchivo::Protegido).count() as i32);
}

/// PDF nuevos en la lista: cada uno se revisa (si no estaba ya).
fn anadir_a_lista(t: &mut Tanda, v: &Ventana, rutas: Vec<PathBuf>) {
    let op = ajustes::opciones(&v.get_ajustes());
    let clave = |r: &Path| r.canonicalize().unwrap_or_else(|_| r.to_path_buf());
    let mut vistos: std::collections::HashSet<PathBuf> = t.lista.iter().map(|e| clave(&e.ruta)).collect();
    for ruta in rutas {
        if !vistos.insert(clave(&ruta)) {
            continue;
        }
        let bytes = std::fs::metadata(&ruta).map(|m| m.len()).unwrap_or(0);
        t.lista.push(Entrada {
            ruta,
            bytes,
            revision: 0,
            diagnostico: None,
            ocr: op.ocr,
            // La contraseña compartida se prueba en todos: solo se usa con los que la piden
            clave: t.clave_compartida.clone(),
            clave_propia: false,
            compartir: false,
            clave_mala: false,
            sin_limites: false,
        });
        let i = t.lista.len() - 1;
        if !pasa_tamano(&t.lista[i], &op) {
            pedir_revision(t, i, &op);
        }
    }
    v.set_mensaje_inicio(Default::default());
    poner_lista(t, v);
    v.set_pantalla(Pantalla::Lista);
}

/// Descarta la lista: se paran sus revisiones y se olvidan las contraseñas.
fn olvidar_lista(t: &mut Tanda) {
    t.tanda_lista.fetch_add(1, Ordering::SeqCst);
    t.lista.clear();
    t.filas.set_vec(Vec::new());
    t.clave_compartida = None;
}

/// Ha llegado la revisión de un PDF de la lista.
fn revisado(t: &mut Tanda, v: &Ventana, id: u64, resultado: Result<nucleo::Diagnostico, nucleo::Error>) {
    let Some(i) = t.lista.iter().position(|e| e.revision == id) else { return };
    let op = ajustes::opciones(&v.get_ajustes());
    let e = &mut t.lista[i];
    match resultado {
        Err(nucleo::Error::ClaveIncorrecta) => {
            // Una contraseña mala se olvida; si era la compartida, no se dice nada (era de otro PDF)
            e.clave_mala = e.clave_propia;
            e.clave = None;
            e.clave_propia = false;
            e.compartir = false;
            e.diagnostico = Some(Err(nucleo::Error::Protegido));
        }
        Ok(d) => {
            let compartir = d.con_clave && e.compartir;
            e.compartir = false;
            e.diagnostico = Some(Ok(d));
            if compartir {
                // Buena y con «Probar también en los demás»: a los demás protegidos (y a los que lleguen)
                t.clave_compartida = t.lista[i].clave.clone();
                let otros: Vec<usize> = (0..t.lista.len())
                    .filter(|&j| j != i && matches!(t.lista[j].diagnostico, Some(Err(nucleo::Error::Protegido))))
                    .collect();
                for j in otros {
                    t.lista[j].clave = t.clave_compartida.clone();
                    t.lista[j].clave_propia = false;
                    t.lista[j].clave_mala = false;
                    pedir_revision(t, j, &op);
                }
                poner_lista(t, v);
                return;
            }
        }
        Err(error) => e.diagnostico = Some(Err(error)),
    }
    poner_fila(t, v, i);
}

/// Con la ventana y la tanda, si existen.
fn con_tanda(hacer: impl FnOnce(&mut Tanda, &Ventana)) {
    TANDA.with(|t| {
        let mut t = t.borrow_mut();
        let Some(t) = t.as_mut() else { return };
        let Some(v) = t.ventana.upgrade() else { return };
        hacer(t, &v);
    });
}

/// «Quitar» la fila `i` de la lista. Si se queda vacía, vuelve a Inicio.
pub fn quitar(i: usize) {
    con_tanda(|t, v| {
        if i >= t.lista.len() {
            return;
        }
        t.lista.remove(i);
        t.filas.remove(i);
        if t.lista.is_empty() {
            olvidar_lista(t);
            v.set_pantalla(Pantalla::Inicio);
        } else {
            poner_lista(t, v);
        }
    });
}

/// La contraseña de la fila `i` (y si se prueba en los demás protegidos cuando sea buena).
pub fn dar_clave(i: usize, clave: String, compartir: bool) {
    con_tanda(|t, v| {
        let Some(e) = t.lista.get_mut(i) else { return };
        e.clave = Some(clave);
        e.clave_propia = true;
        e.compartir = compartir;
        e.clave_mala = false;
        let op = ajustes::opciones(&v.get_ajustes());
        pedir_revision(t, i, &op);
        poner_fila(t, v, i);
    });
}

/// «Convertir igualmente» la fila `i`: sin el límite de páginas ni el de tamaño.
pub fn forzar(i: usize) {
    con_tanda(|t, v| {
        let Some(e) = t.lista.get_mut(i) else { return };
        e.sin_limites = true;
        if e.revision == 0 {
            let op = ajustes::opciones(&v.get_ajustes());
            pedir_revision(t, i, &op);
        }
        poner_fila(t, v, i);
    });
}

/// «Atrás» en la lista: se descarta y se vuelve a Inicio.
pub fn descartar_lista() {
    con_tanda(|t, v| {
        olvidar_lista(t);
        v.set_pantalla(Pantalla::Inicio);
    });
}

/// La configuración ha cambiado: las filas se recalculan, y se vuelve a revisar lo que depende del OCR o lo que ya
/// no pasa el límite de tamaño.
pub fn ajustes_cambiados(v: &Ventana) {
    con_tanda(|t, _| {
        if t.lista.is_empty() {
            return;
        }
        let op = ajustes::opciones(&v.get_ajustes());
        for i in 0..t.lista.len() {
            let e = &t.lista[i];
            let depende_del_ocr = matches!(&e.diagnostico, Some(Ok(d)) if e.ocr != op.ocr && (d.fijo || d.escaneadas > 0));
            let ya_cabe = e.revision == 0 && !pasa_tamano(e, &op);
            if depende_del_ocr || ya_cabe {
                pedir_revision(t, i, &op);
            }
        }
        poner_lista(t, v);
    });
}

/// «Seguir con los que esperan»: lo que llegó durante la conversión pasa a una lista nueva.
pub fn seguir_esperando() {
    con_tanda(|t, v| {
        let rutas = std::mem::take(&mut t.esperando);
        v.set_esperando(0);
        if !rutas.is_empty() {
            olvidar_lista(t);
            anadir_a_lista(t, v, rutas);
        }
    });
}

/// El EPUB `i` de «Ya convertidos».
pub fn convertido(i: usize) -> Option<PathBuf> {
    TANDA.with(|t| t.borrow().as_ref()?.rutas_convertidos.get(i).cloned())
}

// ——— Conversión y resumen ———

fn recibir(tanda: &mut Option<Tanda>, aviso: Aviso) {
    let Some(t) = tanda.as_mut() else { return };
    let Some(v) = t.ventana.upgrade() else { return };
    match aviso {
        Aviso::NingunPdf => {
            if v.get_pantalla() == Pantalla::Inicio {
                v.set_mensaje_inicio(v.global::<Textos>().get_ningun_pdf());
            }
            t.terminadas += 1;
        }
        Aviso::Nuevos(rutas) => {
            if t.activa {
                // Durante una conversión, esperan a que termine
                for r in rutas {
                    if !t.esperando.contains(&r) {
                        t.esperando.push(r);
                    }
                }
                v.set_esperando(t.esperando.len() as i32);
            } else {
                anadir_a_lista(t, &v, rutas);
            }
        }
        Aviso::Revisado { id, resultado } => revisado(t, &v, id, resultado),
        Aviso::Empieza(i) => {
            if let Some(mut a) = t.cola.row_data(i) {
                a.estado = EstadoArchivo::Convirtiendo;
                a.fase = Fase::Leyendo;
                a.paginas = 0;
                v.set_actual(a.nombre.clone());
                t.cola.set_row_data(i, a);
            }
            v.set_hechos(t.hechos as i32);
        }
        Aviso::Paso { i, fase, pagina, de } => {
            if let Some(mut a) = t.cola.row_data(i) {
                a.fase = fase;
                a.pagina = pagina as i32;
                a.paginas = de as i32;
                t.cola.set_row_data(i, a);
            }
            actualizar_progreso(t, &v, if de > 0 { pagina as f32 / de as f32 } else { 0.0 });
        }
        Aviso::Termina { i, estado } => {
            if let Some(mut a) = t.cola.row_data(i) {
                t.destinos[i] = resultado(&mut a, estado);
                t.cola.set_row_data(i, a);
            }
            t.hechos += 1;
            v.set_hechos(t.hechos as i32);
            actualizar_progreso(t, &v, 0.0);
        }
        Aviso::Fin { cancelado } => {
            t.activa = false;
            t.terminadas += 1;
            if t.salir_al_terminar {
                let _ = slint::quit_event_loop();
                return;
            }
            mostrar_resumen(t, &v, cancelado);
        }
    }
}

fn actualizar_progreso(t: &Tanda, v: &Ventana, parte_del_actual: f32) {
    let total = t.rutas.len().max(1) as f32;
    v.set_progreso(((t.hechos as f32 + parte_del_actual) / total).min(1.0));
}

/// ¿Ha terminado este archivo (sale en el resumen)?
fn terminado(e: EstadoArchivo) -> bool {
    !matches!(e, EstadoArchivo::EnEspera | EstadoArchivo::Convirtiendo)
}

/// ¿Se ha guardado un EPUB nuevo?
fn guardado(e: EstadoArchivo) -> bool {
    matches!(e, EstadoArchivo::Convertido | EstadoArchivo::RevisarOcr | EstadoArchivo::ComoImagenes)
}

fn mostrar_resumen(t: &mut Tanda, v: &Ventana, cancelado: bool) {
    t.resumen = (0..t.cola.row_count()).filter(|&i| t.cola.row_data(i).is_some_and(|a| terminado(a.estado))).collect();
    if t.resumen.is_empty() && t.esperando.is_empty() {
        // Cancelado antes de terminar ninguno: de vuelta al inicio
        v.set_pantalla(Pantalla::Inicio);
        return;
    }
    let n = |e: EstadoArchivo| t.resumen.iter().filter(|&&i| t.cola.row_data(i).is_some_and(|a| a.estado == e)).count() as i32;
    v.set_recuento(Recuento {
        convertidos: n(EstadoArchivo::Convertido),
        ya_existian: n(EstadoArchivo::YaExistia),
        revisar_ocr: n(EstadoArchivo::RevisarOcr),
        como_imagenes: n(EstadoArchivo::ComoImagenes),
        protegidos: n(EstadoArchivo::Protegido),
        errores: n(EstadoArchivo::Error),
    });
    // El aviso verde y «Ya convertidos»: los EPUB nuevos y dónde están
    let nuevos: Vec<(Archivo, PathBuf)> = t
        .resumen
        .iter()
        .filter_map(|&i| Some((t.cola.row_data(i).filter(|a| guardado(a.estado))?, t.destinos[i].clone()?)))
        .collect();
    let mut carpetas: Vec<&Path> = nuevos.iter().filter_map(|(_, d)| d.parent()).collect();
    carpetas.sort();
    carpetas.dedup();
    v.set_guardados(nuevos.len() as i32);
    v.set_carpetas_guardados(carpetas.len() as i32);
    v.set_carpeta_guardados(
        carpetas.first().map(|c| c.file_name().map_or_else(|| c.display().to_string(), |n| n.to_string_lossy().into_owned())).unwrap_or_default().into(),
    );
    for (a, d) in nuevos {
        t.convertidos.insert(0, a);
        t.rutas_convertidos.insert(0, d);
    }
    v.set_total(t.resumen.len() as i32);
    v.set_duracion(t.inicio.elapsed().as_secs_f32());
    v.set_cancelado(cancelado);
    v.set_filtrando(false);
    t.mostrados = t.resumen.clone();
    poner_resultado(t, v);
    v.set_pantalla(Pantalla::Resumen);
    if v.get_ajustes().abrir_carpeta
        && let Some(d) = t.resumen.iter().find_map(|&i| t.destinos[i].clone())
    {
        sistema::mostrar_en_carpeta(&d);
    }
}

fn poner_resultado(t: &Tanda, v: &Ventana) {
    let filas: Vec<Archivo> = t.mostrados.iter().filter_map(|&i| t.cola.row_data(i)).collect();
    v.set_resultado(ModelRc::from(Rc::new(VecModel::from(filas))));
}

/// Cuántas tandas han terminado (o se han quedado sin ningún PDF) desde que se abrió la app (las vigila la
/// notificación de Android).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn tandas_terminadas() -> u32 {
    TANDA.with(|t| t.borrow().as_ref().map_or(0, |t| t.terminadas))
}

/// Pulsar una tarjeta del resumen: muestra solo los archivos de ese estado (o todos, si ya estaba puesta).
pub fn filtrar(e: EstadoArchivo) {
    con_tanda(|t, v| {
        if v.get_filtrando() && v.get_filtro() == e {
            v.set_filtrando(false);
            t.mostrados = t.resumen.clone();
        } else {
            v.set_filtro(e);
            v.set_filtrando(true);
            t.mostrados =
                t.resumen.iter().copied().filter(|&i| t.cola.row_data(i).is_some_and(|a| a.estado == e)).collect();
        }
        poner_resultado(t, v);
    });
}

/// EPUB de la fila `i` del resumen (con el filtro puesto, si lo hay).
pub fn epub_mostrado(i: usize) -> Option<PathBuf> {
    TANDA.with(|t| {
        let t = t.borrow();
        let t = t.as_ref()?;
        t.destinos.get(*t.mostrados.get(i)?)?.clone()
    })
}

/// Un archivo de la tanda para abrir su carpeta: el primer EPUB nuevo del resumen o, si no hay, el primero que haya.
pub fn archivo_para_carpeta() -> Option<PathBuf> {
    TANDA.with(|t| {
        let t = t.borrow();
        let t = t.as_ref()?;
        t.resumen
            .iter()
            .find(|&&i| t.cola.row_data(i).is_some_and(|a| guardado(a.estado)))
            .and_then(|&i| t.destinos[i].clone())
            .or_else(|| t.mostrados.iter().find_map(|&i| t.destinos[i].clone()))
            .or_else(|| t.mostrados.first().map(|&i| t.rutas[i].clone()))
    })
}

/// El resumen como texto, para copiarlo: la frase de arriba y una línea por archivo.
pub fn resumen_en_texto(v: &Ventana) -> String {
    TANDA.with(|t| {
        let t = t.borrow();
        let Some(t) = t.as_ref() else { return String::new() };
        let textos = v.global::<Textos>();
        let mut s = format!(
            "{}\n{}\n",
            v.get_titulo_resumen(),
            textos.invoke_cabecera_resumen(v.get_recuento(), v.get_total(), v.get_duracion())
        );
        for &i in &t.resumen {
            if let Some(a) = t.cola.row_data(i) {
                s.push_str(&textos.invoke_linea_copiada(a, t.rutas[i].display().to_string().into()));
                s.push('\n');
            }
        }
        s
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn diagnostico(paginas: usize, escaneadas: usize) -> nucleo::Diagnostico {
        nucleo::Diagnostico {
            paginas,
            con_texto: paginas - escaneadas,
            escaneadas,
            fijo: false,
            idioma: Some(nucleo::Idioma::Catalan),
            firmado: false,
            adjuntos: false,
            javascript: false,
            con_clave: false,
        }
    }

    fn entrada(ruta: &Path, bytes: u64, d: Option<nucleo::Diagnostico>) -> Entrada {
        Entrada {
            ruta: ruta.to_path_buf(),
            bytes,
            revision: if d.is_some() { 1 } else { 0 },
            diagnostico: d.map(Ok),
            ocr: true,
            clave: None,
            clave_propia: false,
            compartir: false,
            clave_mala: false,
            sin_limites: false,
        }
    }

    #[test]
    fn limites_y_convertir_igualmente() {
        let op = nucleo::Opciones { limites: nucleo::Limites::ESTRICTOS, ..Default::default() };
        let ruta = Path::new("/no/existe/libro.pdf");

        // Más páginas de las que deja el límite: lo dice, con el límite, hasta «Convertir igualmente»
        let mut e = entrada(ruta, 1000, Some(diagnostico(2450, 0)));
        let a = fila(&e, &op);
        assert_eq!((a.estado, a.limite, a.limite_paginas, a.idioma.as_str()), (EstadoArchivo::Limite, 2000, true, "ca"));
        e.sin_limites = true;
        assert_eq!(fila(&e, &op).estado, EstadoArchivo::ConTexto);

        // Más grande que el límite: ni se revisa (revision 0) hasta que se pide
        let mut e = entrada(ruta, 300 << 20, None);
        assert!(pasa_tamano(&e, &op));
        let a = fila(&e, &op);
        assert_eq!((a.estado, a.limite, a.limite_paginas), (EstadoArchivo::Limite, 200, false));
        e.sin_limites = true;
        assert!(!pasa_tamano(&e, &op));

        // Escaneado entero, en parte, o como imágenes según el modo; y el idioma de la configuración manda
        let op = nucleo::Opciones { idioma: Some(nucleo::Idioma::Ingles), ..Default::default() };
        assert_eq!(fila(&entrada(ruta, 1, Some(diagnostico(10, 10))), &op).estado, EstadoArchivo::Escaneado);
        let a = fila(&entrada(ruta, 1, Some(diagnostico(10, 2))), &op);
        assert_eq!((a.estado, a.idioma.as_str()), (EstadoArchivo::Mixto, "en"));
        let op = nucleo::Opciones { modo: nucleo::Modo::Paginas, ..op };
        assert_eq!(fila(&entrada(ruta, 1, Some(diagnostico(10, 0))), &op).estado, EstadoArchivo::ComoImagenes);
    }

    #[test]
    fn ya_tiene_su_epub() {
        let carpeta = std::env::temp_dir().join(format!("pdf-epub-ya-tiene-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("Libro.pdf");
        std::fs::write(carpeta.join("Libro.epub"), "").unwrap();
        std::fs::write(carpeta.join("Libro (2).epub"), "").unwrap();
        let e = entrada(&ruta, 1, Some(diagnostico(3, 0)));
        let con = |si_existe| fila(&e, &nucleo::Opciones { si_existe, ..Default::default() });
        assert_eq!(con(nucleo::SiExiste::Dejar).estado, EstadoArchivo::YaExistia);
        assert_eq!((con(nucleo::SiExiste::Sustituir).estado, con(nucleo::SiExiste::Sustituir).ya_tiene), (EstadoArchivo::ConTexto, 2));
        assert_eq!(con(nucleo::SiExiste::Numerar).nuevo_nombre.as_str(), "Libro (3).epub");
        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
