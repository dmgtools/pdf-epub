//! Una sola ventana a la vez: si la app ya está abierta, la nueva le pasa sus archivos (los del menú contextual o
//! «Abrir con») y se cierra; la abierta los añade a la cola y se pone delante.
//!
//! La abierta escucha en 127.0.0.1, en un puerto libre, y apunta el puerto y una clave aleatoria en
//! `<carpeta de configuración>/instancia` (solo legible por el usuario). Un mensaje sin la clave se ignora: otro
//! usuario del mismo equipo no puede mandar archivos a esta ventana.
//!
//! Con el menú contextual, Windows abre un proceso por cada archivo elegido, todos a la vez. Para que solo uno abra
//! la ventana, la principal es la que consigue bloquear `<carpeta de configuración>/instancia.bloqueo`; las demás
//! esperan a que escuche y le pasan sus archivos. El sistema suelta el bloqueo al terminar el proceso, aunque falle.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SEPARADOR: u8 = 0;
/// Cuánto esperan las demás a que la principal escuche (arrancar la ventana tarda menos de un segundo).
const ESPERA: Duration = Duration::from_secs(15);
const MAXIMO: u64 = 4 << 20; // 4 MB de rutas como mucho

fn archivo() -> Option<PathBuf> {
    crate::ajustes::carpeta().map(|c| c.join("instancia"))
}

/// Clave aleatoria de 128 bits: `RandomState` se siembra con números aleatorios del sistema.
fn clave_nueva() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut clave = String::new();
    for i in 0..2u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u32(std::process::id());
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        clave.push_str(&format!("{:016x}", h.finish()));
    }
    clave
}

#[cfg(unix)]
fn ruta_a_bytes(p: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    p.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn ruta_a_bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().as_bytes().to_vec()
}

#[cfg(unix)]
fn bytes_a_ruta(b: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(b))
}

#[cfg(not(unix))]
fn bytes_a_ruta(b: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(b).into_owned())
}

/// Lo que una ventana le pide a la abierta: archivos y, si vienen del menú contextual, sus opciones.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Pedido {
    pub rutas: Vec<PathBuf>,
    /// «Solo esta carpeta» (`Some(false)`) o «Con subcarpetas» (`Some(true)`); `None`: lo de la configuración.
    pub subcarpetas: Option<bool>,
}

impl Pedido {
    /// Lee los argumentos de la línea de órdenes: `[--subcarpetas | --sin-subcarpetas] rutas…`. `--menu` (el menú
    /// contextual de las versiones con modo en segundo plano) se acepta y no hace nada.
    pub fn de_argumentos(argumentos: &[std::ffi::OsString]) -> Pedido {
        let mut p = Pedido::default();
        for a in argumentos {
            match a.to_str() {
                Some("--menu") => {}
                Some("--subcarpetas") => p.subcarpetas = Some(true),
                Some("--sin-subcarpetas") => p.subcarpetas = Some(false),
                // Completa, como las que llegan de otras ventanas (salen así en el resumen que se copia)
                _ => p.rutas.push(std::path::absolute(a).unwrap_or_else(|_| PathBuf::from(a))),
            }
        }
        p
    }

    /// Las opciones van en el mensaje como si fueran rutas que empiezan por «--»: las rutas van siempre completas
    /// (`/…` o `C:\…`), así que no se confunden.
    fn opciones(&self) -> Vec<&'static str> {
        let mut o = Vec::new();
        match self.subcarpetas {
            Some(true) => o.push("--subcarpetas"),
            Some(false) => o.push("--sin-subcarpetas"),
            None => {}
        }
        o
    }
}

/// Bloqueo de la ventana principal: mientras vive, esta es la ventana de la app.
pub struct Principal(#[allow(dead_code)] std::fs::File);

/// Decide quién abre la ventana. Devuelve `Some` si esta es la principal (debe abrirla y llamar a `escuchar`), o
/// `None` si ya le ha pasado el pedido a la principal (debe cerrarse). Si no hay manera de saberlo (sin carpeta de
/// configuración), abre su propia ventana.
pub fn arrancar(pedido: &Pedido) -> Option<Option<Principal>> {
    let Some(ruta) = crate::ajustes::carpeta().map(|c| c.join("instancia.bloqueo")) else { return Some(None) };
    if let Some(dir) = ruta.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(archivo) = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&ruta)
    else {
        return Some(None);
    };
    let inicio = std::time::Instant::now();
    loop {
        match archivo.try_lock() {
            Ok(()) => return Some(Some(Principal(archivo))),
            Err(std::fs::TryLockError::WouldBlock) => {}
            Err(_) => return Some(None),
        }
        // Otra es la principal: se le pasa el pedido en cuanto escuche
        if pasar_a_la_abierta(pedido) {
            return None;
        }
        if inicio.elapsed() > ESPERA {
            return Some(None);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Si ya hay una ventana abierta, le pasa el pedido y devuelve `true` (esta debe cerrarse).
fn pasar_a_la_abierta(pedido: &Pedido) -> bool {
    let Some(texto) = archivo().and_then(|a| std::fs::read_to_string(a).ok()) else { return false };
    let mut partes = texto.split_whitespace();
    let (Some(puerto), Some(clave)) = (partes.next().and_then(|p| p.parse::<u16>().ok()), partes.next()) else {
        return false;
    };
    let direccion = SocketAddr::from((Ipv4Addr::LOCALHOST, puerto));
    let Ok(mut conexion) = TcpStream::connect_timeout(&direccion, Duration::from_millis(500)) else { return false };
    let _ = conexion.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = conexion.set_write_timeout(Some(Duration::from_secs(3)));
    let mut mensaje = clave.as_bytes().to_vec();
    for o in pedido.opciones() {
        mensaje.push(SEPARADOR);
        mensaje.extend(o.as_bytes());
    }
    for r in &pedido.rutas {
        // La otra ventana tiene otra carpeta de trabajo: las rutas van completas
        let completa = std::path::absolute(r).unwrap_or_else(|_| r.clone());
        mensaje.push(SEPARADOR);
        mensaje.extend(ruta_a_bytes(&completa));
    }
    if conexion.write_all(&mensaje).is_err() || conexion.shutdown(std::net::Shutdown::Write).is_err() {
        return false;
    }
    let mut respuesta = [0u8; 2];
    conexion.read_exact(&mut respuesta).is_ok() && &respuesta == b"ok"
}

/// Esta es la ventana abierta: escucha en segundo plano y llama a `al_recibir` con lo que llegue (sin rutas si solo
/// se ha vuelto a abrir la app, para ponerla delante).
pub fn escuchar(al_recibir: impl Fn(Pedido) + Send + 'static) {
    let Some(ruta) = archivo() else { return };
    let Ok(escucha) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else { return };
    let Ok(direccion) = escucha.local_addr() else { return };
    let clave = clave_nueva();
    if guardar_privado(&ruta, &format!("{} {clave}\n", direccion.port())).is_err() {
        return;
    }
    let _ = PUERTO.set(direccion.port());
    std::thread::spawn(move || {
        for conexion in escucha.incoming().flatten() {
            // Cerrándose: no se contesta, y la otra lo vuelve a intentar con la siguiente ventana principal
            if CERRANDO.load(std::sync::atomic::Ordering::SeqCst) {
                continue;
            }
            if let Some(pedido) = leer_mensaje(conexion, &clave) {
                al_recibir(pedido);
            }
        }
    });
}

fn leer_mensaje(mut conexion: TcpStream, clave: &str) -> Option<Pedido> {
    conexion.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut datos = Vec::new();
    (&mut conexion).take(MAXIMO).read_to_end(&mut datos).ok()?;
    let mut partes = datos.split(|b| *b == SEPARADOR);
    let recibida = partes.next()?;
    // Comparación sin atajos, para no dar pistas de la clave por el tiempo de respuesta
    let iguales = recibida.len() == clave.len()
        && recibida.iter().zip(clave.as_bytes()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0;
    if !iguales {
        return None;
    }
    let mut pedido = Pedido::default();
    for p in partes.filter(|p| !p.is_empty()) {
        match p {
            b"--menu" => {}
            b"--subcarpetas" => pedido.subcarpetas = Some(true),
            b"--sin-subcarpetas" => pedido.subcarpetas = Some(false),
            _ => pedido.rutas.push(bytes_a_ruta(p)),
        }
    }
    let _ = conexion.write_all(b"ok");
    Some(pedido)
}

/// Escribe el archivo de la instancia legible solo por el usuario.
fn guardar_privado(ruta: &Path, texto: &str) -> std::io::Result<()> {
    if let Some(dir) = ruta.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut opciones = std::fs::OpenOptions::new();
    opciones.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opciones.mode(0o600);
    }
    let mut f = opciones.open(ruta)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    f.write_all(texto.as_bytes())
}

/// Puerto en el que escucha esta ventana.
static PUERTO: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
/// La ventana se está cerrando: ya no acepta pedidos.
static CERRANDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Al cerrar la ventana: deja de aceptar pedidos y borra el archivo de la instancia si sigue siendo el suyo. Después
/// hay que soltar el bloqueo (`Principal`), para que otra pueda ser la principal.
pub fn olvidar() {
    CERRANDO.store(true, std::sync::atomic::Ordering::SeqCst);
    let (Some(a), Some(nuestro)) = (archivo(), PUERTO.get()) else { return };
    let puerto = std::fs::read_to_string(&a).ok().and_then(|t| t.split_whitespace().next()?.parse::<u16>().ok());
    if puerto == Some(*nuestro) {
        let _ = std::fs::remove_file(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedido_de_argumentos_y_mensaje() {
        let args: Vec<std::ffi::OsString> =
            ["--menu", "--sin-subcarpetas", "/libros/a.pdf", "/libros"].iter().map(Into::into).collect();
        let p = Pedido::de_argumentos(&args);
        assert_eq!(p.subcarpetas, Some(false));
        // En Windows, completas, con la unidad: `C:\libros\a.pdf`
        assert_eq!(p.rutas, ["/libros/a.pdf", "/libros"].map(|r| std::path::absolute(r).unwrap()));
        assert_eq!(p.opciones(), vec!["--sin-subcarpetas"]);
        assert_eq!(Pedido::de_argumentos(&[]), Pedido::default());
    }

    #[test]
    fn claves_distintas() {
        let (a, b) = (clave_nueva(), clave_nueva());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }
}
