//! «Conversor PDF a EPUB»: la app con interfaz, la misma en Windows, Linux y Android.
//!
//! La interfaz (`ui/`), las traducciones, la configuración y el hilo de conversión son comunes. Lo propio de cada
//! sistema va aparte: `escritorio` (Windows y Linux: ventana, menú contextual, icono junto al reloj) y `android`
//! (la actividad, los permisos y las notificaciones, con la parte en Java de `android/`).

slint::include_modules!();

#[cfg(feature = "actualizador")]
mod actualizaciones;
#[cfg(feature = "actualizador")]
pub mod actualizador;
pub mod ajustes;
mod paquete;
mod comun;
mod sistema;
mod trabajo;

#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_os = "android"))]
mod demo;
#[cfg(not(target_os = "android"))]
pub mod escritorio;
#[cfg(not(target_os = "android"))]
mod instancia;
#[cfg(not(target_os = "android"))]
mod integracion;
#[cfg(all(unix, not(target_os = "android")))]
mod soltar_wayland;

/// Para la prueba de la ventana sin pantalla (`tests/lista.rs`): la ventana conectada como en la app, con el
/// proceso aislado que se indica (en las pruebas, el ejecutable de la app y no el de la prueba).
#[doc(hidden)]
#[cfg(not(target_os = "android"))]
pub mod pruebas {
    use std::path::PathBuf;
    use std::rc::Rc;

    pub struct Control(Rc<crate::trabajo::Trabajo>);

    impl Control {
        /// Como soltar archivos o carpetas en la ventana.
        pub fn anadir(&self, v: &crate::Ventana, rutas: Vec<PathBuf>) {
            self.0.anadir(rutas, &v.get_ajustes());
        }
    }

    pub fn preparar(v: &crate::Ventana, taller: aislado::Taller) -> Control {
        crate::trabajo::usar_taller(taller);
        let t = Rc::new(crate::trabajo::Trabajo::nuevo(v));
        crate::comun::conectar(v, &t, |_| {});
        Control(t)
    }
}
