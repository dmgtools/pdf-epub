//! El actualizador por dentro, sin interfaz: busca la última versión en GitHub, la descarga y comprueba que es
//! auténtica (sección 11 del plan). La interfaz y la instalación de cada sistema están en `actualizaciones.rs`.
//!
//! - **Buscar:** una petición a la API de GitHub (`releases/latest`) sin enviar nada del usuario. Solo se mira la
//!   versión, la página de la versión y los archivos publicados.
//! - **Descargar:** primero `SHA256SUMS.txt` y la firma `<archivo>.minisig`; después el archivo, a `<archivo>.part`,
//!   calculando a la vez su SHA-256 y el BLAKE2b que firma minisign.
//! - **Comprobar:** el archivo solo se da por bueno si **coinciden la suma SHA-256 y la firma minisign** (con la clave
//!   pública de abajo) y si el comentario firmado nombra este mismo archivo (`file:<nombre>`). Así no sirve ni un
//!   archivo manipulado ni uno auténtico de otra versión con otro nombre. Si algo falla, se borra la descarga.
//!
//! Nombres de los archivos de cada versión (los publica la fase 8):
//!
//! | Instalación | Archivo |
//! |---|---|
//! | Windows, instalador | `pdf-epub-<v>-windows-x64-instalador.exe` |
//! | Linux, `.deb` | `pdf-epub_<v>_amd64.deb` |
//! | Linux, `.rpm` | `pdf-epub-<v>-1.x86_64.rpm` |
//! | Linux, AppImage | `pdf-epub-<v>-x86_64.AppImage` |
//! | Android | `pdf-epub-<v>-android-arm64.apk` |
//!
//! La versión portable de Windows y el `.tar.gz` de Linux no se actualizan solos: «Descargar» abre la página.

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};
pub use crate::paquete::Instalacion;
use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const REPOSITORIO: &str = "dmgtools/pdf-epub";

/// Clave pública minisign de las versiones publicadas. La secreta solo está en un *secret* de GitHub Actions y en la
/// copia del autor; nunca en el repositorio.
pub const CLAVE_PUBLICA: &str = "RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk";

/// Límites de tamaño: una respuesta manipulada no puede llenar la memoria ni el disco.
const MAX_JSON: u64 = 4 << 20;
const MAX_SUMAS: u64 = 64 << 10;
const MAX_FIRMA: u64 = 4 << 10;
const MAX_ARCHIVO: u64 = 1 << 30;

/// Una versión `mayor.menor.parche` («0.9.1», o «v0.9.1» como en las etiquetas de GitHub).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Solo cifras ASCII: «1.0.0-beta», «1.0», «١.٠.٠» o «1.0.0.0» no son versiones.
    pub fn leer(texto: &str) -> Option<Version> {
        let t = texto.trim();
        let t = t.strip_prefix('v').unwrap_or(t);
        let partes: Vec<&str> = t.split('.').collect();
        if partes.len() != 3 {
            return None;
        }
        let mut n = [0u32; 3];
        for (i, p) in partes.iter().enumerate() {
            if p.is_empty() || p.len() > 9 || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            n[i] = p.parse().ok()?;
        }
        Some(Version(n[0], n[1], n[2]))
    }

    /// La de esta app.
    pub fn actual() -> Version {
        Version::leer(nucleo::VERSION).unwrap_or(Version(0, 0, 0))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl Instalacion {
    /// Se actualiza sola con «Actualizar» (si no, «Descargar» abre la página de la versión).
    pub fn se_instala_sola(&self) -> bool {
        matches!(
            self,
            Instalacion::Instalador | Instalacion::Deb | Instalacion::Rpm | Instalacion::AppImage(_) | Instalacion::Apk
        )
    }

    /// Nombre del archivo de la versión `v` para esta instalación (y la arquitectura de este equipo).
    pub fn archivo(&self, v: Version) -> Option<String> {
        let arm = cfg!(target_arch = "aarch64");
        Some(match self {
            Instalacion::Instalador => format!("pdf-epub-{v}-windows-{}-instalador.exe", if arm { "arm64" } else { "x64" }),
            Instalacion::Deb => format!("pdf-epub_{v}_{}.deb", if arm { "arm64" } else { "amd64" }),
            Instalacion::Rpm => format!("pdf-epub-{v}-1.{}.rpm", if arm { "aarch64" } else { "x86_64" }),
            Instalacion::AppImage(_) => format!("pdf-epub-{v}-{}.AppImage", if arm { "aarch64" } else { "x86_64" }),
            Instalacion::Apk => format!("pdf-epub-{v}-android-{}.apk", if arm { "arm64" } else { "x86_64" }),
            Instalacion::Portable | Instalacion::TarGz | Instalacion::Desconocida => return None,
        })
    }
}

/// De dónde se descargan las versiones y con qué clave se comprueban.
#[derive(Debug, Clone)]
pub struct Origen {
    /// `…/repos/<repositorio>/releases/latest`
    pub api: String,
    /// Los archivos solo se descargan de direcciones que empiezan así.
    pub descargas: String,
    /// La página de la versión solo se abre si empieza así.
    pub paginas: String,
    pub clave: String,
    pub solo_https: bool,
}

impl Origen {
    pub fn github() -> Origen {
        Origen {
            api: format!("https://api.github.com/repos/{REPOSITORIO}/releases/latest"),
            descargas: format!("https://github.com/{REPOSITORIO}/releases/download/"),
            paginas: format!("https://github.com/{REPOSITORIO}/"),
            clave: CLAVE_PUBLICA.into(),
            solo_https: true,
        }
    }

    /// El de verdad. Solo al compilar con `--features pruebas-actualizacion` (nunca en las versiones publicadas) se
    /// puede cambiar, al compilar, por un servidor de pruebas (`PDF_EPUB_PRUEBAS_URL`, p. ej.
    /// `http://127.0.0.1:8765`, que imita a GitHub) y su clave (`PDF_EPUB_PRUEBAS_CLAVE`).
    pub fn actual() -> Origen {
        #[cfg(feature = "pruebas-actualizacion")]
        if let (Some(url), Some(clave)) = (option_env!("PDF_EPUB_PRUEBAS_URL"), option_env!("PDF_EPUB_PRUEBAS_CLAVE")) {
            return Origen::pruebas(url, clave);
        }
        Origen::github()
    }

    /// Un servidor que imita a GitHub en `base` (las mismas rutas).
    pub fn pruebas(base: &str, clave: &str) -> Origen {
        let base = base.trim_end_matches('/');
        Origen {
            api: format!("{base}/repos/{REPOSITORIO}/releases/latest"),
            descargas: format!("{base}/{REPOSITORIO}/releases/download/"),
            paginas: format!("{base}/{REPOSITORIO}/"),
            clave: clave.into(),
            solo_https: false,
        }
    }
}

/// Un archivo publicado en la versión.
#[derive(Debug, Clone, PartialEq)]
pub struct Recurso {
    pub nombre: String,
    pub url: String,
    pub tamano: u64,
}

/// La última versión publicada.
#[derive(Debug, Clone, PartialEq)]
pub struct Publicacion {
    pub version: Version,
    /// Su página en GitHub (novedades y descargas).
    pub pagina: String,
    /// El archivo para esta instalación, su `.minisig` y `SHA256SUMS.txt`. Si falta alguno, no se puede actualizar
    /// sola: «Descargar» abre la página.
    pub archivo: Option<Recurso>,
    pub firma: Option<Recurso>,
    pub sumas: Option<Recurso>,
}

impl Publicacion {
    /// Tiene todo lo necesario para descargarla y comprobarla.
    pub fn completa(&self) -> bool {
        self.archivo.is_some() && self.firma.is_some() && self.sumas.is_some()
    }
}

/// Por qué no se ha podido.
#[derive(Debug, Clone, PartialEq)]
pub enum Fallo {
    /// Sin conexión, GitHub no responde, respuesta rara…
    Red(String),
    /// La suma SHA-256 o la firma minisign no coinciden: el archivo no es auténtico.
    Firma(String),
    /// No se puede escribir la descarga.
    Escribir(String),
    /// La ha cancelado el usuario.
    Cancelado,
}

impl fmt::Display for Fallo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fallo::Red(e) | Fallo::Firma(e) | Fallo::Escribir(e) => f.write_str(e),
            Fallo::Cancelado => f.write_str("cancelado"),
        }
    }
}

fn red(e: impl fmt::Display) -> Fallo {
    Fallo::Red(e.to_string())
}

/// Lee la respuesta de `releases/latest` de la API de GitHub. Los archivos que no vienen de `origen.descargas` se
/// ignoran, y la página solo se acepta si es del repositorio.
pub fn leer_publicacion(json: &str, instalacion: &Instalacion, origen: &Origen) -> Result<Publicacion, Fallo> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| red(format!("respuesta de GitHub no válida: {e}")))?;
    let etiqueta = v["tag_name"].as_str().unwrap_or_default();
    let version = Version::leer(etiqueta).ok_or_else(|| red(format!("versión no válida: «{etiqueta}»")))?;
    let pagina = v["html_url"]
        .as_str()
        .filter(|p| p.starts_with(&origen.paginas))
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{}releases", origen.paginas));
    let recursos: Vec<Recurso> = v["assets"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|r| {
                    let nombre = r["name"].as_str()?;
                    let url = r["browser_download_url"].as_str()?;
                    // Solo de esta versión y de este repositorio, y sin rutas raras en el nombre
                    if !url.starts_with(&origen.descargas)
                        || nombre.contains(['/', '\\'])
                        || nombre.starts_with('.')
                        || !url.ends_with(&format!("/{nombre}"))
                    {
                        return None;
                    }
                    Some(Recurso { nombre: nombre.into(), url: url.into(), tamano: r["size"].as_u64().unwrap_or(0) })
                })
                .collect()
        })
        .unwrap_or_default();
    let buscar = |nombre: &str| recursos.iter().find(|r| r.nombre == nombre).cloned();
    let archivo = instalacion.archivo(version).and_then(|n| buscar(&n));
    let firma = archivo.as_ref().and_then(|a| buscar(&format!("{}.minisig", a.nombre)));
    let sumas = buscar("SHA256SUMS.txt");
    Ok(Publicacion { version, pagina, archivo, firma, sumas })
}

// rustls 0.23.48 marca ring como obsoleto porque no tiene intercambio de claves postcuántico (para eso propone
// aws-lc-rs, que necesita cmake y C++ para compilar en Android y en Windows). Aquí basta: lo que se instala no se fía
// de TLS, sino de la firma minisign.
#[allow(deprecated)]
fn agente(origen: &Origen) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(origen.solo_https)
        .user_agent(format!("pdf-epub/{}", nucleo::VERSION))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .max_redirects(5)
        .build()
        .into()
}

/// Busca la última versión. `Ok(None)` si el repositorio aún no tiene ninguna publicada.
pub fn buscar(origen: &Origen, instalacion: &Instalacion) -> Result<Option<Publicacion>, Fallo> {
    let respuesta = agente(origen)
        .get(&origen.api)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call();
    let mut respuesta = match respuesta {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(e) => return Err(red(e)),
    };
    let json = respuesta.body_mut().with_config().limit(MAX_JSON).read_to_string().map_err(red)?;
    leer_publicacion(&json, instalacion, origen).map(Some)
}

fn leer_texto(agente: &ureq::Agent, url: &str, maximo: u64) -> Result<String, Fallo> {
    let mut r = agente.get(url).call().map_err(red)?;
    r.body_mut().with_config().limit(maximo).read_to_string().map_err(red)
}

/// La suma de `nombre` en un `SHA256SUMS.txt` (líneas «<suma>  <archivo>», o «<suma> *<archivo>» en modo binario).
pub fn suma_de(sumas: &str, nombre: &str) -> Option<String> {
    sumas.lines().find_map(|l| {
        let (suma, archivo) = l.trim().split_once(char::is_whitespace)?;
        let archivo = archivo.trim_start();
        let archivo = archivo.strip_prefix('*').unwrap_or(archivo);
        (archivo == nombre && suma.len() == 64 && suma.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| suma.to_ascii_lowercase())
    })
}

/// El comentario firmado de minisign («timestamp:…\tfile:<nombre>\thashed») tiene que nombrar este archivo.
pub fn comentario_nombra(firma: &Signature, nombre: &str) -> bool {
    firma.trusted_comment().split('\t').any(|campo| campo.strip_prefix("file:") == Some(nombre))
}

/// Cómo va la descarga.
pub enum Paso {
    /// Bytes descargados y total (0 si no se sabe).
    Descargando(u64, u64),
    /// Descargado: comprobando la suma y la firma.
    Comprobando,
}

/// Descarga el archivo de la versión en `carpeta` y lo comprueba. Devuelve su ruta solo si la suma SHA-256 y la
/// firma minisign coinciden; si no, lo borra.
pub fn descargar(
    origen: &Origen,
    p: &Publicacion,
    carpeta: &Path,
    cancelado: &AtomicBool,
    aviso: &mut dyn FnMut(Paso),
) -> Result<PathBuf, Fallo> {
    let (Some(archivo), Some(firma), Some(sumas)) = (&p.archivo, &p.firma, &p.sumas) else {
        return Err(red("la versión no tiene el archivo para este sistema"));
    };
    let agente = agente(origen);

    // 1. La suma y la firma esperadas (archivos pequeños)
    let sumas = leer_texto(&agente, &sumas.url, MAX_SUMAS)?;
    let esperada =
        suma_de(&sumas, &archivo.nombre).ok_or_else(|| Fallo::Firma(format!("SHA256SUMS.txt no incluye {}", archivo.nombre)))?;
    let firma = leer_texto(&agente, &firma.url, MAX_FIRMA)?;
    let clave = PublicKey::from_base64(&origen.clave).map_err(|e| Fallo::Firma(format!("clave pública: {e}")))?;
    let firma = Signature::decode(&firma).map_err(|e| Fallo::Firma(format!("firma minisign no válida: {e}")))?;
    if !comentario_nombra(&firma, &archivo.nombre) {
        return Err(Fallo::Firma(format!("la firma no es de {}", archivo.nombre)));
    }
    let mut verificador =
        clave.verify_stream(&firma).map_err(|e| Fallo::Firma(format!("la firma no es de esta clave: {e}")))?;

    // 2. El archivo, a .part, con la SHA-256 y el BLAKE2b de minisign a la vez. Antes se vacía la carpeta: solo
    // guarda la última descarga
    let escribir = |e: std::io::Error| Fallo::Escribir(e.to_string());
    vaciar(carpeta);
    std::fs::create_dir_all(carpeta).map_err(escribir)?;
    let destino = carpeta.join(&archivo.nombre);
    let parte = carpeta.join(format!("{}.part", archivo.nombre));
    let resultado = (|| {
        let mut r = agente.get(&archivo.url).call().map_err(red)?;
        let total = r.body().content_length().unwrap_or(archivo.tamano);
        if total > MAX_ARCHIVO {
            return Err(red(format!("archivo demasiado grande ({total} bytes)")));
        }
        let mut lector = r.body_mut().with_config().limit(MAX_ARCHIVO).reader();
        let mut f = std::fs::File::create(&parte).map_err(escribir)?;
        let mut sha = Sha256::new();
        let mut buf = vec![0u8; 64 << 10];
        let mut hecho = 0u64;
        aviso(Paso::Descargando(0, total));
        loop {
            if cancelado.load(Ordering::Relaxed) {
                return Err(Fallo::Cancelado);
            }
            let n = match lector.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(red(e)),
            };
            sha.update(&buf[..n]);
            verificador.update(&buf[..n]);
            f.write_all(&buf[..n]).map_err(escribir)?;
            hecho += n as u64;
            aviso(Paso::Descargando(hecho, total));
        }
        f.sync_all().map_err(escribir)?;
        drop(f);
        aviso(Paso::Comprobando);
        let suma: String = sha.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if suma != esperada {
            return Err(Fallo::Firma(format!("la suma SHA-256 no coincide ({suma})")));
        }
        verificador.finalize().map_err(|e| Fallo::Firma(format!("la firma minisign no es válida: {e}")))?;
        std::fs::rename(&parte, &destino).map_err(escribir)?;
        Ok(destino.clone())
    })();
    if resultado.is_err() {
        let _ = std::fs::remove_file(&parte);
        let _ = std::fs::remove_file(&destino);
    }
    resultado
}

/// Borra las descargas anteriores (y los `.part` que hayan quedado).
pub fn vaciar(carpeta: &Path) {
    if let Ok(entradas) = std::fs::read_dir(carpeta) {
        for e in entradas.flatten() {
            if e.file_type().is_ok_and(|t| t.is_file()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Carpeta de las descargas: la caché del usuario en Linux, `%LOCALAPPDATA%` en Windows y la de la app en Android.
pub fn carpeta_descargas() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("pdf-epub").join("actualizacion"));
    #[cfg(target_os = "android")]
    return crate::android::carpeta_datos().map(|d| d.join("actualizacion"));
    #[cfg(all(unix, not(target_os = "android")))]
    return std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map(|c| c.join("pdf-epub").join("actualizacion"));
}

// ---- Lo que se recuerda entre una vez y otra: cuándo se buscó y qué versión se abrió la última vez ----

/// `<carpeta de configuración>/actualizaciones.txt`: `ultima_busqueda = <segundos>` y `version = <x.y.z>`.
fn archivo_estado() -> Option<PathBuf> {
    crate::ajustes::carpeta().map(|c| c.join("actualizaciones.txt"))
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Recuerdo {
    pub ultima_busqueda: u64,
    pub version: Option<Version>,
}

impl Recuerdo {
    pub fn leer() -> Recuerdo {
        let texto = archivo_estado().and_then(|r| std::fs::read_to_string(r).ok()).unwrap_or_default();
        Recuerdo::de_texto(&texto)
    }

    fn de_texto(texto: &str) -> Recuerdo {
        let mut r = Recuerdo::default();
        for linea in texto.lines() {
            let Some((clave, valor)) = linea.split_once('=') else { continue };
            match clave.trim() {
                "ultima_busqueda" => r.ultima_busqueda = valor.trim().parse().unwrap_or(0),
                "version" => r.version = Version::leer(valor),
                _ => {}
            }
        }
        r
    }

    pub fn guardar(&self) {
        let Some(ruta) = archivo_estado() else { return };
        if let Some(d) = ruta.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let version = self.version.map(|v| v.to_string()).unwrap_or_default();
        let texto = format!("ultima_busqueda = {}\nversion = {version}\n", self.ultima_busqueda);
        let temporal = ruta.with_extension("txt.part");
        if std::fs::write(&temporal, texto).is_ok() {
            let _ = std::fs::rename(&temporal, &ruta);
        }
    }
}

/// Segundos desde 1970.
pub fn ahora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Toca buscar: nunca se ha buscado, han pasado 24 horas o el reloj ha ido hacia atrás.
pub fn toca_buscar(ultima: u64, ahora: u64) -> bool {
    ultima == 0 || ahora < ultima || ahora - ultima >= 24 * 3600
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn versiones() {
        assert_eq!(Version::leer("v0.9.1"), Some(Version(0, 9, 1)));
        assert_eq!(Version::leer(" 1.10.0 "), Some(Version(1, 10, 0)));
        assert!(Version(1, 10, 0) > Version(1, 9, 9));
        assert!(Version(0, 9, 1) > Version(0, 9, 0));
        for mala in ["", "1.0", "1.0.0.0", "1.0.0-beta", "v", "1..0", "١.٠.٠", "+1.0.0", "1.0.x", "9999999999.0.0"] {
            assert_eq!(Version::leer(mala), None, "{mala}");
        }
        assert_eq!(Version(0, 9, 1).to_string(), "0.9.1");
    }

    #[test]
    fn que_se_actualiza_solo() {
        assert!(!Instalacion::TarGz.se_instala_sola());
        assert!(Instalacion::Deb.se_instala_sola());
        assert_eq!(Instalacion::Portable.archivo(Version(1, 0, 0)), None);
    }

    #[test]
    fn nombres_de_archivo() {
        let v = Version(0, 9, 1);
        if cfg!(target_arch = "x86_64") {
            assert_eq!(Instalacion::Instalador.archivo(v).unwrap(), "pdf-epub-0.9.1-windows-x64-instalador.exe");
            assert_eq!(Instalacion::Deb.archivo(v).unwrap(), "pdf-epub_0.9.1_amd64.deb");
            assert_eq!(Instalacion::Rpm.archivo(v).unwrap(), "pdf-epub-0.9.1-1.x86_64.rpm");
            assert_eq!(Instalacion::AppImage("/a".into()).archivo(v).unwrap(), "pdf-epub-0.9.1-x86_64.AppImage");
            assert_eq!(Instalacion::Apk.archivo(v).unwrap(), "pdf-epub-0.9.1-android-x86_64.apk");
        }
    }

    const JSON: &str = r#"{
        "tag_name": "v0.9.1",
        "html_url": "https://github.com/dmgtools/pdf-epub/releases/tag/v0.9.1",
        "body": "Novedades",
        "assets": [
            {"name": "pdf-epub_0.9.1_amd64.deb", "size": 1000,
             "browser_download_url": "https://github.com/dmgtools/pdf-epub/releases/download/v0.9.1/pdf-epub_0.9.1_amd64.deb"},
            {"name": "pdf-epub_0.9.1_amd64.deb.minisig", "size": 300,
             "browser_download_url": "https://github.com/dmgtools/pdf-epub/releases/download/v0.9.1/pdf-epub_0.9.1_amd64.deb.minisig"},
            {"name": "SHA256SUMS.txt", "size": 500,
             "browser_download_url": "https://github.com/dmgtools/pdf-epub/releases/download/v0.9.1/SHA256SUMS.txt"},
            {"name": "pdf-epub-0.9.1-1.x86_64.rpm", "size": 1000,
             "browser_download_url": "https://ejemplo.com/pdf-epub-0.9.1-1.x86_64.rpm"}
        ]
    }"#;

    #[test]
    fn publicacion_de_github() {
        let o = Origen::github();
        let p = leer_publicacion(JSON, &Instalacion::Deb, &o).unwrap();
        assert_eq!(p.version, Version(0, 9, 1));
        assert_eq!(p.pagina, "https://github.com/dmgtools/pdf-epub/releases/tag/v0.9.1");
        if cfg!(target_arch = "x86_64") {
            assert!(p.completa());
            assert_eq!(p.archivo.as_ref().unwrap().tamano, 1000);
        }
        // El .rpm viene de otro sitio: no se acepta
        let p = leer_publicacion(JSON, &Instalacion::Rpm, &o).unwrap();
        assert!(p.archivo.is_none() && !p.completa());
        // Portable: no hay archivo que descargar, pero sí la página
        let p = leer_publicacion(JSON, &Instalacion::Portable, &o).unwrap();
        assert!(p.archivo.is_none());
    }

    #[test]
    fn respuestas_raras() {
        let o = Origen::github();
        assert!(leer_publicacion("no es json", &Instalacion::Deb, &o).is_err());
        assert!(leer_publicacion(r#"{"tag_name": "nightly"}"#, &Instalacion::Deb, &o).is_err());
        // Sin página o con una de otro sitio: la de las versiones del repositorio
        let p = leer_publicacion(r#"{"tag_name": "v2.0.0", "html_url": "https://malo.com/"}"#, &Instalacion::Deb, &o).unwrap();
        assert_eq!(p.pagina, "https://github.com/dmgtools/pdf-epub/releases");
        assert!(p.archivo.is_none());
        // Un nombre con ruta no se acepta aunque la dirección sea buena
        let j = r#"{"tag_name": "v2.0.0", "assets": [{"name": "../x.deb",
            "browser_download_url": "https://github.com/dmgtools/pdf-epub/releases/download/v2.0.0/../x.deb"}]}"#;
        assert!(leer_publicacion(j, &Instalacion::Deb, &o).unwrap().archivo.is_none());
    }

    #[test]
    fn sumas() {
        let s = "a".repeat(64);
        let texto = format!("{s}  pdf-epub_0.9.1_amd64.deb\n{}  *otro.apk\n", "B".repeat(64));
        assert_eq!(suma_de(&texto, "pdf-epub_0.9.1_amd64.deb"), Some(s));
        assert_eq!(suma_de(&texto, "otro.apk"), Some("b".repeat(64)));
        assert_eq!(suma_de(&texto, "pdf-epub_0.9.1_amd64"), None);
        assert_eq!(suma_de("xyz  a.deb", "a.deb"), None);
    }

    /// Firma hecha con una clave de pruebas (solo su parte pública está aquí) sobre «hola\n» con el nombre «f.txt».
    const CLAVE_PRUEBAS: &str = "RWRxWt1Owotz+PPOwEfl0l3cOxZv1PP2+BXYEjrbuCMjbs6yN/huVrm1";
    const FIRMA_PRUEBAS: &str = "untrusted comment: signature from minisign secret key
RURxWt1Owotz+MIOOPpFTjlTdSSg/6WJ7xztEnliokBH3O0nIZsNIfbQKX7m5X92URt9AWBkG9q7VgNCgzP3CdBpYHZqJJZTaQU=
trusted comment: timestamp:1796831617\tfile:f.txt\thashed
8S3Ox7G3m3dR3UEkUfTa7vl49cjNsWrUkthKTEmhuoGWqgRRVzQ0uKEgweKTvC0Pe5o9RuJ9aziJZJZz1q9UBw==
";

    #[test]
    fn firma_minisign() {
        let clave = PublicKey::from_base64(CLAVE_PRUEBAS).unwrap();
        let firma = Signature::decode(FIRMA_PRUEBAS).unwrap();
        assert!(comentario_nombra(&firma, "f.txt"));
        assert!(!comentario_nombra(&firma, "g.txt"));
        let mut v = clave.verify_stream(&firma).unwrap();
        v.update(b"ho");
        v.update(b"la\n");
        assert!(v.finalize().is_ok());
        let mut v = clave.verify_stream(&firma).unwrap();
        v.update(b"hola!\n");
        assert!(v.finalize().is_err());
        // Con la clave de las versiones, esta firma no vale
        let buena = PublicKey::from_base64(CLAVE_PUBLICA).unwrap();
        assert!(buena.verify_stream(&firma).is_err());
    }

    #[test]
    fn recuerdo_y_cada_cuanto() {
        let r = Recuerdo { ultima_busqueda: 1_800_000_000, version: Some(Version(0, 9, 0)) };
        let texto = format!("ultima_busqueda = {}\nversion = {}\n", r.ultima_busqueda, r.version.unwrap());
        assert_eq!(Recuerdo::de_texto(&texto), r);
        assert_eq!(Recuerdo::de_texto("basura"), Recuerdo::default());
        assert!(toca_buscar(0, 100));
        assert!(!toca_buscar(1000, 1000 + 3600));
        assert!(toca_buscar(1000, 1000 + 24 * 3600));
        assert!(toca_buscar(1000, 500)); // el reloj ha ido hacia atrás
    }
}

/// Contra el GitHub de verdad (necesita internet): `cargo test -p pdf-epub-app -- --ignored github_de_verdad`. Usa
/// un repositorio público con versiones «vX.Y.Z» (el de la app es privado hasta la v1.0).
#[cfg(test)]
mod en_internet {
    use super::*;

    #[test]
    #[ignore = "necesita internet"]
    fn github_de_verdad() {
        let mut o = Origen::github();
        o.api = "https://api.github.com/repos/slint-ui/slint/releases/latest".into();
        o.paginas = "https://github.com/slint-ui/slint/".into();
        let p = buscar(&o, &Instalacion::Deb).expect("no responde").expect("sin versiones");
        eprintln!("última versión de Slint: {} ({})", p.version, p.pagina);
        assert!(p.version >= Version(1, 19, 0));
        assert!(p.pagina.starts_with("https://github.com/slint-ui/slint/releases/tag/"));
        // Sus archivos no son de este repositorio: no se aceptan
        assert!(p.archivo.is_none() && p.sumas.is_none());
    }
}
