//! El aislamiento en Linux, sin permisos especiales: `no_new_privs`, límite de memoria, Landlock (solo puede leer lo
//! suyo, si el núcleo lo tiene) y seccomp (sin red, sin abrir programas y sin escribir archivos, siempre).

use landlock::{ABI, Access, AccessFs, AccessNet, Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetStatus, Scope, path_beneath_rules};
use seccompiler::{SeccompAction, SeccompCmpArgLen as Largo, SeccompCmpOp as Op, SeccompCondition as Si, SeccompFilter, SeccompRule, TargetArch};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Memoria virtual como mucho. Se mide en el prototipo: ONNX Runtime y glibc reservan mucha que no usan.
const MEMORIA: u64 = 8 << 30;

/// Encierra este proceso. Lo que puede leer: `leer` y lo que necesita del sistema (bibliotecas, fuentes).
pub fn encerrar(leer: &[PathBuf]) -> Result<String, String> {
    let mut nivel = Vec::new();
    // 1. Nada de ganar permisos al ejecutar algo (lo pide seccomp, y sin él Landlock no se puede usar)
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } != 0 {
        return Err("no_new_privs".into());
    }
    // 2. Memoria
    let limite = libc::rlimit { rlim_cur: MEMORIA, rlim_max: MEMORIA };
    if unsafe { libc::setrlimit(libc::RLIMIT_AS, &limite) } != 0 {
        return Err("límite de memoria".into());
    }
    // Sin volcados de memoria
    let cero = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    unsafe { libc::setrlimit(libc::RLIMIT_CORE, &cero) };
    nivel.push(format!("memoria virtual hasta {} GB", MEMORIA >> 30));

    // 3. Landlock
    let abi = ABI::V6;
    let mut lectura: Vec<PathBuf> = leer.to_vec();
    lectura.extend(["/usr", "/lib", "/lib64", "/etc/ld.so.cache", "/etc/fonts", "/proc/self", "/proc/cpuinfo", "/sys/devices/system/cpu"].map(PathBuf::from));
    if let Some(h) = std::env::var_os("HOME").map(PathBuf::from) {
        lectura.extend([h.join(".fonts"), h.join(".local/share/fonts")]);
    }
    lectura.retain(|p| p.exists());
    // Para probar qué pasa en un núcleo sin Landlock
    let sin_landlock = std::env::var_os("PROTOTIPO_SIN_LANDLOCK").is_some();
    let estado = if sin_landlock { None } else { Some(Ruleset::default()
        .handle_access(AccessFs::from_all(abi))
        .and_then(|r| r.handle_access(AccessNet::from_all(abi)))
        .and_then(|r| r.scope(Scope::from_all(abi)))
        .and_then(|r| r.create())
        .and_then(|r| r.add_rules(path_beneath_rules(&lectura, AccessFs::from_read(abi))))
        .and_then(|r| r.restrict_self())
        .map_err(|e| format!("Landlock: {e}"))?) };
    nivel.push(format!(
        "Landlock {}",
        match estado.map_or(RulesetStatus::NotEnforced, |e| e.ruleset) {
            RulesetStatus::FullyEnforced => "completo",
            RulesetStatus::PartiallyEnforced => "parcial",
            RulesetStatus::NotEnforced => "NO DISPONIBLE",
        }
    ));
    nivel.push(format!("ABI del núcleo: {:?}", abi_del_nucleo()));

    // 4. seccomp
    seccomp()?;
    nivel.push("seccomp".into());
    Ok(nivel.join(", "))
}

fn abi_del_nucleo() -> i64 {
    // landlock_create_ruleset(NULL, 0, LANDLOCK_CREATE_RULESET_VERSION)
    unsafe { libc::syscall(libc::SYS_landlock_create_ruleset, 0usize, 0usize, 1u32) }
}

fn seccomp() -> Result<(), String> {
    let siempre = || vec![];
    let si = |arg: u8, mascara: u64, valor: u64| SeccompRule::new(vec![Si::new(arg, Largo::Dword, Op::MaskedEq(mascara), valor).unwrap()]).unwrap();
    // Abrir para escribir o crear: con O_WRONLY, O_RDWR, O_CREAT o O_TRUNC
    let escribe = |arg: u8| {
        let modo = libc::O_ACCMODE as u64;
        vec![
            si(arg, modo, libc::O_WRONLY as u64),
            si(arg, modo, libc::O_RDWR as u64),
            si(arg, libc::O_CREAT as u64, libc::O_CREAT as u64),
            si(arg, libc::O_TRUNC as u64, libc::O_TRUNC as u64),
        ]
    };
    let mut no: BTreeMap<i64, Vec<SeccompRule>> = BTreeMap::new();
    // Red
    for s in [libc::SYS_socket, libc::SYS_socketpair, libc::SYS_connect, libc::SYS_bind, libc::SYS_listen, libc::SYS_accept, libc::SYS_accept4] {
        no.insert(s, siempre());
    }
    // Otros programas y otros procesos (los hilos sí: clone con CLONE_THREAD)
    for s in [libc::SYS_execve, libc::SYS_execveat, libc::SYS_fork, libc::SYS_vfork, libc::SYS_ptrace, libc::SYS_process_vm_readv, libc::SYS_process_vm_writev] {
        no.insert(s, siempre());
    }
    no.insert(libc::SYS_clone, vec![si(0, libc::CLONE_THREAD as u64, 0)]);
    // Archivos: escribir, crear, borrar, cambiar
    no.insert(libc::SYS_open, escribe(1));
    no.insert(libc::SYS_openat, escribe(2));
    for s in [
        libc::SYS_creat, libc::SYS_mkdir, libc::SYS_mkdirat, libc::SYS_rmdir, libc::SYS_unlink, libc::SYS_unlinkat, libc::SYS_rename, libc::SYS_renameat,
        libc::SYS_renameat2, libc::SYS_link, libc::SYS_linkat, libc::SYS_symlink, libc::SYS_symlinkat, libc::SYS_truncate, libc::SYS_chmod,
        libc::SYS_fchmodat, libc::SYS_chown, libc::SYS_lchown, libc::SYS_fchownat, libc::SYS_mknod, libc::SYS_mknodat,
    ] {
        no.insert(s, siempre());
    }
    // Lo que se salta seccomp o sirve para escapar
    for s in [
        libc::SYS_io_uring_setup, libc::SYS_io_uring_enter, libc::SYS_io_uring_register, libc::SYS_bpf, libc::SYS_perf_event_open,
        libc::SYS_userfaultfd, libc::SYS_keyctl, libc::SYS_add_key, libc::SYS_request_key, libc::SYS_mount, libc::SYS_umount2,
        libc::SYS_unshare, libc::SYS_setns, libc::SYS_pivot_root, libc::SYS_chroot, libc::SYS_kexec_load, libc::SYS_init_module,
        libc::SYS_finit_module, libc::SYS_delete_module, libc::SYS_open_by_handle_at, libc::SYS_name_to_handle_at, libc::SYS_setrlimit,
        libc::SYS_prlimit64,
    ] {
        no.insert(s, siempre());
    }
    let filtro = SeccompFilter::new(no, SeccompAction::Allow, SeccompAction::Errno(libc::EPERM as u32), TargetArch::x86_64).map_err(|e| e.to_string())?;
    // clone3 y openat2 llevan los datos en una estructura que seccomp no puede mirar: «no existe», y glibc usa clone y
    // openat, que sí se miran
    let mut nuevas = BTreeMap::new();
    nuevas.insert(libc::SYS_clone3, siempre());
    nuevas.insert(libc::SYS_openat2, siempre());
    let filtro2 = SeccompFilter::new(nuevas, SeccompAction::Allow, SeccompAction::Errno(libc::ENOSYS as u32), TargetArch::x86_64).map_err(|e| e.to_string())?;
    for f in [filtro, filtro2] {
        let bpf: seccompiler::BpfProgram = f.try_into().map_err(|e: seccompiler::BackendError| e.to_string())?;
        seccompiler::apply_filter(&bpf).map_err(|e| e.to_string())?;
    }
    Ok(())
}
