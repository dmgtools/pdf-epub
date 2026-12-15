//! El aislamiento en Linux, sin permisos especiales: `no_new_privs`, límite de memoria, sin volcados, Landlock (solo
//! puede leer lo suyo, si el núcleo lo tiene) y seccomp (sin red, sin abrir programas, sin escribir archivos y sin
//! tocar otros procesos, siempre). En Android, solo seccomp y sin volcados: lo demás ya lo hace `isolatedProcess`, y
//! el límite de memoria lo pone el sistema.

#[cfg(target_os = "linux")]
use landlock::{ABI, Access, AccessFs, AccessNet, Ruleset, RulesetAttr, RulesetCreatedAttr, Scope, path_beneath_rules};
use seccompiler::{SeccompAction, SeccompCmpArgLen as Largo, SeccompCmpOp as Op, SeccompCondition as Si, SeccompFilter, SeccompRule, TargetArch};
use std::collections::BTreeMap;
use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;

/// Lo que se lee siempre, aparte de PDFium y el OCR: las bibliotecas del sistema, las fuentes (PDFium las busca en
/// `/usr/share/fonts` y `/usr/local/share/fonts` para dibujar las que el PDF no trae) y lo que mira para saber cuántos
/// núcleos hay.
#[cfg(target_os = "linux")]
const DEL_SISTEMA: [&str; 7] = ["/usr", "/lib", "/lib64", "/etc/ld.so.cache", "/proc/self", "/proc/cpuinfo", "/sys/devices/system/cpu"];

/// Versión de Landlock que entiende el núcleo (0: no lo tiene o está desactivado).
#[cfg(target_os = "linux")]
pub fn version_landlock() -> i64 {
    // landlock_create_ruleset(NULL, 0, LANDLOCK_CREATE_RULESET_VERSION)
    unsafe { libc::syscall(libc::SYS_landlock_create_ruleset, 0usize, 0usize, 1u32) }.max(0)
}

/// Encierra este proceso. Solo puede leer `leer` y lo que necesita del sistema. Si algo de lo que tiene que estar
/// siempre (todo salvo Landlock) no se puede poner, no sigue. `memoria`: la virtual que puede reservar, si se limita.
pub fn encerrar(leer: &[&Path], memoria: Option<u64>) -> bool {
    // Nada de ganar permisos al ejecutar algo (lo piden seccomp y Landlock)
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } != 0 {
        return false;
    }
    let limite = |recurso, n: u64| unsafe { libc::setrlimit(recurso, &libc::rlimit { rlim_cur: n, rlim_max: n }) == 0 };
    if memoria.is_some_and(|m| !limite(libc::RLIMIT_AS, m)) || !limite(libc::RLIMIT_CORE, 0) {
        return false;
    }
    // Sin Landlock (núcleo anterior al 5.13 o desactivado) sigue: seccomp ya impide escribir, la red y los programas
    #[cfg(target_os = "linux")]
    landlock(leer);
    #[cfg(target_os = "android")]
    let _ = leer;
    seccomp().is_some()
}

#[cfg(target_os = "linux")]
fn landlock(leer: &[&Path]) {
    let abi = ABI::V6;
    let mut lectura: Vec<PathBuf> = leer.iter().map(|p| p.to_path_buf()).collect();
    lectura.extend(DEL_SISTEMA.map(PathBuf::from));
    lectura.retain(|p| p.exists());
    // Con lo que tenga el núcleo: sin las restricciones que no conoce
    let _ = Ruleset::default()
        .handle_access(AccessFs::from_all(abi))
        .and_then(|r| r.handle_access(AccessNet::from_all(abi)))
        .and_then(|r| r.scope(Scope::from_all(abi)))
        .and_then(|r| r.create())
        .and_then(|r| r.add_rules(path_beneath_rules(&lectura, AccessFs::from_read(abi))))
        .and_then(|r| r.restrict_self());
}

fn seccomp() -> Option<()> {
    let siempre = Vec::new;
    // Solo los 32 bits de abajo: así los ven `kill` (un pid es un int) e `ioctl` (el núcleo descarta los de arriba)
    let si = |arg: u8, op: Op, valor: u64| SeccompRule::new(vec![Si::new(arg, Largo::Dword, op, valor).ok()?]).ok();
    let mascara = |arg: u8, m: u64, valor: u64| SeccompRule::new(vec![Si::new(arg, Largo::Dword, Op::MaskedEq(m), valor).ok()?]).ok();
    // Abrir para escribir o crear: con O_WRONLY, O_RDWR, O_CREAT o O_TRUNC
    let escribe = |arg: u8| -> Option<Vec<SeccompRule>> {
        let modo = libc::O_ACCMODE as u64;
        Some(vec![
            mascara(arg, modo, libc::O_WRONLY as u64)?,
            mascara(arg, modo, libc::O_RDWR as u64)?,
            mascara(arg, libc::O_CREAT as u64, libc::O_CREAT as u64)?,
            mascara(arg, libc::O_TRUNC as u64, libc::O_TRUNC as u64)?,
        ])
    };
    let yo = std::process::id() as u64;
    let mut no: BTreeMap<i64, Vec<SeccompRule>> = BTreeMap::new();
    // Red
    for s in [libc::SYS_socket, libc::SYS_socketpair, libc::SYS_connect, libc::SYS_bind, libc::SYS_listen, libc::SYS_accept, libc::SYS_accept4] {
        no.insert(s, siempre());
    }
    // Otros programas y otros procesos (los hilos sí: clone con CLONE_THREAD). Señales, solo a sí mismo
    for s in [
        libc::SYS_execve,
        libc::SYS_execveat,
        libc::SYS_ptrace,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_process_madvise,
        libc::SYS_pidfd_open,
        libc::SYS_pidfd_getfd,
        libc::SYS_pidfd_send_signal,
        libc::SYS_tkill,
        libc::SYS_rt_sigqueueinfo,
        libc::SYS_rt_tgsigqueueinfo,
        libc::SYS_kcmp,
    ] {
        no.insert(s, siempre());
    }
    no.insert(libc::SYS_clone, vec![mascara(0, libc::CLONE_THREAD as u64, 0)?]);
    no.insert(libc::SYS_kill, vec![si(0, Op::Ne, yo)?]);
    no.insert(libc::SYS_tgkill, vec![si(0, Op::Ne, yo)?]);
    // Escribir en una terminal como si se tecleara
    // (en glibc son u64 y en Android, i32)
    #[allow(clippy::unnecessary_cast)]
    let (tiocsti, tioclinux) = (libc::TIOCSTI as u64, libc::TIOCLINUX as u64);
    no.insert(libc::SYS_ioctl, vec![si(1, Op::Eq, tiocsti)?, si(1, Op::Eq, tioclinux)?]);
    // Archivos: escribir, crear, borrar, cambiar
    no.insert(libc::SYS_openat, escribe(2)?);
    // Las llamadas antiguas, que en ARM ya no existen
    #[cfg(target_arch = "x86_64")]
    {
        no.insert(libc::SYS_open, escribe(1)?);
        for s in [
            libc::SYS_fork,
            libc::SYS_vfork,
            libc::SYS_creat,
            libc::SYS_mkdir,
            libc::SYS_rmdir,
            libc::SYS_unlink,
            libc::SYS_rename,
            libc::SYS_link,
            libc::SYS_symlink,
            libc::SYS_chmod,
            libc::SYS_chown,
            libc::SYS_lchown,
            libc::SYS_mknod,
            libc::SYS_utimes,
            libc::SYS_utime,
            libc::SYS_truncate,
        ] {
            no.insert(s, siempre());
        }
    }
    // En ARM existe, pero la biblioteca libc de Android no le da nombre (es la 45 de asm-generic/unistd.h)
    #[cfg(target_arch = "aarch64")]
    no.insert(45, siempre());
    for s in [
        libc::SYS_mkdirat,
        libc::SYS_unlinkat,
        libc::SYS_renameat,
        libc::SYS_renameat2,
        libc::SYS_linkat,
        libc::SYS_symlinkat,
        libc::SYS_fchmodat,
        libc::SYS_fchownat,
        libc::SYS_mknodat,
        libc::SYS_utimensat,
        libc::SYS_setxattr,
        libc::SYS_lsetxattr,
        libc::SYS_removexattr,
        libc::SYS_lremovexattr,
    ] {
        no.insert(s, siempre());
    }
    // Lo que se salta seccomp o sirve para escapar
    for s in [
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_userfaultfd,
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_pivot_root,
        libc::SYS_chroot,
        libc::SYS_kexec_load,
        libc::SYS_init_module,
        libc::SYS_finit_module,
        libc::SYS_delete_module,
        libc::SYS_open_by_handle_at,
        libc::SYS_name_to_handle_at,
        libc::SYS_setrlimit,
        libc::SYS_prlimit64,
        libc::SYS_fanotify_init,
        libc::SYS_quotactl,
        libc::SYS_swapon,
        libc::SYS_swapoff,
        libc::SYS_reboot,
    ] {
        no.insert(s, siempre());
    }
    let filtro = SeccompFilter::new(no, SeccompAction::Allow, SeccompAction::Errno(libc::EPERM as u32), arquitectura()?).ok()?;
    // clone3 y openat2 llevan los datos en una estructura que seccomp no puede mirar: «no existe», y glibc usa clone y
    // openat, que sí se miran
    let nuevas = BTreeMap::from([(libc::SYS_clone3, siempre()), (libc::SYS_openat2, siempre())]);
    let filtro2 = SeccompFilter::new(nuevas, SeccompAction::Allow, SeccompAction::Errno(libc::ENOSYS as u32), arquitectura()?).ok()?;
    for f in [filtro, filtro2] {
        let bpf: seccompiler::BpfProgram = f.try_into().ok()?;
        // En Android, a todos los hilos del proceso (también los de Java, que ya estaban); en Linux aún no hay otros
        if cfg!(target_os = "android") {
            seccompiler::apply_filter_all_threads(&bpf).ok()?;
        } else {
            seccompiler::apply_filter(&bpf).ok()?;
        }
    }
    Some(())
}

/// Solo las que se publican: x86-64 (Linux y Android) y ARM de 64 bits (Android). En otra, sin filtro no hay
/// aislamiento, y el PDF no se abre.
fn arquitectura() -> Option<TargetArch> {
    if cfg!(target_arch = "x86_64") {
        Some(TargetArch::x86_64)
    } else if cfg!(target_arch = "aarch64") {
        Some(TargetArch::aarch64)
    } else {
        None
    }
}
