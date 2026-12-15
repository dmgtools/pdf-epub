//! Lo que hace la ventana igual en Windows, Linux y Android: la cola de archivos, Cancelar, la configuración y el
//! resumen. Cada sistema añade lo suyo (elegir archivos, arrastrar y soltar, cerrar la ventana…).

use crate::*;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::rc::Rc;

/// Conecta los botones y avisos comunes de la ventana con el trabajo de verdad. `al_cambiar_ajustes` se llama
/// después de guardar la configuración (en el escritorio, pone o quita el menú contextual).
pub fn conectar(v: &Ventana, trabajo: &Rc<trabajo::Trabajo>, al_cambiar_ajustes: fn(&Ventana)) {
    // Rutas que llegan por otra ventana (como texto, para pasar por Slint)
    let (t, d) = (trabajo.clone(), v.as_weak());
    v.on_soltar_rutas(move |rutas, subcarpetas| {
        use slint::Model;
        let v = d.unwrap();
        let rutas: Vec<PathBuf> = rutas.iter().map(|r| PathBuf::from(r.as_str())).collect();
        let mut ajustes = v.get_ajustes();
        if subcarpetas >= 0 {
            ajustes.subcarpetas = subcarpetas == 1;
        }
        t.anadir(rutas, &ajustes);
    });

    // Lista previa
    v.on_quitar(|i| trabajo::quitar(i as usize));
    v.on_dar_clave(|i, clave, compartir| trabajo::dar_clave(i as usize, clave.to_string(), compartir));
    v.on_forzar(|i| trabajo::forzar(i as usize));
    v.on_descartar_lista(trabajo::descartar_lista);
    v.on_seguir_esperando(trabajo::seguir_esperando);
    let t = trabajo.clone();
    v.on_convertir(move || t.convertir_lista());
    v.on_abrir_convertido(|i| {
        if let Some(epub) = trabajo::convertido(i as usize) {
            sistema::abrir(&epub);
        }
    });
    v.on_carpeta_convertido(|i| {
        if let Some(epub) = trabajo::convertido(i as usize) {
            sistema::mostrar_en_carpeta(&epub);
        }
    });

    let t = trabajo.clone();
    v.on_cancelar(move || t.cancelar());

    // Configuración: se guarda al momento y el idioma se aplica en el acto
    let d = v.as_weak();
    v.on_ajustes_cambiados(move || {
        let v = d.unwrap();
        let a = v.get_ajustes();
        sistema::aplicar_idioma(a.idioma_app);
        al_cambiar_ajustes(&v);
        // La lista previa, con la configuración nueva
        trabajo::ajustes_cambiados(&v);
        if let Err(e) = ajustes::guardar(&a) {
            eprintln!("no se puede guardar la configuración: {e}");
        }
    });

    // Resumen
    v.on_filtrar(trabajo::filtrar);
    v.on_abrir_epub(|i| {
        if let Some(epub) = trabajo::epub_mostrado(i as usize) {
            sistema::abrir(&epub);
        }
    });
    v.on_abrir_carpeta(|| {
        if let Some(a) = trabajo::archivo_para_carpeta() {
            sistema::mostrar_en_carpeta(&a);
        }
    });
    let d = v.as_weak();
    v.on_copiar_resumen(move || sistema::copiar(&trabajo::resumen_en_texto(&d.unwrap())));
    v.on_abrir_enlace(|enlace| {
        // Solo direcciones web: lo demás no se abre
        if enlace.starts_with("https://") {
            sistema::abrir(std::path::Path::new(enlace.as_str()));
        }
    });

    // Actualizaciones (la variante de Google Play no lleva actualizador: se actualiza por Play)
    #[cfg(feature = "actualizador")]
    actualizaciones::conectar(v, trabajo);
    #[cfg(not(feature = "actualizador"))]
    v.set_con_actualizador(false);
}
