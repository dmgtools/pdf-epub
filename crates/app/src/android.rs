//! «Conversor PDF a EPUB» en Android: la misma ventana de Slint (con el estilo Material) dentro de la actividad
//! `MainActivity` (android/java/), a la que se le pide por JNI lo que solo puede hacer Java: los selectores de
//! archivos y carpetas, el permiso «Acceso a todos los archivos», abrir el EPUB con el lector, el portapapeles y
//! las notificaciones del servicio en primer plano.
//!
//! La actividad nunca llama a Rust: guarda lo que llega (PDF de «Abrir con» o «Compartir», archivos elegidos,
//! «Cancelar» de la notificación) y un temporizador de Rust lo recoge cada 300 ms. Lo único de Java que llama a Rust
//! es el servicio aislado (`Aislado.java`), en otro proceso, para leer el PDF que le da la app.

use crate::*;
use jni::objects::{JObject, JString, JValue, JValueOwned};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};
use slint::android::AndroidApp;
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::Cell;
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

/// La actividad de ahora. Cambia si Android la cierra (con «Atrás») y la vuelve a abrir en el mismo proceso: entonces
/// `android_main` empieza otra vez y la de antes ya no sirve.
static ACTIVIDAD: RwLock<Option<Arc<Global<JObject<'static>>>>> = RwLock::new(None);
static CARPETA_DATOS: OnceLock<PathBuf> = OnceLock::new();

thread_local! {
    /// La ventana, para los textos que se mandan a Java (todo se llama desde el hilo de Slint)
    static VENTANA: std::cell::RefCell<slint::Weak<Ventana>> = Default::default();
}

type Resultado<T> = jni::errors::Result<T>;

/// Llama a la actividad desde el hilo actual. `None` si algo falla (la app sigue; solo se pierde esa llamada).
fn con_actividad<T>(f: impl FnOnce(&mut Env<'_>, &JObject<'static>) -> Resultado<T>) -> Option<T> {
    let actividad = ACTIVIDAD.read().ok()?.clone()?;
    let vm = JavaVM::singleton().ok()?;
    vm.attach_current_thread(|env| f(env, actividad.as_obj())).ok()
}

fn a_texto(env: &mut Env<'_>, valor: JValueOwned<'_>) -> Resultado<String> {
    let objeto = valor.l()?;
    let cadena = env.cast_local::<JString>(objeto)?;
    cadena.try_to_string(env)
}

/// Llama a un método de la actividad sin argumentos que no devuelve nada.
macro_rules! java_v {
    ($metodo:literal) => {
        con_actividad(|env, a| env.call_method(a, jni_str!($metodo), jni_sig!("()V"), &[]).map(|_| ()))
    };
}

/// Llama a un método de la actividad con argumentos de texto que no devuelve nada.
macro_rules! java_textos {
    ($metodo:literal, $firma:literal $(, $texto:expr)+ $(; $entero:expr)?) => {
        con_actividad(|env, a| {
            let textos = [$(env.new_string($texto)?),+];
            #[allow(unused_mut)]
            let mut args: Vec<JValue> = textos.iter().map(|t| JValue::Object(t)).collect();
            $(args.push(JValue::Int($entero));)?
            env.call_method(a, jni_str!($metodo), jni_sig!($firma), &args).map(|_| ())
        })
    };
}

fn java_bool(metodo: &'static str) -> bool {
    con_actividad(|env, a| match metodo {
        "tieneAccesoTotal" => env.call_method(a, jni_str!("tieneAccesoTotal"), jni_sig!("()Z"), &[])?.z(),
        "cancelacionPedida" => env.call_method(a, jni_str!("cancelacionPedida"), jni_sig!("()Z"), &[])?.z(),
        "puedeInstalarApks" => env.call_method(a, jni_str!("puedeInstalarApks"), jni_sig!("()Z"), &[])?.z(),
        _ => Ok(false),
    })
    .unwrap_or(false)
}

// ---- Lo que usa el resto de la app (sistema.rs y ajustes.rs) ----

/// Carpeta privada de la app (configuración y modelos del OCR).
pub fn carpeta_datos() -> Option<PathBuf> {
    CARPETA_DATOS.get().cloned()
}

/// Los modelos del OCR, que la actividad copia de los assets del APK (ONNX Runtime va en el APK, junto a la app).
pub fn carpeta_ocr() -> Option<PathBuf> {
    carpeta_datos().map(|d| d.join("ocr"))
}

pub fn abrir(ruta: &str) {
    java_textos!("abrir", "(Ljava/lang/String;)V", ruta);
}

/// Abre la carpeta del archivo. Si el móvil no tiene con qué abrirla allí, se abre su gestor de archivos y se avisa de
/// en qué carpeta está («Download/Libros»).
pub fn mostrar_carpeta(ruta: &std::path::Path) {
    let carpeta = ruta.parent().unwrap_or(ruta);
    let visible = ["/storage/emulated/0", "/sdcard"]
        .iter()
        .find_map(|raiz| carpeta.strip_prefix(raiz).ok())
        .unwrap_or(carpeta);
    let aviso = VENTANA
        .with_borrow(|v| v.upgrade())
        .map(|v| v.global::<Textos>().invoke_epub_estan_en(visible.to_string_lossy().as_ref().into()))
        .unwrap_or_default();
    java_textos!("mostrarCarpeta", "(Ljava/lang/String;Ljava/lang/String;)V", &ruta.to_string_lossy(), aviso.as_str());
}

pub fn copiar(texto: &str) {
    java_textos!("copiar", "(Ljava/lang/String;)V", texto);
}

/// Tamaño de la letra de Android (Ajustes › Pantalla › Tamaño de la fuente), en %.
pub fn tamano_letra() -> i32 {
    let escala = con_actividad(|env, a| env.call_method(a, jni_str!("escalaLetra"), jni_sig!("()F"), &[])?.f());
    escala.filter(|e| e.is_finite() && *e > 0.0).map_or(100, |e| (e * 100.0).round() as i32)
}

/// Actualizador: ¿se puede abrir el instalador de Android? («Instalar apps desconocidas»)
#[cfg(feature = "actualizador")]
pub fn puede_instalar_apks() -> bool {
    java_bool("puedeInstalarApks")
}

/// Actualizador: abre los ajustes de «Instalar apps desconocidas» de la app.
#[cfg(feature = "actualizador")]
pub fn pedir_permiso_instalar() {
    java_v!("pedirPermisoInstalar");
}

/// Actualizador: abre el instalador de Android con el APK ya comprobado.
#[cfg(feature = "actualizador")]
pub fn instalar_apk(ruta: &std::path::Path) {
    java_textos!("instalarApk", "(Ljava/lang/String;)V", &ruta.to_string_lossy());
}

fn acceso_total() -> bool {
    java_bool("tieneAccesoTotal")
}

// ---- El proceso aislado en el que se leen los PDF ----

/// Lanza y suelta los servicios aislados con la actividad (Java).
struct LanzadorJava;

impl aislado::Lanzador for LanzadorJava {
    fn lanzar(&self, canal: BorrowedFd, pdf: BorrowedFd, ocr: Option<[BorrowedFd; 3]>) -> Option<i32> {
        let [det, rec, dict] = ocr.map_or([-1; 3], |o| o.map(|f| f.as_raw_fd()));
        let numeros = [canal.as_raw_fd(), pdf.as_raw_fd(), det, rec, dict].map(JValue::Int);
        con_actividad(|env, a| env.call_method(a, jni_str!("lanzarAislado"), jni_sig!("(IIIII)I"), &numeros)?.i()).filter(|id| *id > 0)
    }

    fn soltar(&self, id: i32) {
        con_actividad(|env, a| env.call_method(a, jni_str!("soltarAislado"), jni_sig!("(I)V"), &[JValue::Int(id)]).map(|_| ()));
    }
}

/// El servicio aislado (otro proceso, sin permisos): lee el PDF con lo que le ha dado la app, abierto. Los números que
/// no llegan son -1 (sin OCR).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_danimagan_pdfepub_Aislado_leer(
    _env: *mut jni::sys::JNIEnv,
    _clase: jni::sys::jclass,
    canal: jni::sys::jint,
    pdf: jni::sys::jint,
    det: jni::sys::jint,
    rec: jni::sys::jint,
    dict: jni::sys::jint,
) {
    // SAFETY: Java los ha soltado (detachFd) para dárselos a Rust, que pasa a ser su dueño
    let fd = |n: jni::sys::jint| (n >= 0).then(|| unsafe { OwnedFd::from_raw_fd(n) });
    let (Some(canal), Some(pdf)) = (fd(canal), fd(pdf)) else { return };
    let ocr = match (fd(det), fd(rec), fd(dict)) {
        (Some(d), Some(r), Some(c)) => Some([d, r, c]),
        _ => None,
    };
    aislado::atender(canal, pdf, ocr);
}

// ---- La app ----

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    // La máquina virtual de Java y la actividad (como hace Slint), para llamarla después desde cualquier sitio
    // SAFETY: android-activity da un puntero válido a la JavaVM durante toda la vida de la app
    let vm = JavaVM::singleton().unwrap_or_else(|_| unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) });
    let actividad = vm.attach_current_thread(|env| -> Resultado<Global<JObject<'static>>> {
        // SAFETY: android-activity da una referencia válida a la actividad mientras viva la app
        let local = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        env.new_global_ref(local)
    });
    if let Ok(a) = actividad
        && let Ok(mut actual) = ACTIVIDAD.write()
    {
        *actual = Some(Arc::new(a));
    }
    let datos = con_actividad(|env, a| {
        let v = env.call_method(a, jni_str!("carpetaDatos"), jni_sig!("()Ljava/lang/String;"), &[])?;
        a_texto(env, v)
    });
    if let Some(d) = datos {
        let _ = CARPETA_DATOS.set(PathBuf::from(d));
    }
    aislado::usar_lanzador(Box::new(LanzadorJava));

    slint::android::init(app).expect("no se puede iniciar Slint");
    let a = ajustes::cargar();
    // El idioma, después de crear la ventana: antes Slint aún no tiene cargadas las traducciones
    let ventana = Ventana::new().expect("no se puede crear la ventana");
    sistema::aplicar_idioma(a.idioma_app);
    VENTANA.set(ventana.as_weak());
    ventana.set_ajustes(a);
    ventana.set_version(nucleo::VERSION.into());
    ventana.set_en_android(true);
    ventana.set_proteccion(0);
    ventana.set_tamano_sistema(sistema::tamano_texto().porcentaje);
    ventana.set_falta_permiso(!acceso_total());

    let trabajo = Rc::new(trabajo::Trabajo::nuevo(&ventana));
    comun::conectar(&ventana, &trabajo, |_| {});
    ventana.on_elegir_pdf(|| {
        java_v!("elegirPdf");
    });
    let d = ventana.as_weak();
    ventana.on_elegir_carpeta(move || {
        if acceso_total() {
            java_v!("elegirCarpeta");
        } else if let Some(v) = d.upgrade() {
            // Sin el permiso no se puede leer una carpeta: se dice y se enseña el aviso con «Dar permiso»
            v.set_mensaje_inicio(v.global::<Textos>().get_carpeta_necesita_permiso());
            v.set_falta_permiso(true);
        }
    });
    ventana.on_dar_permiso(|| {
        java_v!("pedirAccesoTotal");
    });
    ventana.on_salir(|| {
        java_v!("salir");
    });

    let vigilante = Timer::default();
    let notificacion = Rc::new(Notificacion::default());
    let vueltas = Cell::new(0u32);
    let d = ventana.as_weak();
    vigilante.start(TimerMode::Repeated, Duration::from_millis(300), move || {
        let Some(v) = d.upgrade() else { return };
        recoger(&v, &notificacion);
        if java_bool("cancelacionPedida") {
            v.invoke_cancelar();
        }
        notificacion.vigilar(&v);
        // Cada 1,5 s: el permiso (al volver de Ajustes) y el tamaño de la letra (si se cambia en Android)
        vueltas.set(vueltas.get().wrapping_add(1));
        if vueltas.get().is_multiple_of(5) {
            if v.get_falta_permiso() && acceso_total() {
                v.set_falta_permiso(false);
                v.set_mensaje_inicio(Default::default());
            }
            let tamano = sistema::tamano_texto().porcentaje;
            if tamano != v.get_tamano_sistema() {
                v.set_tamano_sistema(tamano);
            }
        }
    });

    ventana.run().expect("la ventana ha fallado");
    trabajo.esperar(Duration::from_secs(5));
}

/// Recoge los PDF y carpetas que ha dejado la actividad y los pone en la cola. Los que llegan de fuera («Abrir con»,
/// «Compartir») se convierten en segundo plano si así está en Configuración: la app se va al fondo y solo se ven las
/// notificaciones.
fn recoger(v: &Ventana, notificacion: &Notificacion) {
    let Some(texto) = con_actividad(|env, a| {
        let r = env.call_method(a, jni_str!("tomarPendientes"), jni_sig!("()Ljava/lang/String;"), &[])?;
        a_texto(env, r)
    }) else {
        return;
    };
    if texto.is_empty() {
        return;
    }
    let (mut de_fuera, mut elegidas, mut ilegibles) = (Vec::new(), Vec::new(), Vec::new());
    for linea in texto.lines() {
        if let Some(r) = linea.strip_prefix('A') {
            de_fuera.push(PathBuf::from(r));
        } else if let Some(r) = linea.strip_prefix('E') {
            elegidas.push(PathBuf::from(r));
        } else if let Some(nombre) = linea.strip_prefix('X') {
            ilegibles.push(nombre.to_string());
        }
    }
    // Lo que no se ha podido leer (un adjunto que ya no está, una nube sin conexión…) se dice en Inicio
    let mensaje = match ilegibles.as_slice() {
        [] => Default::default(),
        [uno] => v.global::<Textos>().invoke_no_se_puede_leer(uno.into()),
        varios => v.global::<Textos>().invoke_no_se_pueden_leer(varios.len() as i32),
    };
    v.set_mensaje_inicio(mensaje);
    if !de_fuera.is_empty() {
        v.invoke_soltar_rutas(rutas_a_modelo(&de_fuera), -1);
        if v.get_ajustes().segundo_plano {
            // El servicio tiene que empezar antes de irse al fondo: Android no deja empezarlo después
            notificacion.empezar(v);
            java_v!("aSegundoPlano");
        }
    }
    if !elegidas.is_empty() {
        v.invoke_soltar_rutas(rutas_a_modelo(&elegidas), -1);
    }
}

fn rutas_a_modelo(rutas: &[PathBuf]) -> slint::ModelRc<slint::SharedString> {
    let v: Vec<slint::SharedString> = rutas.iter().map(|r| r.to_string_lossy().into_owned().into()).collect();
    slint::ModelRc::from(Rc::new(slint::VecModel::from(v)))
}

/// Notificación de progreso (con el servicio en primer plano) mientras se convierte, y la del final.
#[derive(Default)]
struct Notificacion {
    activa: Cell<bool>,
    /// Tandas terminadas cuando empezó: cuando haya más, ha terminado
    desde: Cell<u32>,
}

impl Notificacion {
    fn empezar(&self, v: &Ventana) {
        if self.activa.get() {
            return;
        }
        let t = v.global::<Textos>();
        let titulo = t.invoke_convirtiendo_n(0, v.get_total().max(1));
        java_textos!(
            "empezarServicio",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            t.get_canal_progreso().as_str(),
            t.get_cancelar().as_str(),
            titulo.as_str()
        );
        self.activa.set(true);
        self.desde.set(trabajo::tandas_terminadas());
    }

    fn vigilar(&self, v: &Ventana) {
        if !self.activa.get() {
            if v.get_pantalla() == Pantalla::Convirtiendo {
                self.empezar(v);
            } else {
                return;
            }
        }
        let t = v.global::<Textos>();
        if trabajo::tandas_terminadas() <= self.desde.get() {
            let titulo = t.invoke_convirtiendo_n(v.get_hechos(), v.get_total().max(1));
            let milesimas = (v.get_progreso().clamp(0.0, 1.0) * 1000.0) as i32;
            java_textos!(
                "progreso",
                "(Ljava/lang/String;Ljava/lang/String;I)V",
                titulo.as_str(),
                v.get_actual().as_str();
                milesimas
            );
            return;
        }
        // Ha terminado: «Conversión terminada · 5 PDF convertidos · 24 s», o el aviso de Inicio si no había PDF. Si se
        // ha cancelado antes de terminar ninguno, se vuelve a Inicio sin aviso y la notificación solo se quita
        self.activa.set(false);
        let en_resumen = v.get_pantalla() == Pantalla::Resumen;
        let titulo = if en_resumen && v.get_cancelado() { t.get_conversion_cancelada() } else { t.get_conversion_terminada() };
        let texto = if en_resumen {
            t.invoke_cabecera_resumen(v.get_recuento(), v.get_total(), v.get_duracion())
        } else {
            v.get_mensaje_inicio()
        };
        // Un solo libro: al tocar la notificación se abre con el lector
        let r = v.get_recuento();
        let correctos = r.convertidos + r.ya_existian + r.revisar_ocr + r.como_imagenes;
        let epub = if en_resumen && v.get_total() == 1 && correctos == 1 {
            trabajo::epub_mostrado(0).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
        } else {
            String::new()
        };
        java_textos!(
            "terminar",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            t.get_conversion_terminada().as_str(),
            titulo.as_str(),
            texto.as_str(),
            epub.as_str()
        );
    }
}
