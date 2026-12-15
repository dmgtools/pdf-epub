//! El repaso de lo que devuelve el proceso aislado: un proceso «malicioso» de mentira devuelve libros con trampas, y
//! el EPUB sale limpio o no sale.

use nucleo::libro::{Bloque, Capitulo, EnLinea, EntradaIndice, Formato, Imagen, Libro, Nota, Pixeles};
use nucleo::{Error, Estado, Idioma, Leido, Opciones};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

fn parrafo(t: &str) -> Bloque {
    Bloque::Parrafo { contenido: vec![EnLinea::Texto { texto: t.into(), cursiva: false, negrita: false }], centrado: false }
}

fn libro() -> Libro {
    Libro {
        titulo: "Prueba <b>".into(),
        autor: Some("A\"utor".into()),
        idioma: Idioma::Castellano,
        identificador: "urn:uuid:00000000-0000-0000-0000-000000000000".into(),
        portada: None,
        capitulos: vec![Capitulo {
            titulo: Some("Uno".into()),
            bloques: vec![Bloque::Titulo { nivel: 1, texto: "Uno".into(), ancla: "t1".into() }, parrafo("Hola")],
        }],
        indice: vec![EntradaIndice { titulo: "Uno".into(), nivel: 1, capitulo: 0, ancla: Some("t1".into()) }],
        imagenes: vec![],
        notas: vec![],
        paginas_pdf: 1,
    }
}

/// Una imagen de verdad, codificada como lo haría la app.
fn imagen(id: usize) -> Imagen {
    let p = Pixeles { id, portada: false, ancho: 8, alto: 8, canales: 3, formato: Formato::Jpg, calidad: 80 };
    Imagen { id, datos: p.codificar(&[128; 8 * 8 * 3]).unwrap(), extension: Formato::Jpg, ancho: 8, alto: 8, pagina: 1, alt: None }
}

/// Un PDF de mentira (solo se mira que empiece como uno) en una carpeta propia de cada prueba.
fn pdf(nombre: &str) -> PathBuf {
    let carpeta = std::env::temp_dir().join(format!("pdf-epub-repaso-{}-{nombre}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let ruta = carpeta.join("libro.pdf");
    std::fs::write(&ruta, "%PDF-1.4").unwrap();
    ruta
}

/// Convierte con un proceso que devuelve `leido` y da el estado, y el texto de todo el EPUB si se ha guardado.
fn convertir(nombre: &str, leido: Leido) -> (Estado, Option<String>) {
    let ruta = pdf(nombre);
    let mut leido = Some(leido);
    let estado = nucleo::convertir_con(&ruta, &Opciones::default(), &mut |_| {}, &AtomicBool::new(false), &mut |_, _, _, _| {
        Ok(leido.take().unwrap())
    });
    let carpeta = ruta.parent().unwrap();
    assert!(!carpeta.join("libro.epub.part").exists(), "queda el .part");
    let texto = std::fs::File::open(carpeta.join("libro.epub")).ok().map(|f| {
        let mut z = zip::ZipArchive::new(f).unwrap();
        let mut todo = String::new();
        for i in 0..z.len() {
            let mut e = z.by_index(i).unwrap();
            if !e.name().unwrap().ends_with(".jpg") {
                e.read_to_string(&mut todo).unwrap();
            }
        }
        todo
    });
    std::fs::remove_dir_all(carpeta).unwrap();
    (estado, texto)
}

fn texto(libro: Libro) -> Leido {
    Leido::Texto { libro, paginas_ocr: 0, confianza_ocr: None }
}

fn rechazado(nombre: &str, leido: Leido) {
    let (estado, epub) = convertir(nombre, leido);
    assert!(matches!(estado, Estado::Fallo(Error::Rechazado)), "{nombre}: {estado:?}");
    assert!(epub.is_none(), "{nombre}: se ha guardado");
}

#[test]
fn un_libro_normal_se_guarda() {
    let mut l = libro();
    l.imagenes.push(imagen(1));
    l.capitulos[0].bloques.push(Bloque::Imagen { id: 1 });
    // Una entrada del índice que lleva a una página
    l.capitulos[0].bloques.push(Bloque::MarcaPagina(2));
    l.indice.push(EntradaIndice { titulo: "Dos".into(), nivel: 1, capitulo: 0, ancla: Some("pag2".into()) });
    let (estado, epub) = convertir("normal", texto(l));
    assert!(matches!(estado, Estado::Convertido { .. }), "{estado:?}");
    assert!(epub.is_some());
}

#[test]
fn el_texto_con_etiquetas_sale_como_texto() {
    let mut l = libro();
    l.capitulos[0].bloques.push(parrafo("<script>alert(1)</script> <a href=\"http://malo.example\">pulsa</a>"));
    l.capitulos[0].titulo = Some("<img src=x onerror=alert(1)>".into());
    let (estado, epub) = convertir("etiquetas", texto(l));
    assert!(matches!(estado, Estado::Convertido { .. }), "{estado:?}");
    let epub = epub.unwrap();
    assert!(!epub.contains("<script") && !epub.contains("<a href=\"http") && !epub.contains("<img src=x"));
    assert!(epub.contains("&lt;script&gt;"));
}

#[test]
fn un_ancla_con_trampa_no_se_guarda() {
    let mut l = libro();
    l.capitulos[0].bloques[0] = Bloque::Titulo { nivel: 1, texto: "Uno".into(), ancla: "t1\" onclick=\"alert(1)".into() };
    rechazado("ancla", texto(l));
    let mut l = libro();
    l.indice[0].ancla = Some("http://malo.example".into());
    rechazado("ancla-indice", texto(l));
}

#[test]
fn lo_que_apunta_fuera_del_libro_no_se_guarda() {
    let mut l = libro();
    l.capitulos[0].bloques.push(Bloque::Parrafo { contenido: vec![EnLinea::Nota(7)], centrado: false });
    rechazado("nota", texto(l));
    let mut l = libro();
    l.notas.push(Nota { marca: "1".into(), contenido: vec![EnLinea::Nota(3)] });
    rechazado("nota-en-nota", texto(l));
    let mut l = libro();
    l.indice[0].capitulo = 9;
    rechazado("capitulo", texto(l));
    let mut l = libro();
    l.imagenes = vec![imagen(1), imagen(1)];
    rechazado("imagen-repetida", texto(l));
}

#[test]
fn una_imagen_rota_no_se_guarda() {
    let mut l = libro();
    let mut rota = imagen(1);
    rota.datos = b"<svg onload=alert(1)>".to_vec();
    l.imagenes.push(rota);
    rechazado("imagen-rota", texto(l));
}

#[test]
fn los_pixeles_tienen_que_cuadrar() {
    let p = Pixeles { id: 1, portada: false, ancho: 8, alto: 8, canales: 3, formato: Formato::Jpg, calidad: 80 };
    assert!(p.codificar(&[0; 8 * 8 * 3]).is_some());
    assert!(p.codificar(&[0; 8 * 8 * 3 - 1]).is_none(), "le falta un byte");
    assert!(Pixeles { canales: 4, ..p.clone() }.codificar(&[0; 8 * 8 * 4]).is_none(), "JPEG con transparencia");
    assert!(Pixeles { canales: 7, formato: Formato::Png, ..p.clone() }.codificar(&[0; 8 * 8 * 7]).is_none());
    assert!(Pixeles { ancho: 0, ..p }.codificar(&[]).is_none());
}

/// El repaso final, sobre EPUB hechos a mano con lo que no puede llevar.
#[test]
fn el_repaso_final_encuentra_lo_que_no_va() {
    let carpeta = std::env::temp_dir().join(format!("pdf-epub-repaso-{}-final", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let epub = |nombre: &str, archivos: &[(&str, &str)]| -> PathBuf {
        let ruta = carpeta.join(format!("{nombre}.epub"));
        let mut z = zip::ZipWriter::new(std::fs::File::create(&ruta).unwrap());
        for (n, contenido) in archivos {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, contenido.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        ruta
    };
    let xhtml = |cuerpo: &str| format!("<?xml version=\"1.0\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><body>{cuerpo}</body></html>");
    let revisar = |r: &Path| nucleo::epub::revisar(r);
    let bueno = xhtml("<p>Texto con <a href=\"cap0002.xhtml#t3\">enlace</a> y &lt;script&gt; escrito.</p><img src=\"img/i0001.jpg\" alt=\"x\"/>");
    assert_eq!(revisar(&epub("bueno", &[("mimetype", "application/epub+zip"), ("OEBPS/cap0001.xhtml", &bueno)])), Ok(()));
    for (nombre, cuerpo) in [
        ("script", "<script>alert(1)</script>"),
        ("evento", "<p onclick=\"alert(1)\">x</p>"),
        ("enlace-fuera", "<a href=\"https://malo.example\">x</a>"),
        ("javascript", "<a href=\"javascript:alert(1)\">x</a>"),
        ("entidad", "<a href=\"&#106;avascript&#58;alert(1)\">x</a>"),
        ("ruta-absoluta", "<img src=\"/etc/passwd\"/>"),
        ("iframe", "<iframe src=\"x.xhtml\"></iframe>"),
        ("svg-script", "<svg:script>alert(1)</svg:script>"),
        ("estilo", "<p style=\"background:url(http://malo.example)\">x</p>"),
    ] {
        let r = epub(nombre, &[("mimetype", "application/epub+zip"), ("OEBPS/cap0001.xhtml", &xhtml(cuerpo))]);
        assert_eq!(revisar(&r), Err(Error::Rechazado), "{nombre}");
    }
    let r = epub("entidades", &[("OEBPS/cap0001.xhtml", "<!DOCTYPE html [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><html/>")]);
    assert_eq!(revisar(&r), Err(Error::Rechazado), "entidades");
    let r = epub("css", &[("OEBPS/estilo.css", "p { background: url(http://malo.example/x.png) }")]);
    assert_eq!(revisar(&r), Err(Error::Rechazado), "css");
    let r = epub("tipo", &[("OEBPS/programa.js", "alert(1)")]);
    assert_eq!(revisar(&r), Err(Error::Rechazado), "tipo de archivo");
    let r = epub("fuera", &[("../fuera.xhtml", &bueno)]);
    assert_eq!(revisar(&r), Err(Error::Rechazado), "ruta fuera del libro");
    std::fs::remove_dir_all(&carpeta).unwrap();
}
