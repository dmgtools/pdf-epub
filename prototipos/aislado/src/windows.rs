//! El aislamiento de Windows, copiado de pdf-editable (`crates/aislado/src/windows.rs`) y adaptado al prototipo: el
//! hijo hereda además el PDF abierto, y puede leer ONNX Runtime y los modelos del OCR.

use std::ffi::{OsStr, c_void};
use std::fs::File;
use std::mem::{size_of, size_of_val, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Authorization::*;
use windows_sys::Win32::Security::Isolation::{CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName};
use windows_sys::Win32::Security::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::SystemServices::*;
use windows_sys::Win32::System::Threading::*;

const NOMBRE: &str = "dmgtools.pdf-epub.prototipo-aislado";
/// Memoria que puede usar: 2 GB. Un PDF de 200 MB, el máximo por defecto, se tiene varias veces a la vez.
const MEMORIA: usize = 2 << 30;
const LEER_Y_EJECUTAR: u32 = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;

/// Defensas de Windows que se activan en el proceso (`PROCESS_CREATION_MITIGATION_POLICY_*`).
const DEFENSAS: u64 = 1 << 8 // direcciones al azar, también en las bibliotecas que no lo piden
    | 1 << 12 // se cierra si se estropea la memoria dinámica
    | 1 << 16 | 1 << 20 // direcciones al azar, de 64 bits
    | 1 << 24 // se cierra si usa un identificador que no es suyo
    | 1 << 32 // sin extensiones de otros programas
    | 1 << 36 // no puede crear código nuevo
    | 1 << 48 // sin fuentes que no sean del sistema
    | 1 << 52 | 1 << 56 // sin bibliotecas de la red ni escritas por procesos sin permisos
    | 1 << 60; // las bibliotecas de Windows, siempre las del sistema
// Quitarle también las funciones gráficas de Windows (1 << 28) impide cargar PDFium. Por eso desde dentro se puede copiar lo
// que hay en la pantalla, aunque solo dejarlo en el resultado o en su propia carpeta. Con un escritorio aparte
// (`CreateDesktopW`) no se evita: puede volver al del usuario

fn ancho(t: impl AsRef<OsStr>) -> Vec<u16> {
    t.as_ref().encode_wide().chain([0]).collect()
}

/// Identidad del AppContainer.
struct Sid(PSID);

impl Sid {
    fn nuevo() -> Option<Sid> {
        let (nombre, mut sid) = (ancho(NOMBRE), null_mut());
        let n = nombre.as_ptr();
        (unsafe { DeriveAppContainerSidFromAppContainerName(n, &mut sid) } == 0).then_some(Sid(sid))
    }

    /// La registra en Windows. Solo cuando falta: mientras se registra, aunque ya esté, no se puede lanzar ningún proceso.
    fn registrar() {
        let (nombre, mut sid) = (ancho(NOMBRE), null_mut());
        let n = nombre.as_ptr();
        if unsafe { CreateAppContainerProfile(n, n, n, null(), 0, &mut sid) } == 0 {
            drop(Sid(sid));
        }
    }
}

impl Drop for Sid {
    fn drop(&mut self) {
        unsafe { FreeSid(self.0) };
    }
}

/// Quién puede hacer algo con un objeto de Windows, en el idioma en que él lo escribe (SDDL).
struct Permisos(PSECURITY_DESCRIPTOR);

impl Permisos {
    fn nuevos(sddl: &str) -> Option<Permisos> {
        let mut p = null_mut();
        (unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(ancho(sddl).as_ptr(), SDDL_REVISION_1, &mut p, null_mut()) } != 0).then_some(Permisos(p))
    }

    fn atributos(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: self.0, bInheritHandle: 0 }
    }
}

impl Drop for Permisos {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

/// El sistema y el usuario. Los procesos aislados no: todos tienen la misma identidad, y si no se dice, Windows se la
/// añade a cada uno, así que uno podría leer el PDF de otro.
const SOLO_EL_USUARIO: &str = "D:P(A;;GA;;;SY)(A;;GA;;;OW)";

/// Un trabajo con todo limitado: la memoria, un solo proceso y nada del escritorio. El proceso muere con él.
unsafe fn trabajo() -> Option<OwnedHandle> {
    unsafe {
        let t = CreateJobObjectW(null(), null());
        if t.is_null() {
            return None;
        }
        let t = OwnedHandle::from_raw_handle(t);
        let mut l: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
        l.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        l.BasicLimitInformation.ActiveProcessLimit = 1;
        l.ProcessMemoryLimit = MEMORIA;
        let escritorio: u32 = JOB_OBJECT_UILIMIT_DESKTOP
            | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
            | JOB_OBJECT_UILIMIT_EXITWINDOWS
            | JOB_OBJECT_UILIMIT_GLOBALATOMS
            | JOB_OBJECT_UILIMIT_HANDLES
            | JOB_OBJECT_UILIMIT_READCLIPBOARD
            | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
            | JOB_OBJECT_UILIMIT_WRITECLIPBOARD;
        let bien = SetInformationJobObject(t.as_raw_handle(), JobObjectExtendedLimitInformation, (&raw const l).cast(), size_of_val(&l) as u32) != 0
            && SetInformationJobObject(t.as_raw_handle(), JobObjectBasicUIRestrictions, (&raw const escritorio).cast(), 4) != 0;
        bien.then_some(t)
    }
}

/// Una tubería: por dónde se lee y por dónde se escribe.
unsafe fn tuberia() -> Option<(OwnedHandle, OwnedHandle)> {
    unsafe {
        let (mut lee, mut escribe) = (null_mut(), null_mut());
        (CreatePipe(&mut lee, &mut escribe, null(), 1 << 20) != 0).then(|| (OwnedHandle::from_raw_handle(lee), OwnedHandle::from_raw_handle(escribe)))
    }
}

/// Un archivo que el proceso aislado puede leer: el mismo, dándole permiso, o una copia si está en un sitio que no lo
/// admite (una carpeta de red, una memoria USB).
fn accesible(archivo: &Path, sid: &Sid) -> Option<PathBuf> {
    if en_este_equipo(archivo) && dar_permiso(archivo, sid) {
        return Some(archivo.to_path_buf());
    }
    let carpeta = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("pdf-epub").join("aislado").join("0");
    let copia = carpeta.join(archivo.file_name()?);
    let datos = std::fs::read(archivo).ok()?;
    if std::fs::read(&copia).ok().as_ref() != Some(&datos) {
        std::fs::create_dir_all(&carpeta).ok()?;
        std::fs::write(&copia, &datos).ok()?;
    }
    dar_permiso(&copia, sid).then_some(copia)
}

/// El archivo no está en la red, donde el proceso aislado no llega.
fn en_este_equipo(archivo: &Path) -> bool {
    let mut raiz = [0u16; 1024];
    unsafe { GetVolumePathNameW(ancho(archivo).as_ptr(), raiz.as_mut_ptr(), raiz.len() as u32) != 0 && matches!(GetDriveTypeW(raiz.as_ptr()), DRIVE_FIXED | DRIVE_REMOVABLE) }
}

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

/// Deja que el proceso aislado lea y ejecute un archivo, y comprueba que ha quedado puesto. Nadie más gana permisos.
fn dar_permiso(archivo: &Path, sid: &Sid) -> bool {
    let ruta = ancho(archivo);
    // Lo que se hace con su lista de permisos, que luego se suelta
    let con_lista = |hacer: &dyn Fn(*mut ACL) -> bool| unsafe {
        let (mut lista, mut todo) = (null_mut(), null_mut());
        let leida = GetNamedSecurityInfoW(ruta.as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), &mut lista, null_mut(), &mut todo) == ERROR_SUCCESS;
        let bien = leida && !lista.is_null() && hacer(lista);
        LocalFree(todo);
        bien
    };
    let puede = |lista: *mut ACL| unsafe {
        (0..(*lista).AceCount as u32).any(|i| {
            let mut ace: *mut c_void = null_mut();
            if GetAce(lista, i, &mut ace) == 0 {
                return false;
            }
            let a = &*ace.cast::<ACCESS_ALLOWED_ACE>();
            a.Header.AceType as u32 == ACCESS_ALLOWED_ACE_TYPE && a.Mask & LEER_Y_EJECUTAR == LEER_Y_EJECUTAR && EqualSid((&raw const a.SidStart).cast_mut().cast(), sid.0) != 0
        })
    };
    if con_lista(&puede) {
        return true;
    }
    con_lista(&|vieja| unsafe {
        let mut quien: TRUSTEE_W = zeroed();
        (quien.TrusteeForm, quien.TrusteeType, quien.ptstrName) = (TRUSTEE_IS_SID, TRUSTEE_IS_WELL_KNOWN_GROUP, sid.0.cast());
        let permiso = EXPLICIT_ACCESS_W { grfAccessPermissions: LEER_Y_EJECUTAR, grfAccessMode: GRANT_ACCESS, grfInheritance: NO_INHERITANCE, Trustee: quien };
        let mut nueva = null_mut();
        if SetEntriesInAclW(1, &permiso, vieja, &mut nueva) != ERROR_SUCCESS {
            return false;
        }
        let puesta = SetNamedSecurityInfoW(ruta.as_ptr().cast_mut(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), nueva, null_mut()) == ERROR_SUCCESS;
        LocalFree(nueva.cast());
        puesta
    }) && con_lista(&puede)
}


/// Lanza el hijo: aislado, en un AppContainer estricto dentro de un trabajo con límites; o sin aislar, normal. En los
/// dos casos hereda el PDF abierto. Devuelve por dónde leer lo que escribe.
pub fn lanzar(args: &[String], leer: &[PathBuf], pdf: &File, aislado: bool) -> Option<File> {
    let programa = std::env::current_exe().ok()?;
    let sid = Sid::nuevo()?;
    let programa = if aislado { accesible(&programa, &sid)? } else { programa };
    if aislado {
        for f in leer {
            if !dar_permiso(f, &sid) {
                eprintln!("no se puede dar permiso a {}", f.display());
                return None;
            }
        }
    }
    let solo_el_usuario = Permisos::nuevos(SOLO_EL_USUARIO)?;
    unsafe {
        let trabajo = trabajo()?;
        let (suya, entrada) = tuberia()?;
        let (salida, suyo) = tuberia()?;
        let hereda = [suya.as_raw_handle(), suyo.as_raw_handle(), pdf.as_raw_handle()];
        for h in hereda {
            if SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) == 0 {
                return None;
            }
        }
        // Para buscar qué necesita ONNX Runtime en el modo estricto: PROTOTIPO_CAPACIDADES=registryRead,lpacCom…
        let mut capacidades: Vec<SID_AND_ATTRIBUTES> = Vec::new();
        for nombre in std::env::var("PROTOTIPO_CAPACIDADES").unwrap_or_default().split(',').filter(|n| !n.is_empty()) {
            let (mut grupos, mut ng, mut sids, mut ns) = (null_mut(), 0u32, null_mut(), 0u32);
            if DeriveCapabilitySidsFromName(ancho(nombre).as_ptr(), &mut grupos, &mut ng, &mut sids, &mut ns) == 0 || ns == 0 {
                eprintln!("capacidad desconocida: {nombre}");
                continue;
            }
            capacidades.push(SID_AND_ATTRIBUTES { Sid: *sids, Attributes: SE_GROUP_ENABLED as u32 });
        }
        let permisos = SECURITY_CAPABILITIES { AppContainerSid: sid.0, Capabilities: if capacidades.is_empty() { null_mut() } else { capacidades.as_mut_ptr() }, CapabilityCount: capacidades.len() as u32, Reserved: 0 };
        // Para buscar qué defensa molesta: PROTOTIPO_QUITAR=<bit>,<bit>…
        let quitar: u64 = std::env::var("PROTOTIPO_QUITAR").unwrap_or_default().split(',').filter_map(|b| b.trim().parse::<u32>().ok()).map(|b| 1u64 << b).fold(0, |a, b| a | b);
        let (sin_hijos, sin_lo_comun, defensas) = (1u32, 1u32, DEFENSAS & !quitar);
        let trabajos = [trabajo.as_raw_handle()];
        let mut atributos: Vec<(u32, *const c_void, usize)> = vec![(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, hereda.as_ptr().cast(), size_of_val(&hereda))];
        if aislado {
            atributos.extend([
                (PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, (&raw const permisos).cast(), size_of_val(&permisos)),
                (PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, (&raw const sin_hijos).cast(), size_of_val(&sin_hijos)),
                (PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY, (&raw const defensas).cast(), size_of_val(&defensas)),
                (PROC_THREAD_ATTRIBUTE_JOB_LIST, trabajos.as_ptr().cast(), size_of_val(&trabajos)),
            ]);
            if std::env::var_os("PROTOTIPO_NO_LPAC").is_none() {
                atributos.push((PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY, (&raw const sin_lo_comun).cast(), size_of_val(&sin_lo_comun)));
            }
        }
        let mut tamano = 0;
        InitializeProcThreadAttributeList(null_mut(), atributos.len() as u32, 0, &mut tamano);
        let mut memoria = vec![0u64; tamano.div_ceil(8)];
        let lista: LPPROC_THREAD_ATTRIBUTE_LIST = memoria.as_mut_ptr().cast();
        if InitializeProcThreadAttributeList(lista, atributos.len() as u32, 0, &mut tamano) == 0 {
            return None;
        }
        let puestos = atributos.iter().all(|&(a, valor, n)| UpdateProcThreadAttribute(lista, 0, a as usize, valor, n, null_mut(), null()) != 0);
        let mut inicio: STARTUPINFOEXW = zeroed();
        inicio.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        inicio.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        (inicio.StartupInfo.hStdInput, inicio.StartupInfo.hStdOutput) = (hereda[0], hereda[1]);
        inicio.lpAttributeList = lista;
        let suyos = solo_el_usuario.atributos();
        let sistema = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let comillas: Vec<String> = args.iter().map(|a| format!("\"{a}\"")).collect();
        let mut linea = ancho(format!("\"{}\" {}", programa.display(), comillas.join(" ")));
        let datos = std::env::var_os("LOCALAPPDATA")?;
        let mut entorno: Vec<u16> = ["LOCALAPPDATA=".as_ref(), &*datos, "\0SystemRoot=".as_ref(), &*sistema].into_iter().flat_map(OsStr::encode_wide).collect();
        entorno.extend([0, 0]);
        let mut p: PROCESS_INFORMATION = zeroed();
        let modo = EXTENDED_STARTUPINFO_PRESENT | DETACHED_PROCESS | CREATE_UNICODE_ENVIRONMENT;
        let mut crear = || CreateProcessW(ancho(&programa).as_ptr(), linea.as_mut_ptr(), &suyos, &suyos, 1, modo, entorno.as_ptr().cast(), ancho(&sistema).as_ptr(), &inicio.StartupInfo, &mut p) != 0;
        let creado = puestos
            && (crear()
                || (0..5).any(|i| {
                    if GetLastError() != ERROR_FILE_NOT_FOUND {
                        return false;
                    }
                    std::thread::sleep(Duration::from_millis(20 * i));
                    Sid::registrar();
                    crear()
                }));
        DeleteProcThreadAttributeList(lista);
        if !creado {
            eprintln!("CreateProcessW: error {}", GetLastError());
            return None;
        }
        CloseHandle(p.hThread);
        CloseHandle(p.hProcess);
        drop((suya, suyo, entrada));
        // El trabajo se queda abierto hasta que acabe el prototipo (si se suelta, Windows mata al hijo)
        std::mem::forget(trabajo);
        Some(salida.into())
    }
}

pub fn en_appcontainer() -> bool {
    unsafe {
        let mut testigo = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut testigo) == 0 {
            return false;
        }
        let testigo = OwnedHandle::from_raw_handle(testigo);
        let (mut aislado, mut n) = (0u32, 0);
        GetTokenInformation(testigo.as_raw_handle(), TokenIsAppContainer, (&raw mut aislado).cast(), 4, &mut n) != 0 && aislado != 0
    }
}

pub fn memoria() -> String {
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS = zeroed();
        m.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb);
        format!("pico de memoria usada {} MB, pico de memoria reservada {} MB", m.PeakWorkingSetSize >> 20, m.PeakPagefileUsage >> 20)
    }
}

/// Carga cada biblioteca que necesita ONNX Runtime y dice cuál falla.
pub fn probar_dll(ort: &Path) {
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
    let mut nombres: Vec<String> = ["KERNEL32.dll", "ADVAPI32.dll", "MSVCP140.dll", "MSVCP140_1.dll", "VCRUNTIME140.dll", "VCRUNTIME140_1.dll", "SETUPAPI.dll", "SHELL32.dll", "dbghelp.dll", "dxgi.dll", "api-ms-win-core-path-l1-1-0.dll", "api-ms-win-crt-runtime-l1-1-0.dll"].map(String::from).to_vec();
    nombres.push(ort.display().to_string());
    for f in [ort.to_path_buf(), ort.with_file_name("det.onnx"), ort.parent().unwrap().parent().unwrap().join("pdfium.dll"), ort.parent().unwrap().parent().unwrap().join("onnxruntime.dll")] {
        println!("  abrir para leer {}: {:?}", f.display(), std::fs::File::open(&f).map(|_| ()).map_err(|e| e.raw_os_error()));
    }
    nombres.push(ort.parent().unwrap().parent().unwrap().join("onnxruntime.dll").display().to_string());
    for n in nombres {
        let h = unsafe { LoadLibraryW(ancho(&n).as_ptr()) };
        let e = unsafe { GetLastError() };
        println!("  dll {n}: {}", if h.is_null() { format!("FALLA, error {e}") } else { "bien".into() });
    }
}
