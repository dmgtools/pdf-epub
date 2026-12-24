//! Arrastrar y soltar archivos en Linux con Wayland.
//!
//! winit 0.30 solo da `HoveredFile` y `DroppedFile` en Windows, macOS y X11: en Wayland (la sesión por defecto de
//! GNOME y KDE en Ubuntu, Fedora, AlmaLinux, Debian…) no recibe nada. Aquí se escucha el arrastre con el protocolo
//! de Wayland (`wl_data_device`), en una cola propia sobre la misma conexión que la ventana (como hace el
//! portapapeles de Slint, smithay-clipboard) y en un hilo aparte: se acepta `text/uri-list` y, al soltar, se leen
//! las direcciones `file://` y se pasan a la ventana. En X11 lo sigue haciendo winit (escritorio.rs).

use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Read;
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::sync::Arc;

use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};

/// Tipo de los archivos arrastrados desde un gestor de archivos (Nautilus, Dolphin, Nemo, Thunar…).
const LISTA_URI: &str = "text/uri-list";

/// Lo que pasa con el arrastre.
pub enum Suceso {
    /// Hay algo encima de la ventana (`true`: son archivos que se pueden soltar) o se ha ido (`false`).
    Encima(bool),
    /// Se han soltado estos archivos y carpetas.
    Soltados(Vec<PathBuf>),
}

type Aviso = Arc<dyn Fn(Suceso) + Send + Sync>;

/// Empieza a escuchar arrastres en la conexión de Wayland de la ventana.
///
/// # Safety
///
/// `display` es el `wl_display` de la ventana (el de winit): tiene que durar lo que el proceso.
pub unsafe fn empezar(display: *mut c_void, aviso: impl Fn(Suceso) + Send + Sync + 'static) {
    // SAFETY: lo garantiza quien llama: el wl_display de winit vive mientras viva la app
    let conexion = Connection::from_backend(unsafe { Backend::from_foreign_display(display.cast()) });
    let (globales, mut cola) = match registry_queue_init::<Estado>(&conexion) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("arrastrar y soltar (Wayland): {e}");
            return;
        }
    };
    let qh = cola.handle();
    let Ok(gestor) = globales.bind::<WlDataDeviceManager, _, _>(&qh, 1..=3, ()) else {
        eprintln!("arrastrar y soltar (Wayland): el compositor no tiene wl_data_device_manager");
        return;
    };
    let mut estado = Estado {
        version: gestor.version(),
        gestor,
        conexion: conexion.clone(),
        tipos: HashMap::new(),
        actual: None,
        aviso: Arc::new(aviso),
    };
    // Un dispositivo de arrastre por cada asiento (teclado y ratón) que haya ahora o que aparezca después
    globales.contents().with_list(|lista| {
        for g in lista.iter().filter(|g| g.interface == WlSeat::interface().name) {
            estado.nuevo_asiento(globales.registry(), g.name, g.version, &qh);
        }
    });
    let _ = std::thread::Builder::new().name("soltar-wayland".into()).spawn(move || {
        while cola.blocking_dispatch(&mut estado).is_ok() {}
    });
}

struct Estado {
    gestor: WlDataDeviceManager,
    version: u32,
    conexion: Connection,
    /// Tipos que ofrece cada `wl_data_offer` (llegan justo después de crearse).
    tipos: HashMap<ObjectId, Vec<String>>,
    /// Lo que se está arrastrando encima de la ventana, y si son archivos.
    actual: Option<(WlDataOffer, bool)>,
    aviso: Aviso,
}

impl Estado {
    fn nuevo_asiento(&mut self, registro: &WlRegistry, nombre: u32, version: u32, qh: &QueueHandle<Self>) {
        let asiento = registro.bind::<WlSeat, _, _>(nombre, version.min(5), qh, ());
        self.gestor.get_data_device(&asiento, qh, ());
    }

    fn olvidar(&mut self, oferta: WlDataOffer) {
        self.tipos.remove(&oferta.id());
        oferta.destroy();
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Estado {
    fn event(
        estado: &mut Self,
        registro: &WlRegistry,
        evento: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = evento
            && interface == WlSeat::interface().name
        {
            estado.nuevo_asiento(registro, name, version, qh);
        }
    }
}

impl Dispatch<WlSeat, ()> for Estado {
    fn event(_: &mut Self, _: &WlSeat, _: <WlSeat as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlDataDeviceManager, ()> for Estado {
    fn event(
        _: &mut Self,
        _: &WlDataDeviceManager,
        _: <WlDataDeviceManager as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlDataOffer, ()> for Estado {
    fn event(
        estado: &mut Self,
        oferta: &WlDataOffer,
        evento: wl_data_offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = evento {
            estado.tipos.entry(oferta.id()).or_default().push(mime_type);
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Estado {
    fn event(
        estado: &mut Self,
        _: &WlDataDevice,
        evento: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match evento {
            wl_data_device::Event::DataOffer { id } => {
                estado.tipos.insert(id.id(), Vec::new());
            }
            wl_data_device::Event::Enter { serial, id, .. } => {
                if let Some((anterior, _)) = estado.actual.take() {
                    estado.olvidar(anterior);
                }
                let Some(oferta) = id else { return };
                let archivos = estado.tipos.get(&oferta.id()).is_some_and(|t| t.iter().any(|t| t == LISTA_URI));
                if archivos {
                    oferta.accept(serial, Some(LISTA_URI.into()));
                    // Desde la versión 3 hay que decir qué se hace con lo soltado: si no, el compositor lo cancela
                    if estado.version >= 3 {
                        oferta.set_actions(DndAction::Copy, DndAction::Copy);
                    }
                } else {
                    oferta.accept(serial, None);
                }
                estado.actual = Some((oferta, archivos));
                (estado.aviso)(Suceso::Encima(archivos));
            }
            wl_data_device::Event::Leave => {
                if let Some((oferta, _)) = estado.actual.take() {
                    estado.olvidar(oferta);
                }
                (estado.aviso)(Suceso::Encima(false));
            }
            wl_data_device::Event::Drop => {
                (estado.aviso)(Suceso::Encima(false));
                match estado.actual.take() {
                    Some((oferta, true)) => {
                        estado.tipos.remove(&oferta.id());
                        recibir(oferta, estado.version, estado.conexion.clone(), estado.aviso.clone());
                    }
                    Some((oferta, false)) => estado.olvidar(oferta),
                    None => {}
                }
            }
            // El portapapeles no interesa aquí (lo lleva Slint): la oferta se suelta al momento
            wl_data_device::Event::Selection { id: Some(oferta) } => estado.olvidar(oferta),
            _ => {}
        }
    }

    wayland_client::event_created_child!(Estado, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);
}

/// Pide la lista de archivos soltados y la lee en otro hilo (la escribe el gestor de archivos por una tubería, y no
/// lo hace hasta que le llega la petición: no puede esperar en el hilo que atiende los eventos).
fn recibir(oferta: WlDataOffer, version: u32, conexion: Connection, aviso: Aviso) {
    let (mut lector, escritor) = match std::io::pipe() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("arrastrar y soltar (Wayland): {e}");
            oferta.destroy();
            return;
        }
    };
    oferta.receive(LISTA_URI.into(), escritor.as_fd());
    drop(escritor);
    let _ = conexion.flush();
    let _ = std::thread::Builder::new().name("soltar-wayland-lectura".into()).spawn(move || {
        let mut datos = Vec::new();
        let _ = lector.read_to_end(&mut datos);
        if version >= 3 {
            oferta.finish();
        }
        oferta.destroy();
        let _ = conexion.flush();
        let rutas = rutas_de_lista_uri(&datos);
        if !rutas.is_empty() {
            aviso(Suceso::Soltados(rutas));
        }
    });
}

/// Rutas locales de una lista `text/uri-list` (RFC 2483): una dirección por línea, `#` para comentarios y solo las
/// `file://` (con `localhost` o sin máquina), con los `%XX` descodificados.
fn rutas_de_lista_uri(datos: &[u8]) -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    datos
        .split(|&b| b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .filter(|l| !l.is_empty() && !l.starts_with(b"#"))
        .filter_map(|l| l.strip_prefix(b"file://"))
        .filter_map(|resto| {
            // file:///ruta o file://localhost/ruta; otra máquina no es un archivo local
            let barra = resto.iter().position(|&b| b == b'/')?;
            let maquina = &resto[..barra];
            (maquina.is_empty() || maquina.eq_ignore_ascii_case(b"localhost")).then(|| &resto[barra..])
        })
        .map(|ruta| PathBuf::from(std::ffi::OsString::from_vec(descodificar(ruta))))
        .collect()
}

/// Descodifica los `%XX` de una dirección (los bytes que quedan son los del nombre del archivo, UTF-8 o no).
fn descodificar(texto: &[u8]) -> Vec<u8> {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut salida = Vec::with_capacity(texto.len());
    let mut i = 0;
    while i < texto.len() {
        if texto[i] == b'%'
            && let (Some(a), Some(b)) = (texto.get(i + 1).and_then(|&b| hex(b)), texto.get(i + 2).and_then(|&b| hex(b)))
        {
            salida.push(a << 4 | b);
            i += 3;
        } else {
            salida.push(texto[i]);
            i += 1;
        }
    }
    salida
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lista_de_archivos_de_un_gestor() {
        let datos = b"# soltado desde Nautilus\r\nfile:///home/ana/Libros/Una%20novela.pdf\r\n\
            file://localhost/home/ana/Mis%20PDF\r\nfile://otra-maquina/home/x.pdf\r\nhttps://ejemplo.org/a.pdf\r\n\
            file:///home/ana/Cr%C3%B2niques%20%2350%25.pdf\n";
        assert_eq!(
            rutas_de_lista_uri(datos),
            vec![
                PathBuf::from("/home/ana/Libros/Una novela.pdf"),
                PathBuf::from("/home/ana/Mis PDF"),
                PathBuf::from("/home/ana/Cròniques #50%.pdf"),
            ]
        );
    }

    #[test]
    fn porcentajes_raros_se_dejan_como_estan() {
        assert_eq!(descodificar(b"a%2"), b"a%2");
        assert_eq!(descodificar(b"100%zz"), b"100%zz");
        assert_eq!(descodificar(b"%41%42"), b"AB");
    }
}
