//! La conversión de verdad: un hilo que convierte la cola con el núcleo, y lo que la ventana muestra mientras
//! (Convirtiendo) y al terminar (Resumen).
//!
//! El hilo de conversión no toca la interfaz: manda avisos al hilo de la ventana con `invoke_from_event_loop`, en
//! orden. Todo lo de la ventana vive en `TANDA`, solo en ese hilo.

use crate::{Archivo, EstadoArchivo, Fase, Motivo, Pantalla, Recuento, Textos, Ventana, ajustes, sistema};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// Lo que la ventana pide al hilo de conversión.
enum Orden {
    Convertir(Vec<PathBuf>, nucleo::Opciones),
}

/// Lo que el hilo de conversión cuenta a la ventana.
enum Aviso {
    /// Archivos que se añaden a la cola, en orden.
    Nuevos(Vec<PathBuf>),
    /// En lo que se ha soltado o elegido no hay ningún PDF.
    NingunPdf,
    Empieza(usize),
    Paso { i: usize, fase: Fase, pagina: usize, de: usize },
    Termina { i: usize, estado: nucleo::Estado },
    /// La cola se ha vaciado (o se ha cancelado).
    Fin { cancelado: bool },
}

/// Lo que se está convirtiendo, visto desde la ventana.
struct Tanda {
    ventana: slint::Weak<Ventana>,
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
    /// Tandas terminadas desde que se abrió la app (las vigila el modo en segundo plano)
    terminadas: u32,
}

thread_local! {
    static TANDA: RefCell<Option<Tanda>> = const { RefCell::new(None) };
}

/// El hilo de conversión y cómo hablarle.
pub struct Trabajo {
    ordenes: mpsc::Sender<Orden>,
    cancelado: Arc<AtomicBool>,
    ocupado: Arc<AtomicBool>,
}

impl Trabajo {
    /// Arranca el hilo de conversión (PDFium se carga en él la primera vez que hace falta).
    pub fn nuevo(ventana: &Ventana) -> Trabajo {
        let cola = Rc::new(VecModel::<Archivo>::default());
        ventana.set_cola(ModelRc::from(cola.clone()));
        TANDA.with(|t| {
            *t.borrow_mut() = Some(Tanda {
                ventana: ventana.as_weak(),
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
        let (ordenes, recibo) = mpsc::channel();
        let cancelado = Arc::new(AtomicBool::new(false));
        let ocupado = Arc::new(AtomicBool::new(false));
        let (c, o) = (cancelado.clone(), ocupado.clone());
        std::thread::Builder::new()
            .name("conversion".into())
            .spawn(move || hilo_de_conversion(recibo, c, o))
            .expect("no se puede crear el hilo de conversión");
        Trabajo { ordenes, cancelado, ocupado }
    }

    /// Añade archivos o carpetas a la cola (con la configuración de ese momento).
    pub fn convertir(&self, rutas: Vec<PathBuf>, ajustes: &crate::Ajustes) {
        if rutas.is_empty() {
            return;
        }
        // Si no hay nada en marcha, lo nuevo no hereda una cancelación anterior
        if !self.ocupado.load(Ordering::SeqCst) {
            self.cancelado.store(false, Ordering::SeqCst);
        }
        let _ = self.ordenes.send(Orden::Convertir(rutas, ajustes::opciones(ajustes)));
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

    /// Antes de salir del todo: espera un poco a que el hilo termine lo que tenga a medias.
    pub fn esperar(&self, maximo: Duration) {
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

fn hilo_de_conversion(ordenes: mpsc::Receiver<Orden>, cancelado: Arc<AtomicBool>, ocupado: Arc<AtomicBool>) {
    let mut lector: Option<Result<Lector, nucleo::Error>> = None;
    let mut pendientes: VecDeque<(PathBuf, nucleo::Opciones)> = VecDeque::new();
    let mut vistos: HashSet<PathBuf> = HashSet::new();
    let mut indice = 0usize;

    // Expande lo pedido a la lista de PDF y lo añade a la cola (sin repetir archivos de la misma tanda)
    let encolar = |orden: Orden, pendientes: &mut VecDeque<_>, vistos: &mut HashSet<PathBuf>| {
        let Orden::Convertir(rutas, op) = orden;
        let nuevos: Vec<PathBuf> = nucleo::expandir(&rutas, op.subcarpetas)
            .into_iter()
            .filter(|p| vistos.insert(p.canonicalize().unwrap_or_else(|_| p.clone())))
            .collect();
        if nuevos.is_empty() {
            avisar(Aviso::NingunPdf);
            return;
        }
        pendientes.extend(nuevos.iter().map(|p| (p.clone(), op.clone())));
        avisar(Aviso::Nuevos(nuevos));
    };

    while let Ok(orden) = ordenes.recv() {
        ocupado.store(true, Ordering::SeqCst);
        encolar(orden, &mut pendientes, &mut vistos);
        let mut hubo_tanda = !pendientes.is_empty();
        while let Some((ruta, op)) = pendientes.pop_front() {
            if cancelado.load(Ordering::SeqCst) {
                pendientes.clear();
                break;
            }
            let i = indice;
            indice += 1;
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
            // Lo que haya llegado mientras tanto, a la cola
            while let Ok(o) = ordenes.try_recv() {
                encolar(o, &mut pendientes, &mut vistos);
                hubo_tanda = true;
            }
        }
        if hubo_tanda {
            avisar(Aviso::Fin { cancelado: cancelado.load(Ordering::SeqCst) });
        }
        indice = 0;
        vistos.clear();
        cancelado.store(false, Ordering::SeqCst);
        ocupado.store(false, Ordering::SeqCst);
    }
}

/// Quien lee cada PDF: en Windows y Linux, un proceso aislado nuevo para cada uno.
#[cfg(not(target_os = "android"))]
type Lector = aislado::Taller;
/// En Android, de momento, este mismo proceso (fase 3 del plan: el servicio aislado).
#[cfg(target_os = "android")]
type Lector = nucleo::Pdfium;

#[cfg(not(target_os = "android"))]
fn preparar(op: &nucleo::Opciones) -> Result<Lector, nucleo::Error> {
    aislado::Taller::nuevo(None, op.carpeta_ocr.as_deref())
}

#[cfg(target_os = "android")]
fn preparar(_: &nucleo::Opciones) -> Result<Lector, nucleo::Error> {
    nucleo::pdf::cargar_pdfium(None)
}

#[cfg(not(target_os = "android"))]
fn convertir(t: &Lector, ruta: &Path, op: &nucleo::Opciones, progreso: &mut dyn FnMut(nucleo::Evento), cancelado: &AtomicBool) -> nucleo::Estado {
    nucleo::convertir_con(ruta, op, progreso, cancelado, &mut |ruta, encargo, progreso, parar| t.leer(ruta, encargo, progreso, parar))
}

#[cfg(target_os = "android")]
fn convertir(p: &Lector, ruta: &Path, op: &nucleo::Opciones, progreso: &mut dyn FnMut(nucleo::Evento), cancelado: &AtomicBool) -> nucleo::Estado {
    nucleo::convertir(p, ruta, op, progreso, cancelado)
}

fn archivo_en_espera(ruta: &Path) -> Archivo {
    Archivo {
        nombre: ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().into(),
        carpeta: ruta.parent().map(|p| p.display().to_string()).unwrap_or_default().into(),
        estado: EstadoArchivo::EnEspera,
        fase: Fase::Leyendo,
        pagina: 0,
        paginas: 0,
        imagenes: 0,
        paginas_ocr: 0,
        bytes: 0.0,
        segundos: 0.0,
        motivo: Motivo::Ninguno,
        detalle_error: Default::default(),
    }
}

/// Lo que ha salido de un archivo, en los términos de la ventana. Devuelve también el EPUB que se puede abrir.
fn resultado(a: &mut Archivo, estado: nucleo::Estado) -> Option<PathBuf> {
    use nucleo::{Error, Estado, Limite};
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
        Estado::Fallo(Error::Protegido) => {
            a.estado = EstadoArchivo::Protegido;
            None
        }
        Estado::Fallo(e) => {
            a.estado = EstadoArchivo::Error;
            let texto = e.to_string();
            let t = texto.to_lowercase();
            a.motivo = match &e {
                Error::NoEsPdf => Motivo::NoEsPdf,
                Error::PdfDanado(_) => Motivo::Danado,
                Error::Escritura(_) if t.contains("os error 28") || t.contains("os error 112") || t.contains("space") => {
                    Motivo::SinEspacio
                }
                Error::Escritura(_) if t.contains("os error 13") || t.contains("os error 5)") || t.contains("denied") => {
                    Motivo::SinPermiso
                }
                Error::Escritura(_) => Motivo::Escritura,
                Error::Lectura(_) => Motivo::Lectura,
                Error::Ocr(_) => Motivo::Ocr,
                Error::SinPdfium => Motivo::SinPdfium,
                Error::Limite(Limite::Tamano) => Motivo::LimiteTamano,
                Error::Limite(Limite::Paginas) => Motivo::LimitePaginas,
                Error::Limite(Limite::Tiempo) => Motivo::LimiteTiempo,
                Error::Detenido => Motivo::Detenido,
                Error::SinAislar => Motivo::SinAislar,
                _ => Motivo::Otro,
            };
            a.detalle_error = texto.into();
            None
        }
    }
}

fn recibir(tanda: &mut Option<Tanda>, aviso: Aviso) {
    let Some(t) = tanda.as_mut() else { return };
    let Some(v) = t.ventana.upgrade() else { return };
    match aviso {
        Aviso::NingunPdf => {
            if !t.activa {
                v.set_mensaje_inicio(v.global::<Textos>().get_ningun_pdf());
                t.terminadas += 1;
            }
        }
        Aviso::Nuevos(rutas) => {
            if !t.activa {
                // Tanda nueva
                t.activa = true;
                t.cola.set_vec(Vec::new());
                t.rutas.clear();
                t.destinos.clear();
                t.hechos = 0;
                t.inicio = Instant::now();
                v.set_cancelando(false);
                v.set_mensaje_inicio(Default::default());
                v.set_pantalla(Pantalla::Convirtiendo);
            }
            for r in rutas {
                t.cola.push(archivo_en_espera(&r));
                t.rutas.push(r);
                t.destinos.push(None);
            }
            v.set_total(t.rutas.len() as i32);
            actualizar_progreso(t, &v, 0.0);
        }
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

fn mostrar_resumen(t: &mut Tanda, v: &Ventana, cancelado: bool) {
    t.resumen = (0..t.cola.row_count()).filter(|&i| t.cola.row_data(i).is_some_and(|a| terminado(a.estado))).collect();
    if t.resumen.is_empty() {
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

/// Cuántas tandas han terminado (o se han quedado sin ningún PDF) desde que se abrió la app.
pub fn tandas_terminadas() -> u32 {
    TANDA.with(|t| t.borrow().as_ref().map_or(0, |t| t.terminadas))
}

/// Pulsar una tarjeta del resumen: muestra solo los archivos de ese estado (o todos, si ya estaba puesta).
pub fn filtrar(e: EstadoArchivo) {
    TANDA.with(|t| {
        let mut t = t.borrow_mut();
        let Some(t) = t.as_mut() else { return };
        let Some(v) = t.ventana.upgrade() else { return };
        if v.get_filtrando() && v.get_filtro() == e {
            v.set_filtrando(false);
            t.mostrados = t.resumen.clone();
        } else {
            v.set_filtro(e);
            v.set_filtrando(true);
            t.mostrados =
                t.resumen.iter().copied().filter(|&i| t.cola.row_data(i).is_some_and(|a| a.estado == e)).collect();
        }
        poner_resultado(t, &v);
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

/// Un archivo de la tanda para abrir su carpeta: el primer EPUB del resumen o, si no hay, el primer PDF.
pub fn archivo_para_carpeta() -> Option<PathBuf> {
    TANDA.with(|t| {
        let t = t.borrow();
        let t = t.as_ref()?;
        t.mostrados
            .iter()
            .find_map(|&i| t.destinos[i].clone())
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
