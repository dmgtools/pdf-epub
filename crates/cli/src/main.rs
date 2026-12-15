//! `pdf-epub`: línea de comandos de «Conversor PDF a EPUB».

use nucleo::{Estado, Estilo, Evento, Idioma, Limites, Modo, Opciones, SiExiste};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const AYUDA: &str = "\
pdf-epub — Conversor PDF a EPUB

Uso: pdf-epub [opciones] <archivo.pdf | carpeta>...

Cada EPUB se guarda junto a su PDF, con el mismo nombre.

Opciones:
  --modo <auto|texto|paginas>
                       texto adaptable o páginas como imagen (por defecto: según el PDF;
                       los escaneados pasan por el OCR, y lo que casi no tiene texto, como
                       un cómic, va como páginas)
  --sustituir          sustituye el .epub si ya existe (por defecto se deja)
  --numerar            si ya existe, crea «nombre (2).epub»
  --sin-subcarpetas    en las carpetas, no entra en las subcarpetas
  --sin-imagenes       quita las imágenes (EPUB más ligero)
  --sin-portada        no pone portada
  --con-cabeceras      no quita cabeceras, pies ni números de página
  --imagenes-px <n>    lado mayor de las imágenes (por defecto 1200; 0 = original)
  --estilo <clasico|moderno>
  --idioma <es|ca|en>  idioma de los libros (por defecto se detecta)
  --sin-ocr            no pasa por el OCR las páginas escaneadas (van como imagen)
  --ocr-todas          pasa por el OCR todas las páginas, aunque tengan texto
  --notas-al-final     notas al pie como enlaces normales, sin ventanita emergente
  --ocr <carpeta>      carpeta del OCR (por defecto: ocr/ junto al ejecutable)
  --simulacion         dice qué haría, sin escribir nada
  --limites <normal|estricto|ninguno>
                       límites de cada PDF: normal (2 GB, 10.000 páginas y 2 horas, por
                       defecto), estricto (200 MB, 2.000 páginas y 20 minutos) o ninguno
  --max-mb <n>         tamaño máximo del PDF en MB (0 = sin límite)
  --max-paginas <n>    páginas como mucho (0 = sin límite)
  --max-minutos <n>    minutos como mucho para cada PDF (0 = sin límite)
  --analizar           no convierte: dice de cada PDF cuántas páginas tiene (con texto y
                       escaneadas), cómo saldría (texto, con OCR o páginas como imagen), su
                       idioma, si está firmado o lleva JavaScript o adjuntos, y si pasa un
                       límite o ya tiene su EPUB
  --clave              lee de la entrada estándar la contraseña de los PDF que la pidan (el
                       EPUB sale sin contraseña; no se guarda en ningún sitio)
  --pdfium <carpeta>   carpeta donde está la biblioteca PDFium
  -h, --help           esta ayuda
  -V, --version        versión
";

fn main() -> ExitCode {
    // Si este ejecutable se ha lanzado como proceso aislado, lee su PDF y termina aquí
    aislado::si_soy_el_aislado();
    let mut op = Opciones::default();
    let mut rutas: Vec<PathBuf> = Vec::new();
    let mut carpeta_pdfium: Option<PathBuf> = None;
    let (mut analizar, mut pedir_clave) = (false, false);
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        let s = a.to_string_lossy().to_string();
        let mut valor = |nombre: &str| -> Option<String> {
            let v = args.next().map(|v| v.to_string_lossy().to_string());
            if v.is_none() {
                eprintln!("falta el valor de {nombre}");
            }
            v
        };
        match s.as_str() {
            "-h" | "--help" => {
                print!("{AYUDA}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("pdf-epub {}", nucleo::VERSION);
                return ExitCode::SUCCESS;
            }
            "--analizar" => analizar = true,
            "--clave" => pedir_clave = true,
            "--sustituir" => op.si_existe = SiExiste::Sustituir,
            "--numerar" => op.si_existe = SiExiste::Numerar,
            "--sin-subcarpetas" => op.subcarpetas = false,
            "--sin-imagenes" => op.imagenes = false,
            "--sin-portada" => op.portada = false,
            "--con-cabeceras" => op.quitar_cabeceras = false,
            "--simulacion" => op.simulacion = true,
            "--sin-ocr" => op.ocr = false,
            "--ocr-todas" => op.ocr_todas = true,
            "--notas-al-final" => op.notas_emergentes = false,
            "--ocr" => match valor(&s) {
                Some(v) => op.carpeta_ocr = Some(PathBuf::from(v)),
                None => return ExitCode::from(2),
            },
            "--imagenes-px" => match valor(&s).and_then(|v| v.parse().ok()) {
                Some(n) => op.lado_imagen = n,
                None => return ExitCode::from(2),
            },
            "--modo" => match valor(&s).as_deref() {
                Some("auto") => op.modo = Modo::Automatico,
                Some("texto") => op.modo = Modo::Texto,
                Some("paginas" | "páginas") => op.modo = Modo::Paginas,
                _ => return ExitCode::from(2),
            },
            "--estilo" => match valor(&s).as_deref() {
                Some("clasico" | "clásico") => op.estilo = Estilo::Clasico,
                Some("moderno") => op.estilo = Estilo::Moderno,
                _ => return ExitCode::from(2),
            },
            "--idioma" => match valor(&s).as_deref() {
                Some("es") => op.idioma = Some(Idioma::Castellano),
                Some("ca") => op.idioma = Some(Idioma::Catalan),
                Some("en") => op.idioma = Some(Idioma::Ingles),
                _ => return ExitCode::from(2),
            },
            "--limites" | "--límites" => match valor(&s).as_deref() {
                Some("normal") => op.limites = Limites::NORMALES,
                Some("estricto") => op.limites = Limites::ESTRICTOS,
                Some("ninguno") => op.limites = Limites::NINGUNO,
                _ => return ExitCode::from(2),
            },
            "--max-mb" => match valor(&s).and_then(|v| v.parse::<u64>().ok()) {
                Some(n) => op.limites.bytes = (n > 0).then_some(n.saturating_mul(1 << 20)),
                None => return ExitCode::from(2),
            },
            "--max-paginas" | "--max-páginas" => match valor(&s).and_then(|v| v.parse::<usize>().ok()) {
                Some(n) => op.limites.paginas = (n > 0).then_some(n),
                None => return ExitCode::from(2),
            },
            "--max-minutos" => match valor(&s).and_then(|v| v.parse::<u64>().ok()) {
                Some(n) => op.limites.tiempo = (n > 0).then_some(Duration::from_secs(n.saturating_mul(60))),
                None => return ExitCode::from(2),
            },
            "--pdfium" => match valor(&s) {
                Some(v) => carpeta_pdfium = Some(PathBuf::from(v)),
                None => return ExitCode::from(2),
            },
            _ if s.starts_with('-') => {
                eprintln!("opción desconocida: {s}\n\n{AYUDA}");
                return ExitCode::from(2);
            }
            _ => rutas.push(PathBuf::from(a)),
        }
    }
    if rutas.is_empty() {
        eprint!("{AYUDA}");
        return ExitCode::from(2);
    }

    if pedir_clave {
        // Sin repetirla en ningún mensaje: solo se le da a cada proceso aislado
        let mut clave = String::new();
        if std::io::stdin().read_line(&mut clave).is_err() {
            eprintln!("no se ha podido leer la contraseña");
            return ExitCode::from(2);
        }
        op.clave = Some(clave.trim_end_matches(['\r', '\n']).to_string()).filter(|c| !c.is_empty());
    }

    // Cada PDF se lee en un proceso aislado nuevo (este mismo ejecutable): aquí solo se escribe el EPUB
    let taller = match aislado::Taller::nuevo(carpeta_pdfium.as_deref(), op.carpeta_ocr.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("❌ {e}");
            return ExitCode::FAILURE;
        }
    };
    // El instalador no cambia los archivos mientras convierte
    aislado::avisar(aislado::EN_USO);
    if analizar {
        return analizar_todos(&taller, &rutas, &op);
    }
    let cancelado = AtomicBool::new(false);
    let mut progreso = |e: Evento| match e {
        Evento::Empieza { archivo, indice, total } => {
            eprint!("[{indice}/{total}] {} ", archivo.display());
        }
        Evento::Pagina { pagina, de } | Evento::Ocr { pagina, de } => {
            if pagina == de || pagina % 50 == 0 {
                eprint!(".");
                let _ = std::io::stderr().flush();
            }
        }
        Evento::Termina { estado, .. } => {
            eprintln!();
            match estado {
                Estado::Convertido { destino, detalles: d } if d.fijo => println!(
                    "  ✅ {} ({} págs. como imagen, idioma {}, {:.1} MB, {:.1} s)",
                    destino.display(),
                    d.paginas,
                    d.idioma.unwrap_or("?"),
                    d.bytes as f64 / 1_048_576.0,
                    d.segundos
                ),
                Estado::Convertido { destino, detalles: d } => {
                    let ocr = match d.confianza_ocr {
                        Some(c) => format!(", OCR en {} págs. (confianza {:.0} %)", d.paginas_ocr, c * 100.0),
                        None => String::new(),
                    };
                    println!(
                        "  {} {} ({} págs., {} capítulos, {} imágenes, idioma {}{ocr}, {:.1} MB, {:.1} s){}",
                        if d.revisar() { "🟠" } else { "✅" },
                        destino.display(),
                        d.paginas,
                        d.capitulos,
                        d.imagenes,
                        d.idioma.unwrap_or("?"),
                        d.bytes as f64 / 1_048_576.0,
                        d.segundos,
                        if d.revisar() { " · con OCR, revisar" } else { "" }
                    )
                }
                Estado::YaExistia { destino } => println!("  ⚪ ya existía: {}", destino.display()),
                Estado::Simulado { destino } => println!("  🔎 crearía: {}", destino.display()),
                Estado::Fallo(e) => println!("  ❌ {e}"),
            }
        }
        Evento::Escribiendo => {}
    };
    let mut leer = |ruta: &std::path::Path, encargo: &nucleo::Encargo, progreso: &mut dyn FnMut(Evento), parar: &(dyn Fn() -> bool + Sync)| {
        taller.leer(ruta, encargo, progreso, parar)
    };
    let resultados = nucleo::convertir_lote_con(&rutas, &op, &mut progreso, &cancelado, &mut leer);
    let fallos = resultados.iter().filter(|(_, e)| matches!(e, Estado::Fallo(_))).count();
    let hechos = resultados.iter().filter(|(_, e)| matches!(e, Estado::Convertido { .. })).count();
    println!("\nConvertidos: {hechos} · ya existían u omitidos: {} · con error: {fallos}", resultados.len() - hechos - fallos);
    if fallos > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// `--analizar`: lo que diría la pantalla previa de la app, sin convertir nada.
fn analizar_todos(taller: &aislado::Taller, rutas: &[PathBuf], op: &Opciones) -> ExitCode {
    let pdfs = nucleo::expandir(rutas, op.subcarpetas);
    if pdfs.is_empty() {
        eprintln!("no hay ningún PDF");
        return ExitCode::FAILURE;
    }
    let mut fallos = 0;
    for (i, ruta) in pdfs.iter().enumerate() {
        println!("[{}/{}] {}", i + 1, pdfs.len(), ruta.display());
        let bytes = std::fs::metadata(ruta).map(|m| m.len()).unwrap_or(0);
        let mb = bytes as f64 / 1_048_576.0;
        let d = match taller.analizar(ruta, &nucleo::Encargo::nuevo(ruta, op), &|| false) {
            Ok(d) => d,
            Err(e) => {
                println!("  ❌ {e}");
                fallos += 1;
                continue;
            }
        };
        let fijo = d.saldra_fijo(op.modo);
        let como = if fijo {
            "páginas como imagen".to_string()
        } else if d.escaneadas > 0 && op.ocr {
            format!("texto, con OCR en {} págs.", d.escaneadas)
        } else {
            "texto".to_string()
        };
        let idioma = op.idioma.or(d.idioma).map_or("?", |i| i.codigo());
        println!(
            "  {} {} págs. ({} con texto, {} escaneadas) · saldrá como {como} · idioma {idioma} · {mb:.1} MB",
            if fijo { "🖼️" } else if d.escaneadas * 2 > d.paginas { "🔍" } else if d.escaneadas > 0 { "🧩" } else { "📖" },
            d.paginas,
            d.con_texto,
            d.escaneadas
        );
        if d.firmado {
            println!("  ✍️ firmado digitalmente: el EPUB no lleva la firma");
        }
        if d.javascript || d.adjuntos {
            println!("  🛡️ lleva JavaScript o adjuntos: ni se ejecutan ni pasan al EPUB");
        }
        if op.limites.paginas.is_some_and(|m| d.paginas > m) || op.limites.bytes.is_some_and(|m| bytes > m) {
            println!("  ⚠️ pasa un límite (--limites, --max-mb o --max-paginas): no se convertiría");
        }
        let epub = nucleo::ruta_epub(ruta);
        if epub.exists() {
            let que = match op.si_existe {
                SiExiste::Dejar => "se deja como está",
                SiExiste::Sustituir => "se sustituiría",
                SiExiste::Numerar => "se crearía otro, numerado",
            };
            println!("  📄 ya tiene su EPUB: {que}");
        }
        if d.con_clave {
            println!("  🔑 con contraseña: el EPUB sale sin ella");
        }
    }
    if fallos > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

