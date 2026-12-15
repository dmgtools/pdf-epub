//! Configuración guardada: un archivo `config.toml` en la carpeta de configuración del usuario.
//!
//! - Windows: `%APPDATA%\pdf-epub\config.toml`
//! - Linux: `$XDG_CONFIG_HOME/pdf-epub/config.toml` (normalmente `~/.config/pdf-epub/config.toml`)
//!
//! Es TOML válido, pero solo con `clave = número` y `clave = true/false`, así que se lee y se escribe a mano. Si
//! falta una clave o tiene un valor raro, se usa el valor por defecto.

use crate::Ajustes;
use std::path::PathBuf;

/// Carpeta de configuración de la app (se crea al guardar).
pub fn carpeta() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "android")]
    return crate::android::carpeta_datos();
    #[cfg(all(unix, not(target_os = "android")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    #[cfg(not(target_os = "android"))]
    return base.map(|b| b.join("pdf-epub"));
}

fn ruta() -> Option<PathBuf> {
    carpeta().map(|c| c.join("config.toml"))
}

pub fn por_defecto() -> Ajustes {
    Ajustes {
        modo: 0,
        ocr: 0,
        idioma_libros: 0,
        imagenes: true,
        calidad: 1,
        portada: true,
        quitar_cabeceras: true,
        notas_emergentes: true,
        estilo: 0,
        si_existe: 0,
        subcarpetas: true,
        // Activado en lo que se instala; desactivado en lo portable (paquete.rs)
        menu_contextual: crate::paquete::Instalacion::detectar().menu_contextual_por_defecto(),
        abrir_carpeta: false,
        idioma_app: 0,
        tema: 0,
        tamano_texto: 0,
        actualizaciones: true,
        limites: 0,
    }
}

/// Lee la configuración guardada (o la de por defecto si no hay).
pub fn cargar() -> Ajustes {
    let texto = ruta().and_then(|r| std::fs::read_to_string(r).ok()).unwrap_or_default();
    desde_texto(&texto)
}

fn desde_texto(texto: &str) -> Ajustes {
    let mut a = por_defecto();
    for linea in texto.lines() {
        let linea = linea.trim();
        if linea.starts_with('#') {
            continue;
        }
        let Some((clave, valor)) = linea.split_once('=') else { continue };
        let (clave, valor) = (clave.trim(), valor.trim());
        let b = match valor {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        };
        // Cada lista con su número de opciones: un valor fuera de rango se ignora
        let n = |max: i32| valor.parse::<i32>().ok().filter(|v| (0..max).contains(v));
        match clave {
            "modo" => a.modo = n(3).unwrap_or(a.modo),
            "ocr" => a.ocr = n(3).unwrap_or(a.ocr),
            "idioma_libros" => a.idioma_libros = n(4).unwrap_or(a.idioma_libros),
            "imagenes" => a.imagenes = b.unwrap_or(a.imagenes),
            "calidad" => a.calidad = n(4).unwrap_or(a.calidad),
            "portada" => a.portada = b.unwrap_or(a.portada),
            "quitar_cabeceras" => a.quitar_cabeceras = b.unwrap_or(a.quitar_cabeceras),
            "notas_emergentes" => a.notas_emergentes = b.unwrap_or(a.notas_emergentes),
            "estilo" => a.estilo = n(2).unwrap_or(a.estilo),
            "si_existe" => a.si_existe = n(3).unwrap_or(a.si_existe),
            "subcarpetas" => a.subcarpetas = b.unwrap_or(a.subcarpetas),
            "menu_contextual" => a.menu_contextual = b.unwrap_or(a.menu_contextual),
            "abrir_carpeta" => a.abrir_carpeta = b.unwrap_or(a.abrir_carpeta),
            "idioma_app" => a.idioma_app = n(4).unwrap_or(a.idioma_app),
            "tema" => a.tema = n(3).unwrap_or(a.tema),
            // 0, el del sistema; si no, un porcentaje entre 80 y 225
            "tamano_texto" => {
                a.tamano_texto =
                    valor.parse::<i32>().ok().filter(|v| *v == 0 || (80..=225).contains(v)).unwrap_or(a.tamano_texto)
            }
            "actualizaciones" => a.actualizaciones = b.unwrap_or(a.actualizaciones),
            "limites" => a.limites = n(3).unwrap_or(a.limites),
            _ => {}
        }
    }
    a
}

fn a_texto(a: &Ajustes) -> String {
    format!(
        "# Configuración de «Conversor PDF a EPUB». Se guarda sola al cambiar algo en la app.\n\
         modo = {}\nocr = {}\nidioma_libros = {}\nimagenes = {}\ncalidad = {}\nportada = {}\n\
         quitar_cabeceras = {}\nnotas_emergentes = {}\nestilo = {}\nsi_existe = {}\nsubcarpetas = {}\n\
         menu_contextual = {}\nabrir_carpeta = {}\nidioma_app = {}\ntema = {}\n\
         tamano_texto = {}\nactualizaciones = {}\nlimites = {}\n",
        a.modo,
        a.ocr,
        a.idioma_libros,
        a.imagenes,
        a.calidad,
        a.portada,
        a.quitar_cabeceras,
        a.notas_emergentes,
        a.estilo,
        a.si_existe,
        a.subcarpetas,
        a.menu_contextual,
        a.abrir_carpeta,
        a.idioma_app,
        a.tema,
        a.tamano_texto,
        a.actualizaciones,
        a.limites,
    )
}

/// Guarda la configuración al momento: se escribe en un archivo temporal y se renombra, para no dejarla a medias.
pub fn guardar(a: &Ajustes) -> std::io::Result<()> {
    let Some(ruta) = ruta() else { return Ok(()) };
    if let Some(dir) = ruta.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporal = ruta.with_extension("toml.part");
    std::fs::write(&temporal, a_texto(a))?;
    std::fs::rename(&temporal, &ruta)
}

/// Opciones de conversión del núcleo a partir de la configuración.
pub fn opciones(a: &Ajustes) -> nucleo::Opciones {
    use nucleo::{Estilo, Idioma, Modo, SiExiste};
    nucleo::Opciones {
        modo: match a.modo {
            1 => Modo::Texto,
            2 => Modo::Paginas,
            _ => Modo::Automatico,
        },
        idioma: match a.idioma_libros {
            1 => Some(Idioma::Castellano),
            2 => Some(Idioma::Catalan),
            3 => Some(Idioma::Ingles),
            _ => None,
        },
        imagenes: a.imagenes,
        lado_imagen: match a.calidad {
            0 => 1600,
            2 => 800,
            3 => 0,
            _ => 1200,
        },
        portada: a.portada,
        quitar_cabeceras: a.quitar_cabeceras,
        notas_emergentes: a.notas_emergentes,
        estilo: if a.estilo == 1 { Estilo::Moderno } else { Estilo::Clasico },
        si_existe: match a.si_existe {
            1 => SiExiste::Sustituir,
            2 => SiExiste::Numerar,
            _ => SiExiste::Dejar,
        },
        subcarpetas: a.subcarpetas,
        ocr: a.ocr != 1,
        ocr_todas: a.ocr == 2,
        limites: match a.limites {
            1 => nucleo::Limites::ESTRICTOS,
            2 => nucleo::Limites::NINGUNO,
            _ => nucleo::Limites::NORMALES,
        },
        // En Android, los modelos están en la carpeta de la app (los copia la actividad de los assets del APK)
        #[cfg(target_os = "android")]
        carpeta_ocr: crate::android::carpeta_ocr(),
        ..nucleo::Opciones::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let mut a = por_defecto();
        a.modo = 2;
        a.imagenes = false;
        a.idioma_app = 3;
        a.tema = 2;
        a.tamano_texto = 135;
        let b = desde_texto(&a_texto(&a));
        assert_eq!(a_texto(&a), a_texto(&b));
    }

    #[test]
    fn valores_raros_dan_los_de_por_defecto() {
        let a = desde_texto("modo = 7\nimagenes = quizá\ntema = -1\nclave_nueva = 3\ntamano_texto = 500\n");
        assert_eq!(a_texto(&a), a_texto(&por_defecto()));
    }

    #[test]
    fn calidad_y_ocr() {
        let mut a = por_defecto();
        a.calidad = 3;
        a.ocr = 2;
        let op = opciones(&a);
        assert_eq!(op.lado_imagen, 0);
        assert!(op.ocr && op.ocr_todas);
        a.ocr = 1;
        assert!(!opciones(&a).ocr);
    }

    #[test]
    fn limites() {
        let mut a = por_defecto();
        assert_eq!(opciones(&a).limites, nucleo::Limites::NORMALES);
        a.limites = 1;
        assert_eq!(opciones(&a).limites, nucleo::Limites::ESTRICTOS);
        a.limites = 2;
        assert_eq!(opciones(&a).limites, nucleo::Limites::NINGUNO);
        assert_eq!(desde_texto("limites = 1\n").limites, 1);
        assert_eq!(desde_texto("limites = 9\n").limites, 0);
    }
}
