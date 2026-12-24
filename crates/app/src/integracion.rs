//! Integración con el sistema: «Abrir con», el menú contextual de los gestores de archivos y, en Linux, el lanzador
//! con su icono. Todo va en la parte del usuario (sin permisos de administrador) y apunta a este ejecutable.
//!
//! - **Windows** (registro, `HKCU\Software\Classes`): en los PDF, *pdf->epub*; en las carpetas, el fondo de una
//!   carpeta y las unidades, *pdf->epub › Solo esta carpeta / Con subcarpetas* (en Windows 11, dentro de «Mostrar
//!   más opciones»). Y *pdf->epub* en «Abrir con» de los PDF.
//! - **Linux** (`~/.local/share`): lanzador `pdf-epub.desktop` (también «Abrir con»), iconos, scripts de Nautilus,
//!   acciones de Nemo y menús de servicio de Dolphin (KDE 5 y 6).
//!
//! «Abrir con» y el lanzador se ponen siempre; el menú contextual, según «Mostrar "pdf->epub" en el menú
//! contextual». Se vuelve a escribir al abrir la app (por si el ejecutable ha cambiado de sitio) y al cambiar esa
//! opción o el idioma. Los textos del menú van en el idioma de la app; los del lanzador, en los tres.

use crate::Ventana;
use std::cell::Cell;
use std::path::PathBuf;

/// Textos del menú contextual en los tres idiomas (castellano, catalán, inglés). No pasan por @tr porque se
/// escriben fuera de la app: en el registro, en los menús de los gestores de archivos y en el lanzador de Linux.
struct Texto {
    es: &'static str,
    ca: &'static str,
    en: &'static str,
}

impl Texto {
    fn en(&self, idioma: &str) -> &'static str {
        match idioma {
            "ca" => self.ca,
            "en" => self.en,
            _ => self.es,
        }
    }
}

const NOMBRE: &str = "pdf->epub";
const SOLO_CARPETA: Texto = Texto { es: "Solo esta carpeta", ca: "Només aquesta carpeta", en: "This folder only" };
const CON_SUBCARPETAS: Texto = Texto { es: "Con subcarpetas", ca: "Amb subcarpetes", en: "Including subfolders" };
#[cfg_attr(windows, allow(dead_code))]
const CONVERTIR: Texto = Texto { es: "Convertir", ca: "Convertir", en: "Convert" };
#[cfg_attr(windows, allow(dead_code))]
const DESCRIPCION: Texto = Texto {
    es: "Convierte PDF a EPUB sin conexión",
    ca: "Converteix PDF a EPUB sense connexió",
    en: "Converts PDF to EPUB offline",
};

thread_local! {
    /// Lo último que se ha escrito (menú contextual sí o no, idioma), para no repetirlo en cada cambio de ajustes.
    static APLICADO: Cell<Option<(bool, &'static str)>> = const { Cell::new(None) };
}

/// Pone o quita la integración según la configuración de la ventana.
pub fn aplicar(v: &Ventana) {
    let a = v.get_ajustes();
    let estado = (a.menu_contextual, crate::sistema::idioma_elegido(a.idioma_app));
    if APLICADO.with(|c| c.get()) == Some(estado) {
        return;
    }
    APLICADO.with(|c| c.set(Some(estado)));
    let Some(exe) = ejecutable() else { return };
    // Fuera del hilo de la ventana: en Linux escribe unos cuantos archivos y en Windows avisa al Explorador
    std::thread::spawn(move || {
        if let Err(e) = escribir(&exe, estado.0, estado.1) {
            eprintln!("no se puede integrar la app en el sistema: {e}");
        }
    });
}

/// Lo mismo que `aplicar`, sin ventana y esperando a que termine (`pdf-epub-app --integrar`, desde el instalador).
pub fn integrar_ya(menu: bool, idioma: &'static str) -> std::io::Result<()> {
    let exe = ejecutable().ok_or_else(|| std::io::Error::other("no se sabe dónde está el ejecutable"))?;
    escribir(&exe, menu, idioma)
}

/// Ruta del ejecutable que se ha de abrir (en un AppImage, el propio AppImage y no lo que hay dentro).
fn ejecutable() -> Option<PathBuf> {
    #[cfg(all(unix, not(target_os = "android")))]
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return Some(PathBuf::from(appimage));
    }
    let exe = std::env::current_exe().ok()?;
    // En Windows, sin el prefijo «\\?\» que a veces trae: el Explorador no lo entiende en las órdenes
    #[cfg(windows)]
    let exe = PathBuf::from(exe.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    Some(exe)
}

// ---------------------------------------------------------------------------------------------------------------
// Windows

#[cfg(windows)]
fn escribir(exe: &std::path::Path, menu: bool, idioma: &str) -> std::io::Result<()> {
    use registro::*;
    let exe = exe.to_string_lossy();
    let orden = |opciones: &str, argumento: &str| format!("\"{exe}\"{opciones} \"{argumento}\"");
    let icono = format!("\"{exe}\",0");

    // «Abrir con» en los PDF: como aplicación (con su nombre) y como tipo de archivo que sabe abrir
    let app = APP;
    poner(app, "FriendlyAppName", NOMBRE)?;
    poner(&format!(r"{app}\SupportedTypes"), ".pdf", "")?;
    poner(&format!(r"{app}\DefaultIcon"), "", &icono)?;
    poner(&format!(r"{app}\shell\open\command"), "", &orden("", "%1"))?;
    let progid = PROGID;
    poner(progid, "", "PDF")?;
    poner(&format!(r"{progid}\DefaultIcon"), "", &icono)?;
    poner(&format!(r"{progid}\shell\open"), "FriendlyAppName", NOMBRE)?;
    poner(&format!(r"{progid}\shell\open\command"), "", &orden("", "%1"))?;
    poner(r"Software\Classes\.pdf\OpenWithProgids", "pdf-epub.pdf", "")?;

    // Menú contextual
    if menu {
        poner(PDF, "MUIVerb", NOMBRE)?;
        poner(PDF, "Icon", &icono)?;
        // Con muchos archivos elegidos, Windows abre un proceso por archivo y no se para en 15
        poner(PDF, "MultiSelectModel", "Player")?;
        poner(&format!(r"{PDF}\command"), "", &orden("", "%1"))?;
        for (clave, argumento) in CARPETAS {
            poner(clave, "MUIVerb", NOMBRE)?;
            poner(clave, "Icon", &icono)?;
            poner(clave, "MultiSelectModel", "Player")?;
            poner(clave, "SubCommands", "")?;
            poner(&format!(r"{clave}\shell\1-solo"), "MUIVerb", SOLO_CARPETA.en(idioma))?;
            poner(&format!(r"{clave}\shell\1-solo\command"), "", &orden(" --sin-subcarpetas", argumento))?;
            poner(&format!(r"{clave}\shell\2-con"), "MUIVerb", CON_SUBCARPETAS.en(idioma))?;
            poner(&format!(r"{clave}\shell\2-con\command"), "", &orden(" --subcarpetas", argumento))?;
        }
    } else {
        quitar_menu();
    }
    avisar_al_explorador();
    Ok(())
}

#[cfg(windows)]
const APP: &str = r"Software\Classes\Applications\pdf-epub-app.exe";
#[cfg(windows)]
const PROGID: &str = r"Software\Classes\pdf-epub.pdf";
#[cfg(windows)]
const PDF: &str = r"Software\Classes\SystemFileAssociations\.pdf\shell\pdf-epub";
/// Dónde sale en las carpetas y lo que Windows cambia por la ruta. La de una unidad acaba en «\», y pegada a las comillas
/// las anularía (llegaría `C:"`): el punto lo evita y no cambia la carpeta.
#[cfg(windows)]
const CARPETAS: [(&str, &str); 3] = [
    (r"Software\Classes\Directory\shell\pdf-epub", "%1"),
    (r"Software\Classes\Directory\Background\shell\pdf-epub", r"%V\."),
    (r"Software\Classes\Drive\shell\pdf-epub", r"%1\."),
];

#[cfg(windows)]
fn quitar_menu() {
    registro::quitar(PDF);
    for (clave, _) in CARPETAS {
        registro::quitar(clave);
    }
}

/// Quita todo lo que la app ha puesto en el sistema: menú contextual y «Abrir con». Lo usa el desinstalador
/// (`pdf-epub-app --quitar-integracion`).
#[cfg(windows)]
pub fn quitar_todo() {
    quitar_menu();
    registro::quitar(APP);
    registro::quitar(PROGID);
    registro::quitar_valor(r"Software\Classes\.pdf\OpenWithProgids", "pdf-epub.pdf");
    registro::avisar_al_explorador();
}

/// El registro del usuario, con la API de Windows.
#[cfg(windows)]
mod registro {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW,
        RegDeleteTreeW, RegSetValueExW,
    };

    fn ancho(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain(Some(0)).collect()
    }

    /// Escribe un valor de texto (`nombre` vacío: el valor predeterminado de la clave), creando la clave si hace falta.
    pub fn poner(clave: &str, nombre: &str, valor: &str) -> std::io::Result<()> {
        let (clave, nombre, valor) = (ancho(clave), ancho(nombre), ancho(valor));
        let mut abierta: HKEY = std::ptr::null_mut();
        // SAFETY: cadenas acabadas en 0; `abierta` recibe la clave y se cierra abajo
        let r = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                clave.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                std::ptr::null(),
                &mut abierta,
                std::ptr::null_mut(),
            )
        };
        if r != 0 {
            return Err(std::io::Error::from_raw_os_error(r as i32));
        }
        let nombre_ptr = if nombre.len() == 1 { std::ptr::null() } else { nombre.as_ptr() };
        // SAFETY: `abierta` es válida; el valor son `valor.len() * 2` bytes con su 0 final, como pide REG_SZ
        let r = unsafe {
            RegSetValueExW(abierta, nombre_ptr, 0, REG_SZ, valor.as_ptr() as *const u8, (valor.len() * 2) as u32)
        };
        // SAFETY: se cierra la clave que se ha abierto
        unsafe { RegCloseKey(abierta) };
        if r != 0 {
            return Err(std::io::Error::from_raw_os_error(r as i32));
        }
        Ok(())
    }

    /// Borra una clave con todo lo que tiene dentro (si no existe, no pasa nada).
    pub fn quitar(clave: &str) {
        let clave = ancho(clave);
        // SAFETY: cadena acabada en 0
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, clave.as_ptr()) };
    }

    /// Borra un valor de una clave (si no existe, no pasa nada).
    pub fn quitar_valor(clave: &str, nombre: &str) {
        use windows_sys::Win32::System::Registry::RegDeleteKeyValueW;
        let (clave, nombre) = (ancho(clave), ancho(nombre));
        // SAFETY: cadenas acabadas en 0
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, clave.as_ptr(), nombre.as_ptr()) };
    }

    /// El Explorador vuelve a leer las asociaciones (si no, los cambios tardan en verse).
    pub fn avisar_al_explorador() {
        use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
        // SAFETY: este aviso no lleva datos
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Linux

#[cfg(all(unix, not(target_os = "android")))]
fn escribir(exe: &std::path::Path, menu: bool, idioma: &str) -> std::io::Result<()> {
    let Some(datos) = carpeta_de_datos() else { return Ok(()) };
    let exe = exe.to_string_lossy().into_owned();

    // Lanzador e iconos, salvo que ya los ponga un paquete del sistema (.deb o .rpm)
    if !std::path::Path::new("/usr/share/applications/pdf-epub.desktop").exists() {
        guardar(&datos.join("applications/pdf-epub.desktop"), &lanzador(&exe), false)?;
        for (lado, png) in ICONOS {
            guardar_bytes(&datos.join(format!("icons/hicolor/{lado}x{lado}/apps/pdf-epub.png")), png)?;
        }
        guardar(&datos.join("icons/hicolor/scalable/apps/pdf-epub.svg"), ICONO_SVG, false)?;
        // Para que «Abrir con» lo ofrezca enseguida (si la herramienta está; si no, el escritorio lo ve después)
        let _ = std::process::Command::new("update-desktop-database")
            .arg(datos.join("applications"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }

    // Menú contextual. Los nombres de los scripts de Nautilus son los textos del menú: al cambiar de idioma se
    // borra la carpeta entera y se escribe de nuevo
    quitar_menus(&datos);
    let nautilus = datos.join("nautilus/scripts").join(NOMBRE);
    let nemo = datos.join("nemo/actions");
    let dolphin = [datos.join("kio/servicemenus"), datos.join("kservices5/ServiceMenus")];
    if !menu {
        return Ok(());
    }
    let (solo, con) = (SOLO_CARPETA.en(idioma), CON_SUBCARPETAS.en(idioma));
    let convertir = CONVERTIR.en(idioma);

    // Nautilus (GNOME): un submenú «pdf->epub» con dos scripts. Nautilus no distingue PDF de carpetas, así que los
    // nombres sirven para los dos: «Convertir» y «Convertir · Con subcarpetas»
    for (nombre, opcion) in [(convertir.to_string(), "--sin-subcarpetas"), (format!("{convertir} · {con}"), "--subcarpetas")] {
        guardar(&nautilus.join(nombre), &script_nautilus(&exe, opcion), true)?;
    }

    // Nemo (Cinnamon): una acción para los PDF y otras para las carpetas y el fondo de la carpeta
    let accion = |nombre: &str, opcion: &str, seleccion: &str, filtro: &str, argumento: &str| {
        format!(
            "[Nemo Action]\nName={nombre}\nComment={}\nExec={}{opcion} {argumento}\nIcon-Name=pdf-epub\n\
             Selection={seleccion}\n{filtro}\nQuote=double\n",
            DESCRIPCION.en(idioma),
            orden_desktop(&exe)
        )
    };
    let todas = [
        ("pdf", accion(NOMBRE, "", "notnone", "Mimetypes=application/pdf;", "%F")),
        ("carpeta", accion(&format!("{NOMBRE} · {solo}"), " --sin-subcarpetas", "notnone", "Mimetypes=inode/directory;", "%F")),
        ("subcarpetas", accion(&format!("{NOMBRE} · {con}"), " --subcarpetas", "notnone", "Mimetypes=inode/directory;", "%F")),
        ("fondo", accion(&format!("{NOMBRE} · {solo}"), " --sin-subcarpetas", "none", "Extensions=any;", "%P")),
        ("fondo-subcarpetas", accion(&format!("{NOMBRE} · {con}"), " --subcarpetas", "none", "Extensions=any;", "%P")),
    ];
    for (n, texto) in todas {
        guardar(&nemo.join(format!("pdf-epub-{n}.nemo_action")), &texto, false)?;
    }

    // Dolphin (KDE): en los PDF, «pdf->epub»; en las carpetas (y su fondo), el submenú. KDE 6 pide que sean ejecutables
    let pdf = format!(
        "[Desktop Entry]\nType=Service\nX-KDE-ServiceTypes=KonqPopupMenu/Plugin\nMimeType=application/pdf;\n\
         Actions=convertir;\nIcon=pdf-epub\n\n[Desktop Action convertir]\nName={NOMBRE}\nIcon=pdf-epub\n\
         Exec={} %F\n",
        orden_desktop(&exe)
    );
    let carpetas = format!(
        "[Desktop Entry]\nType=Service\nX-KDE-ServiceTypes=KonqPopupMenu/Plugin\nMimeType=inode/directory;\n\
         Actions=solo;con;\nX-KDE-Submenu={NOMBRE}\nIcon=pdf-epub\n\n[Desktop Action solo]\nName={solo}\n\
         Icon=pdf-epub\nExec={e} --sin-subcarpetas %F\n\n[Desktop Action con]\nName={con}\nIcon=pdf-epub\n\
         Exec={e} --subcarpetas %F\n",
        e = orden_desktop(&exe)
    );
    for d in &dolphin {
        guardar(&d.join("pdf-epub.desktop"), &pdf, true)?;
        guardar(&d.join("pdf-epub-carpetas.desktop"), &carpetas, true)?;
    }
    Ok(())
}

/// Quita los menús contextuales de Nautilus, Nemo y Dolphin.
#[cfg(all(unix, not(target_os = "android")))]
fn quitar_menus(datos: &std::path::Path) {
    let _ = std::fs::remove_dir_all(datos.join("nautilus/scripts").join(NOMBRE));
    for d in [datos.join("kio/servicemenus"), datos.join("kservices5/ServiceMenus")] {
        let _ = std::fs::remove_file(d.join("pdf-epub.desktop"));
        let _ = std::fs::remove_file(d.join("pdf-epub-carpetas.desktop"));
    }
    for n in ["pdf", "carpeta", "subcarpetas", "fondo", "fondo-subcarpetas"] {
        let _ = std::fs::remove_file(datos.join("nemo/actions").join(format!("pdf-epub-{n}.nemo_action")));
    }
}

/// Quita todo lo que la app ha puesto en la carpeta del usuario: menús, lanzador e iconos
/// (`pdf-epub-app --quitar-integracion`).
#[cfg(all(unix, not(target_os = "android")))]
pub fn quitar_todo() {
    let Some(datos) = carpeta_de_datos() else { return };
    quitar_menus(&datos);
    let _ = std::fs::remove_file(datos.join("applications/pdf-epub.desktop"));
    for (lado, _) in ICONOS {
        let _ = std::fs::remove_file(datos.join(format!("icons/hicolor/{lado}x{lado}/apps/pdf-epub.png")));
    }
    let _ = std::fs::remove_file(datos.join("icons/hicolor/scalable/apps/pdf-epub.svg"));
}

/// El lanzador para los paquetes del sistema (.deb y .rpm), con los mismos textos que pone la app:
/// `pdf-epub-app --lanzador /usr/bin/pdf-epub-app`.
#[cfg(all(unix, not(target_os = "android")))]
pub fn lanzador_para(exe: &str) -> String {
    lanzador(exe)
}

#[cfg(all(unix, not(target_os = "android")))]
const ICONOS: [(u32, &[u8]); 8] = [
    (16, include_bytes!("../../../ui/icono/png/pdf-epub-16.png")),
    (24, include_bytes!("../../../ui/icono/png/pdf-epub-24.png")),
    (32, include_bytes!("../../../ui/icono/png/pdf-epub-32.png")),
    (48, include_bytes!("../../../ui/icono/png/pdf-epub-48.png")),
    (64, include_bytes!("../../../ui/icono/png/pdf-epub-64.png")),
    (128, include_bytes!("../../../ui/icono/png/pdf-epub-128.png")),
    (256, include_bytes!("../../../ui/icono/png/pdf-epub-256.png")),
    (512, include_bytes!("../../../ui/icono/png/pdf-epub-512.png")),
];
#[cfg(all(unix, not(target_os = "android")))]
const ICONO_SVG: &str = include_str!("../../../ui/icono/pdf-epub.svg");

/// `$XDG_DATA_HOME` o `~/.local/share`.
#[cfg(all(unix, not(target_os = "android")))]
fn carpeta_de_datos() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

/// El lanzador: aparece en el menú de aplicaciones y en «Abrir con» de los PDF.
#[cfg(all(unix, not(target_os = "android")))]
fn lanzador(exe: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={NOMBRE}\nGenericName=Conversor PDF a EPUB\n\
         Comment={}\nComment[ca]={}\nComment[en]={}\nExec={} %F\nIcon=pdf-epub\nTerminal=false\n\
         MimeType=application/pdf;\nCategories=Office;Utility;\nKeywords=PDF;EPUB;ebook;libro;llibre;book;\n\
         StartupWMClass=pdf-epub\n",
        DESCRIPCION.es,
        DESCRIPCION.ca,
        DESCRIPCION.en,
        orden_desktop(exe)
    )
}

/// El ejecutable en la clave `Exec` de un .desktop: entre comillas, con `"`, `` ` ``, `$` y `\` escapados (y la
/// barra, otra vez, porque el valor es una cadena), y `%` doblado.
#[cfg(all(unix, not(target_os = "android")))]
fn orden_desktop(exe: &str) -> String {
    let mut s = String::from("\"");
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' => {
                s.push_str("\\\\");
                s.push(c);
            }
            '\\' => s.push_str("\\\\\\\\"),
            '%' => s.push_str("%%"),
            _ => s.push(c),
        }
    }
    s.push('"');
    s
}

/// Script de Nautilus: los archivos elegidos llegan uno por línea; sin nada elegido, la carpeta abierta (Nautilus
/// lanza el script dentro de ella).
#[cfg(all(unix, not(target_os = "android")))]
fn script_nautilus(exe: &str, opcion: &str) -> String {
    let exe = exe.replace('\'', r"'\''");
    format!(
        "#!/bin/sh\n# {NOMBRE} (Conversor PDF a EPUB). Lo escribe la app; se borra al quitar el menú contextual.\n\
         set -f\nIFS='\n'\nif [ -z \"$NAUTILUS_SCRIPT_SELECTED_FILE_PATHS\" ]; then\n  exec '{exe}' {opcion} \"$PWD\"\n\
         fi\nexec '{exe}' {opcion} $NAUTILUS_SCRIPT_SELECTED_FILE_PATHS\n"
    )
}

#[cfg(all(unix, not(target_os = "android")))]
fn guardar(ruta: &std::path::Path, texto: &str, ejecutable: bool) -> std::io::Result<()> {
    guardar_bytes(ruta, texto.as_bytes())?;
    if ejecutable {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(ruta, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Escribe un archivo solo si cambia (así no se toca la fecha cada vez que se abre la app).
#[cfg(all(unix, not(target_os = "android")))]
fn guardar_bytes(ruta: &std::path::Path, datos: &[u8]) -> std::io::Result<()> {
    if std::fs::read(ruta).is_ok_and(|actual| actual == datos) {
        return Ok(());
    }
    if let Some(d) = ruta.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(ruta, datos)
}

#[cfg(target_os = "android")]
fn escribir(_exe: &std::path::Path, _menu: bool, _idioma: &str) -> std::io::Result<()> {
    Ok(())
}

#[cfg(all(test, unix, not(target_os = "android")))]
mod tests {
    use super::*;

    #[test]
    fn orden_con_espacios_y_raros() {
        assert_eq!(orden_desktop("/opt/pdf epub/app"), "\"/opt/pdf epub/app\"");
        assert_eq!(orden_desktop("/a/100%/b$c"), "\"/a/100%%/b\\\\$c\"");
    }

    #[test]
    fn script_con_comillas() {
        let s = script_nautilus("/home/ana/l'app/pdf-epub-app", "--subcarpetas");
        assert!(s.contains("exec '/home/ana/l'\\''app/pdf-epub-app' --subcarpetas $NAUTILUS_SCRIPT_SELECTED_FILE_PATHS"));
        assert!(s.starts_with("#!/bin/sh\n"));
    }

    /// Escribe todo en una carpeta de prueba y lo vuelve a quitar.
    #[test]
    fn poner_y_quitar_en_linux() {
        let tmp = std::env::temp_dir().join(format!("pdf-epub-integracion-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        // SAFETY: la prueba cambia una variable de entorno que solo lee este módulo
        unsafe { std::env::set_var("XDG_DATA_HOME", &tmp) };
        escribir(std::path::Path::new("/opt/pdf epub/pdf-epub-app"), true, "ca").unwrap();
        let nautilus = tmp.join("nautilus/scripts/pdf->epub");
        assert!(nautilus.join("Convertir").exists());
        assert!(nautilus.join("Convertir · Amb subcarpetes").exists());
        let dolphin = std::fs::read_to_string(tmp.join("kio/servicemenus/pdf-epub-carpetas.desktop")).unwrap();
        assert!(dolphin.contains("Name=Només aquesta carpeta"));
        assert!(dolphin.contains("Exec=\"/opt/pdf epub/pdf-epub-app\" --sin-subcarpetas %F"));
        assert!(tmp.join("nemo/actions/pdf-epub-pdf.nemo_action").exists());
        if !std::path::Path::new("/usr/share/applications/pdf-epub.desktop").exists() {
            let lanzador = std::fs::read_to_string(tmp.join("applications/pdf-epub.desktop")).unwrap();
            assert!(lanzador.contains("MimeType=application/pdf;"));
            assert!(tmp.join("icons/hicolor/256x256/apps/pdf-epub.png").exists());
        }
        escribir(std::path::Path::new("/opt/pdf epub/pdf-epub-app"), false, "ca").unwrap();
        assert!(!nautilus.exists());
        assert!(!tmp.join("nemo/actions/pdf-epub-pdf.nemo_action").exists());
        assert!(!tmp.join("kio/servicemenus/pdf-epub.desktop").exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
