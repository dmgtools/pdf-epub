//! Datos de ejemplo para la maqueta y capturas de cada pantalla.

use crate::*;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::rc::Rc;

/// Estilo con el que se ha compilado la interfaz («fluent» o «material»), lo pone build.rs.
pub const ESTILO: &str = env!("PDF_EPUB_ESTILO");

/// Tamaño de las capturas: ventana de escritorio en Fluent y pantalla de móvil en Material (Android).
fn tamano() -> slint::LogicalSize {
    if ESTILO == "material" { slint::LogicalSize::new(400.0, 820.0) } else { slint::LogicalSize::new(760.0, 600.0) }
}

fn tamano_completo() -> slint::LogicalSize {
    if ESTILO == "material" { slint::LogicalSize::new(400.0, 2300.0) } else { slint::LogicalSize::new(760.0, 1750.0) }
}

fn archivo(nombre: &str, estado: EstadoArchivo) -> Archivo {
    Archivo {
        nombre: nombre.into(),
        carpeta: "/home/dani/Libros".into(),
        estado,
        fase: Fase::Leyendo,
        motivo: Motivo::Ninguno,
        ..Default::default()
    }
}

fn hecho(nombre: &str, estado: EstadoArchivo, paginas: i32, imagenes: i32, ocr: i32, kb: f32, segundos: f32) -> Archivo {
    Archivo { paginas, imagenes, paginas_ocr: ocr, bytes: kb * 1024.0, segundos, ..archivo(nombre, estado) }
}

fn modelo(v: Vec<Archivo>) -> ModelRc<Archivo> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

fn cola() -> Vec<Archivo> {
    vec![
        hecho("Soy leyenda.pdf", EstadoArchivo::Convertido, 160, 2, 0, 0.0, 0.0),
        hecho("Cosmos - Carl Sagan.pdf", EstadoArchivo::Convertido, 366, 118, 0, 0.0, 0.0),
        Archivo { fase: Fase::Ocr, pagina: 23, paginas: 40, ..archivo("L'origen de tot plegat (escanejat).pdf", EstadoArchivo::Convirtiendo) },
        archivo("El extranjero - Albert Camus.pdf", EstadoArchivo::EnEspera),
        archivo("Tirant lo Blanc.pdf", EstadoArchivo::EnEspera),
        archivo("Attention Is All You Need.pdf", EstadoArchivo::EnEspera),
        archivo("Constitución española.pdf", EstadoArchivo::EnEspera),
    ]
}

fn resultado() -> Vec<Archivo> {
    vec![
        hecho("Soy leyenda.pdf", EstadoArchivo::Convertido, 160, 2, 0, 412.0, 0.9),
        hecho("Cosmos - Carl Sagan.pdf", EstadoArchivo::Convertido, 366, 118, 0, 14540.8, 4.8),
        hecho("L'origen de tot plegat (escanejat).pdf", EstadoArchivo::RevisarOcr, 40, 3, 40, 380.0, 11.2),
        hecho("El extranjero - Albert Camus.pdf", EstadoArchivo::Convertido, 63, 0, 0, 198.0, 0.4),
        hecho("Tirant lo Blanc.pdf", EstadoArchivo::YaExistia, 1169, 0, 0, 3174.4, 0.0),
        hecho("Mortadelo y Filemón - El sulfato atómico.pdf", EstadoArchivo::ComoImagenes, 44, 44, 0, 23244.8, 3.3),
        Archivo { ..archivo("Contrato de alquiler.pdf", EstadoArchivo::Protegido) },
        Archivo { motivo: Motivo::Danado, ..archivo("Apuntes (descarga incompleta).pdf", EstadoArchivo::Error) },
    ]
}

/// La lista previa de ejemplo: un PDF de cada tipo.
fn lista() -> Vec<Archivo> {
    let leido = |nombre: &str, estado, paginas, kb: f32, idioma: &str| Archivo {
        paginas,
        bytes: kb * 1024.0,
        idioma: idioma.into(),
        ocr: true,
        ..archivo(nombre, estado)
    };
    vec![
        leido("Soy leyenda.pdf", EstadoArchivo::ConTexto, 160, 1843.0, "es"),
        Archivo { firmado: true, ..leido("Constitución española.pdf", EstadoArchivo::ConTexto, 64, 905.0, "es") },
        Archivo { escaneadas: 40, ..leido("L'origen de tot plegat (escanejat).pdf", EstadoArchivo::Escaneado, 40, 31232.0, "") },
        Archivo { escaneadas: 12, ..leido("Cosmos - Carl Sagan.pdf", EstadoArchivo::Mixto, 366, 22118.0, "es") },
        leido("Astérix (cómic).pdf", EstadoArchivo::ComoImagenes, 48, 40960.0, ""),
        Archivo { ya_tiene: 3, nuevo_nombre: "Tirant lo Blanc (2).epub".into(), ..leido("Tirant lo Blanc.pdf", EstadoArchivo::ConTexto, 812, 4710.0, "ca") },
        archivo("Apuntes con contraseña.pdf", EstadoArchivo::Protegido),
        Archivo { limite: 2000, limite_paginas: true, ..leido("Enciclopedia.pdf", EstadoArchivo::Limite, 2450, 190464.0, "es") },
        Archivo { motivo: Motivo::NoEsPdf, ..archivo("factura.pdf", EstadoArchivo::Error) },
    ]
}

fn recuento(v: &[Archivo]) -> Recuento {
    let n = |e: EstadoArchivo| v.iter().filter(|a| a.estado == e).count() as i32;
    Recuento {
        convertidos: n(EstadoArchivo::Convertido),
        ya_existian: n(EstadoArchivo::YaExistia),
        revisar_ocr: n(EstadoArchivo::RevisarOcr),
        como_imagenes: n(EstadoArchivo::ComoImagenes),
        protegidos: n(EstadoArchivo::Protegido),
        errores: n(EstadoArchivo::Error),
    }
}

/// Deja la ventana en la pantalla pedida, con datos de ejemplo.
pub fn preparar(v: &Ventana, escena: &str) {
    v.set_actualizacion(Default::default());
    v.set_demo_arrastrando(false);
    v.set_filtrando(false);
    v.set_pidiendo_clave(-1);
    match escena {
        "inicio" => v.set_pantalla(Pantalla::Inicio),
        "inicio-actualizacion" => {
            v.set_actualizacion(Actualizacion {
                fase: FaseActualizacion::Disponible,
                version: "1.1.0".into(),
                visible: true,
                ..Default::default()
            });
            v.set_pantalla(Pantalla::Inicio);
        }
        "inicio-descargando" => {
            v.set_actualizacion(Actualizacion {
                fase: FaseActualizacion::Descargando,
                version: "1.1.0".into(),
                descargado: 12.4 * 1048576.0,
                total: 31.0 * 1048576.0,
                visible: true,
                ..Default::default()
            });
            v.set_pantalla(Pantalla::Inicio);
        }
        "inicio-firma-mala" => {
            v.set_actualizacion(Actualizacion {
                fase: FaseActualizacion::Error,
                fallo: FalloActualizacion::Firma,
                version: "1.1.0".into(),
                visible: true,
                ..Default::default()
            });
            v.set_pantalla(Pantalla::Inicio);
        }
        "inicio-actualizada" => {
            v.set_actualizacion(Actualizacion {
                fase: FaseActualizacion::Actualizada,
                version: "1.1.0".into(),
                visible: true,
                ..Default::default()
            });
            v.set_pantalla(Pantalla::Inicio);
        }
        "inicio-arrastrando" => {
            v.set_demo_arrastrando(true);
            v.set_pantalla(Pantalla::Inicio);
        }
        "convirtiendo" => {
            v.set_cola(modelo(cola()));
            v.set_hechos(2);
            v.set_total(7);
            v.set_progreso(0.37);
            v.set_pantalla(Pantalla::Convirtiendo);
        }
        "lista" | "lista-clave" => {
            let l = lista();
            v.set_convertibles(l.iter().filter(|a| v.global::<Textos>().invoke_se_convierte((*a).clone())).count() as i32);
            v.set_revisando(0);
            v.set_protegidos(1);
            v.set_lista(modelo(l));
            if escena == "lista-clave" {
                v.set_pidiendo_clave(6);
            }
            v.set_pantalla(Pantalla::Lista);
        }
        "convertidos" => {
            v.set_convertidos(modelo(resultado().into_iter().filter(|a| a.estado != EstadoArchivo::Error
                && a.estado != EstadoArchivo::Protegido && a.estado != EstadoArchivo::YaExistia).collect()));
            v.set_pantalla(Pantalla::Convertidos);
        }
        "resumen" | "resumen-filtro" => {
            let r = resultado();
            v.set_guardados(r.iter().filter(|a| matches!(a.estado, EstadoArchivo::Convertido | EstadoArchivo::RevisarOcr
                | EstadoArchivo::ComoImagenes)).count() as i32);
            v.set_carpeta_guardados("Libros".into());
            v.set_carpetas_guardados(1);
            v.set_recuento(recuento(&r));
            v.set_total(r.len() as i32);
            v.set_duracion(24.0);
            if escena == "resumen-filtro" {
                v.set_filtro(EstadoArchivo::Convertido);
                v.set_filtrando(true);
                v.set_resultado(modelo(r.into_iter().filter(|a| a.estado == EstadoArchivo::Convertido).collect()));
            } else {
                v.set_resultado(modelo(r));
            }
            v.set_pantalla(Pantalla::Resumen);
        }
        "configuracion" => v.set_pantalla(Pantalla::Configuracion),
        "configuracion-completa" => {
            v.window().set_size(tamano_completo());
            v.set_pantalla(Pantalla::Configuracion);
        }
        // «Buscar ahora» ha encontrado una versión nueva: «Actualizar» junto a «Buscar ahora»
        "configuracion-actualizacion" => {
            v.set_actualizacion(Actualizacion {
                fase: FaseActualizacion::Disponible,
                version: "1.1.0".into(),
                visible: true,
                ..Default::default()
            });
            v.window().set_size(tamano_completo());
            v.set_pantalla(Pantalla::Configuracion);
        }
        "acerca" => v.set_pantalla(Pantalla::Acerca),
        otra => eprintln!("pantalla desconocida: {otra}"),
    }

    // En la maqueta, pulsar una tarjeta del resumen filtra de verdad
    let debil = v.as_weak();
    v.on_filtrar(move |e| {
        let v = debil.unwrap();
        let r = resultado();
        if v.get_filtrando() && v.get_filtro() == e {
            v.set_filtrando(false);
            v.set_resultado(modelo(r));
        } else {
            v.set_filtro(e);
            v.set_filtrando(true);
            v.set_resultado(modelo(r.into_iter().filter(|a| a.estado == e).collect()));
        }
    });
}

const ESCENAS: &[&str] = &[
    "inicio",
    "inicio-arrastrando",
    "inicio-actualizacion",
    "inicio-descargando",
    "inicio-firma-mala",
    "inicio-actualizada",
    "lista",
    "lista-clave",
    "convirtiendo",
    "resumen",
    "resumen-filtro",
    "convertidos",
    "configuracion",
    "acerca",
    "configuracion-completa",
    "configuracion-actualizacion",
];

/// Recorre todas las pantallas en claro y en oscuro y guarda una captura de cada una en `<carpeta>/<estilo>/`, y
/// todas juntas en `<carpeta>/maqueta-<estilo>.png`.
pub fn capturas(v: &Ventana, carpeta: PathBuf) {
    let hoja_final = carpeta.join(format!("maqueta-{ESTILO}.png"));
    let carpeta = carpeta.join(ESTILO);
    let _ = std::fs::create_dir_all(&carpeta);
    let mut pasos: Vec<(&str, i32)> = Vec::new();
    for tema in [1, 2] {
        for e in ESCENAS {
            pasos.push((e, tema));
        }
    }
    let debil = v.as_weak();
    let paso = Rc::new(std::cell::Cell::new(0usize));
    let temporizador = Rc::new(slint::Timer::default());
    let t2 = temporizador.clone();
    // Primero se prepara la pantalla; en el siguiente tic, ya dibujada, se captura.
    let preparada = Rc::new(std::cell::Cell::new(false));
    // Todas las capturas en una sola hoja: claro a la izquierda y oscuro a la derecha
    let hechas: Rc<std::cell::RefCell<Vec<(String, i32, image::RgbaImage)>>> = Default::default();
    temporizador.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(400), move || {
        let v = debil.unwrap();
        let i = paso.get();
        if i >= pasos.len() {
            t2.stop();
            hoja(&hechas.borrow(), &hoja_final);
            let _ = slint::quit_event_loop();
            return;
        }
        let (escena, tema) = pasos[i];
        if !preparada.get() {
            if !escena.starts_with("configuracion-") {
                v.window().set_size(tamano());
            }
            let mut a = v.get_ajustes();
            a.tema = tema;
            v.set_ajustes(a);
            preparar(&v, escena);
            v.window().request_redraw();
            preparada.set(true);
            return;
        }
        match v.window().take_snapshot() {
            Ok(img) => {
                let nombre = format!("{}-{}.png", escena, if tema == 2 { "oscuro" } else { "claro" });
                let ruta = carpeta.join(&nombre);
                let png = image::RgbaImage::from_raw(img.width(), img.height(), img.as_bytes().to_vec());
                match png {
                    Some(p) if p.save(&ruta).is_ok() => {
                        println!("{}", ruta.display());
                        hechas.borrow_mut().push((escena.to_string(), tema, p));
                    }
                    _ => eprintln!("no se ha podido guardar {}", ruta.display()),
                }
            }
            Err(e) => eprintln!("no se ha podido capturar {escena}: {e}"),
        }
        preparada.set(false);
        paso.set(i + 1);
    });
    std::mem::forget(temporizador);
}

/// Junta las capturas de tamaño normal en una hoja: una fila por pantalla, claro y oscuro lado a lado.
fn hoja(capturas: &[(String, i32, image::RgbaImage)], ruta: &std::path::Path) {
    let normales: Vec<_> = capturas.iter().filter(|(e, _, _)| !e.starts_with("configuracion-")).collect();
    let Some((_, _, primera)) = normales.first() else { return };
    let (an, al, margen) = (primera.width(), primera.height(), 16u32);
    let filas = normales.len().div_ceil(2) as u32;
    let mut lienzo = image::RgbaImage::from_pixel(an * 2 + margen * 3, (al + margen) * filas + margen,
        image::Rgba([200, 200, 200, 255]));
    let mut fila = std::collections::HashMap::new();
    for (escena, tema, img) in &normales {
        let n = fila.len() as u32;
        let f = *fila.entry(escena.clone()).or_insert(n);
        let x = margen + if *tema == 2 { an + margen } else { 0 };
        image::imageops::overlay(&mut lienzo, img, x as i64, (margen + f * (al + margen)) as i64);
    }
    match lienzo.save(ruta) {
        Ok(()) => println!("{}", ruta.display()),
        Err(e) => eprintln!("no se ha podido guardar la hoja: {e}"),
    }
}
