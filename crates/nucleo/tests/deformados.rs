//! PDF deformados: se estropean los de tests/corpus y un libro inventado de muchas formas. Ninguno puede cerrar el
//! programa, dejarlo colgado ni dar un libro que la app rechace (`Error::Rechazado` es para lo que devuelve un proceso
//! aislado que ya no es de fiar, no para un PDF roto).
//!
//! Las formas salen de una semilla, así que siempre son las mismas. Para una tanda larga, cada semilla en su terminal:
//! `SEMILLA=2 DEFORMADOS=3000 cargo test -p nucleo --test deformados -- --nocapture`. Las sumas que se desbordan también
//! cuentan como fallo. Otras variables:
//!
//! - `CASO=<n>`: solo ese caso de la semilla, y se queda su PDF en la carpeta temporal.
//! - `EPUBS=<carpeta>`: guarda ahí los EPUB, para pasarlos por `herramientas/validar-epub.sh`.
//!
//! Si PDFium cierra el proceso, el PDF culpable es el que queda en la carpeta temporal, `pdf-epub-deformados-<proceso>`.

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use nucleo::pdf::{Fuente, cargar_pdfium};
use nucleo::{Encargo, Error, Estado, Modo, Opciones, SiExiste, convertir, diagnosticar};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// Más que esto con un documento de unas pocas páginas es un cuelgue.
const TOPE: Duration = Duration::from_secs(20);

// Una sola prueba: PDFium no admite varios hilos a la vez
#[test]
fn pdf_deformados() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let recursos = raiz.join("recursos").join(if cfg!(windows) { "win-x64" } else { "linux-x64" });
    let pdfium = cargar_pdfium(Some(&recursos)).expect("falta PDFium: herramientas/recursos.sh");
    let corpus = |n: &str| std::fs::read(raiz.join("tests/corpus").join(n)).unwrap();
    let numero = |n: &str| std::env::var(n).ok().and_then(|v| v.parse::<u64>().ok());
    let carpeta = std::env::temp_dir().join(format!("pdf-epub-deformados-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let ruta = carpeta.join("libro.pdf");
    let epubs = std::env::var_os("EPUBS").map(PathBuf::from);

    let convierte = |pdf: &[u8], modo: Modo| {
        std::fs::write(&ruta, pdf).unwrap();
        let op = Opciones { modo, si_existe: SiExiste::Sustituir, carpeta_ocr: Some(recursos.join("ocr")), ..Default::default() };
        let _ = diagnosticar(&pdfium, &Fuente::abrir(&ruta).unwrap(), &Encargo::nuevo(&ruta, &op));
        convertir(&pdfium, &ruta, &op, &mut |_| {}, &AtomicBool::new(false))
    };

    // El inventado sale casi todas las veces: es el que más cosas distintas lleva. El escaneado, pocas: es el más lento
    let mut buenos = vec![corpus("quijote.pdf"), corpus("quijote-protegido.pdf"), corpus("quijote-escaneado.pdf")];
    buenos.extend(vec![variado(); 9]);
    match convierte(&buenos[3], Modo::Texto) {
        Estado::Convertido { detalles: d, .. } => assert!(d.paginas == 6 && d.capitulos >= 3 && d.imagenes >= 3, "{d:?}"),
        otro => panic!("el PDF inventado no se convierte: {otro:?}"),
    }

    // Una página rota sale en blanco, sin perder las siguientes, y las páginas que dice tener de más no cuentan
    let mut d = Document::load_mem(&buenos[3]).unwrap();
    let paginas = d.get_pages();
    let arbol = d.get_dictionary(paginas[&1]).unwrap().get(b"Parent").and_then(Object::as_reference).unwrap();
    d.objects.insert(paginas[&3], Object::Null);
    d.get_dictionary_mut(arbol).unwrap().set("Count", 900_000);
    let mut roto = Vec::new();
    d.save_to(&mut roto).unwrap();
    for modo in [Modo::Texto, Modo::Paginas] {
        let t = Instant::now();
        match convierte(&roto, modo) {
            Estado::Convertido { detalles, .. } => assert_eq!(detalles.paginas, 6, "{modo:?}"),
            otro => panic!("con una página rota, {modo:?}: {otro:?}"),
        }
        assert!(t.elapsed() < TOPE, "{modo:?}: {:?}", t.elapsed());
    }

    let (cuantos, semilla) = (numero("DEFORMADOS").unwrap_or(120), numero("SEMILLA").unwrap_or(1));
    let casos = numero("CASO").map_or(0..cuantos, |c| c..c + 1);
    let cuantos = casos.end - casos.start;
    let (mut hechos, mut fallos, mut lento) = (0, Vec::new(), (Duration::ZERO, 0));
    for caso in casos {
        let mut azar = Azar((semilla << 32 | caso).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let bueno = &buenos[azar.hasta(buenos.len())];
        let Some(malo) = (if azar.hasta(4) == 0 { Some(bytes(bueno, &mut azar)) } else { objetos(bueno, &mut azar) }) else { continue };
        let modo = [Modo::Automatico, Modo::Texto, Modo::Texto, Modo::Paginas][azar.hasta(4)];
        let t = Instant::now();
        let r = catch_unwind(AssertUnwindSafe(|| convierte(&malo, modo)));
        let tarda = t.elapsed();
        lento = lento.max((tarda, caso));
        match r {
            Err(_) => fallos.push(format!("caso {caso}: cierre inesperado")),
            Ok(_) if tarda > TOPE => fallos.push(format!("caso {caso}: {tarda:?}")),
            // Lo que no puede salir de un PDF, por roto que esté: es un fallo de la app
            Ok(Estado::Fallo(e @ (Error::Rechazado | Error::Escritura(_) | Error::SinPdfium))) => fallos.push(format!("caso {caso}: {e}")),
            Ok(Estado::Convertido { destino, .. }) => {
                hechos += 1;
                if let Some(c) = &epubs {
                    std::fs::copy(&destino, c.join(format!("{semilla}-{caso}.epub"))).unwrap();
                }
            }
            Ok(_) => {}
        }
        assert!(!ruta.with_extension("epub.part").exists(), "caso {caso}: queda el .part");
    }
    println!("semilla {semilla}: {cuantos} deformados, {hechos} convertidos de todas formas, {} fallos, el más lento {:.1?} (caso {})", fallos.len(), lento.0, lento.1);
    if cuantos == 1 {
        println!("el PDF está en {}", ruta.display());
    } else {
        let _ = std::fs::remove_dir_all(&carpeta);
        // Si todos dieran error al abrirse, la prueba no llegaría a ningún sitio
        assert!(hechos > cuantos / 3, "solo se convierten {hechos} de {cuantos}");
    }
    assert!(fallos.is_empty(), "semilla {semilla}: {fallos:#?}");
}

/// Un libro de seis páginas con lo que no hay en el corpus: imágenes de varias clases, dibujos, una tabla, notas al pie,
/// texto girado, letras sueltas, una fuente Type 3, páginas giradas, marcadores con niveles, un adjunto y una firma.
fn variado() -> Vec<u8> {
    let mut d = Document::with_version("1.6");
    let paginas = d.new_object_id();
    let n = |v: &[i64]| v.iter().map(|x| Object::from(*x)).collect::<Vec<_>>();

    let mut fuentes = Dictionary::new();
    for (i, nombre) in ["Times-Roman", "Times-Bold", "Times-Italic", "Symbol"].iter().enumerate() {
        fuentes.set(format!("F{}", i + 1), d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => *nombre, "Encoding" => "WinAnsiEncoding" }));
    }
    let unicode = d.add_object(Stream::new(dictionary! {}, b"1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfrange <41> <5A> <0041> endbfrange 1 beginbfchar <61> <00660069> endbfchar".to_vec()));
    let letra = d.add_object(Stream::new(dictionary! {}, b"600 0 0 0 500 700 d1 0 0 500 700 re f".to_vec()));
    fuentes.set("F5", d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type3", "FontBBox" => n(&[0, 0, 600, 700]), "FontMatrix" => vec![Object::Real(0.001), 0.into(), 0.into(), Object::Real(0.001), 0.into(), 0.into()], "FirstChar" => 65, "LastChar" => 65, "Widths" => n(&[600]), "CharProcs" => dictionary! { "a" => letra }, "Encoding" => dictionary! { "Differences" => vec![65.into(), "a".into()] }, "ToUnicode" => unicode }));
    let fuentes = d.add_object(fuentes);

    // Foto (muchos colores), dibujo con paleta, máscara de un bit y gris con transparencia
    let foto: Vec<u8> = (0..60 * 60 * 3u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let imagen = |ancho: i64, alto: i64, color: Object, bits: i64| dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => ancho, "Height" => alto, "ColorSpace" => color, "BitsPerComponent" => bits };
    let foto = d.add_object(Stream::new(imagen(60, 60, "DeviceRGB".into(), 8), foto));
    let paleta = vec!["Indexed".into(), "DeviceRGB".into(), 3.into(), Object::string_literal(vec![0, 0, 0, 255, 0, 0, 0, 255, 0, 255, 255, 255])];
    let dibujo = d.add_object(Stream::new(imagen(32, 32, paleta.into(), 2), vec![0b0001_1011; 32 * 8]));
    let sombra = d.add_object(Stream::new(imagen(40, 40, "DeviceGray".into(), 8), (0..1600).map(|i| (i % 256) as u8).collect()));
    let mut gris = imagen(40, 40, "DeviceGray".into(), 8);
    gris.set("SMask", sombra);
    let gris = d.add_object(Stream::new(gris, vec![90; 1600]));
    let mascara = d.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 64, "Height" => 64, "ImageMask" => true, "BitsPerComponent" => 1, "Decode" => n(&[1, 0]) }, vec![0xAA; 64 * 8]));
    let forma = d.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => n(&[0, 0, 300, 60]), "Matrix" => n(&[1, 0, 0, 1, 10, 5]), "Resources" => dictionary! { "Font" => fuentes, "XObject" => dictionary! { "I2" => dibujo } } }, b"q BT /F1 11 Tf 5 5 Td (Texto dentro de una forma, que tambien es del libro.) Tj ET 50 0 0 50 240 5 cm /I2 Do Q".to_vec()));
    let recursos = d.add_object(dictionary! { "Font" => fuentes, "XObject" => dictionary! { "I1" => foto, "I2" => dibujo, "I3" => gris, "I4" => mascara, "X1" => forma } });

    let prosa = |y: i32, veces: usize| -> String {
        let lineas = ["En un lugar inventado vivia una persona que leia libros sin parar, y", "de tanto leer se le hizo de noche muchas veces, sin acordarse de cenar ni de dor-", "mir, hasta que un dia los libros se acabaron y tuvo que escribir los suyos."];
        (0..veces).map(|i| format!("BT /F1 11 Tf {} {} Td ({}) Tj ET\n", if i % 3 == 0 { 62 } else { 50 }, y - 15 * i as i32, lineas[i % 3])).collect()
    };
    let titulo = |t: &str| format!("BT /F2 20 Tf 50 520 Td ({t}) Tj ET\n");
    let pie = |p: usize| format!("BT /F1 9 Tf 205 25 Td ({p}) Tj ET BT /F3 9 Tf 50 570 Td (El libro inventado) Tj ET\n");
    let sueltas: String = (0..40).map(|i| format!("BT /F1 10 Tf 0 1 -1 0 {} {} Tm (a{}) Tj ET\n", 60 + 25 * (i % 13), 300 + 40 * (i / 13), i % 10)).collect();
    let tabla: String = (0..5).map(|i| format!("50 {y} m 350 {y} l S BT /F1 10 Tf 55 {t} Td (Fila {i}) Tj 120 0 Td (12,5) Tj 90 0 Td (300) Tj ET\n", y = 300 - 20 * i, t = 305 - 20 * i)).collect();
    let contenidos = [
        format!("q 380 0 0 300 20 150 cm /I1 Do Q {}", titulo("El libro inventado")),
        format!("{}{}BT /F1 11 Tf 50 300 Td (Una frase con nota) Tj 0 6 Td /F1 6 Tf (1) Tj 0 -6 Td /F3 11 Tf ( y con cursiva.) Tj ET\n50 80 m 150 80 l S BT /F1 5 Tf 50 72 Td (1) Tj /F1 8 Tf 4 -4 Td (La nota al pie, que explica la frase de arriba.) Tj ET {}", titulo("Capitulo 1"), prosa(490, 9), pie(2)),
        format!("{}{}q 120 0 0 120 50 200 cm /I2 Do Q q 100 0 0 100 200 200 cm /I3 Do Q q 1 0 0 rg 80 0 0 80 310 200 cm /I4 Do Q /X1 Do {}", titulo("Capitulo 2"), prosa(490, 12), pie(3)),
        format!("{}{}{tabla}0.8 g 60 60 200 100 re f 0 0 1 RG 2 w 70 70 m 120 150 180 150 240 70 c S 0 g {}", titulo("Capitulo 3"), prosa(490, 6), pie(4)),
        format!("{sueltas}q 0.5 0 0 0.5 20 20 cm BT /F5 24 Tf 3 Tr 60 200 Td (AAA) Tj ET Q {}", pie(5)),
        format!("{}q 40 0 0 40 300 300 cm BI /W 8 /H 8 /CS /G /BPC 8 ID {} EI Q {}", prosa(520, 14), "x".repeat(64), pie(6)),
    ];
    let hojas: Vec<ObjectId> = contenidos
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let c = d.add_object(Stream::new(dictionary! {}, c.into_bytes()));
            d.add_object(dictionary! { "Type" => "Page", "Parent" => paginas, "Rotate" => if i == 5 { 90 } else { 0 }, "MediaBox" => n(&[0, 0, 420, 595]), "CropBox" => n(&[0, 0, 420, 595]), "Contents" => vec![c.into()], "Resources" => recursos })
        })
        .collect();
    d.objects.insert(paginas, dictionary! { "Type" => "Pages", "Kids" => hojas.iter().map(|h| (*h).into()).collect::<Vec<Object>>(), "Count" => 6 }.into());

    // Marcadores: tres capítulos, uno con un hijo que va por una acción y no por un destino
    let indice = d.new_object_id();
    let m: Vec<ObjectId> = (0..4).map(|_| d.new_object_id()).collect();
    let destino = |h: ObjectId| Object::Array(vec![h.into(), "XYZ".into(), Object::Null, 540.into(), Object::Null]);
    d.objects.insert(m[0], dictionary! { "Title" => Object::string_literal("Capitulo 1"), "Parent" => indice, "Next" => m[1], "Dest" => destino(hojas[1]) }.into());
    d.objects.insert(m[1], dictionary! { "Title" => Object::string_literal("Capitulo 2"), "Parent" => indice, "Prev" => m[0], "Next" => m[2], "First" => m[3], "Last" => m[3], "Count" => 1, "Dest" => destino(hojas[2]) }.into());
    d.objects.insert(m[2], dictionary! { "Title" => Object::string_literal(b"\xFE\xFF\0C\0a\0p\0\xED\0t\0u\0l\0o\0 \x003".to_vec()), "Parent" => indice, "Prev" => m[1], "Dest" => destino(hojas[3]) }.into());
    d.objects.insert(m[3], dictionary! { "Title" => Object::string_literal("Un apartado"), "Parent" => m[1], "A" => dictionary! { "S" => "GoTo", "D" => destino(hojas[2]) } }.into());
    d.objects.insert(indice, dictionary! { "Type" => "Outlines", "First" => m[0], "Last" => m[2], "Count" => 4 }.into());

    let dentro = d.add_object(Stream::new(dictionary! { "Type" => "EmbeddedFile" }, b"un adjunto".to_vec()));
    let adjunto = d.add_object(dictionary! { "Type" => "Filespec", "F" => Object::string_literal("adjunto.txt"), "EF" => dictionary! { "F" => dentro } });
    let firma = d.add_object(dictionary! { "Type" => "Sig", "Filter" => "Adobe.PPKLite", "SubFilter" => "adbe.pkcs7.detached", "ByteRange" => n(&[0, 10, 20, 10]), "Contents" => Object::string_literal(vec![0; 16]) });
    let campo = d.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Sig", "T" => Object::string_literal("firma"), "V" => firma, "Rect" => n(&[0, 0, 0, 0]), "P" => hojas[0] });
    let raiz = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => paginas, "Outlines" => indice, "AcroForm" => dictionary! { "Fields" => vec![campo.into()], "SigFlags" => 3 }, "Names" => dictionary! { "EmbeddedFiles" => dictionary! { "Names" => vec![Object::string_literal("adjunto.txt"), adjunto.into()] } } });
    let datos = d.add_object(dictionary! { "Title" => Object::string_literal("El libro inventado"), "Author" => Object::string_literal("Nadie & <nadie>") });
    d.trailer.set("Root", raiz);
    d.trailer.set("Info", datos);
    let mut v = Vec::new();
    d.save_to(&mut v).unwrap();
    v
}

struct Azar(u64);

impl Azar {
    fn hasta(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }

    fn uno<T: Clone>(&mut self, v: &[T]) -> Option<T> {
        (!v.is_empty()).then(|| v[self.hasta(v.len())].clone())
    }
}

/// Cambia, quita o repite trozos del archivo.
fn bytes(pdf: &[u8], azar: &mut Azar) -> Vec<u8> {
    let mut v = pdf.to_vec();
    for _ in 0..1 + azar.hasta(8) {
        if v.is_empty() {
            break;
        }
        let i = azar.hasta(v.len());
        let largo = azar.hasta(64).min(v.len() - i);
        match azar.hasta(5) {
            0 => v[i] = azar.hasta(256) as u8,
            1 => v[i] ^= 1 << azar.hasta(8),
            2 => drop(v.drain(i..i + largo)),
            3 => {
                let trozo = v[i..i + largo].to_vec();
                v.splice(i..i, trozo);
            }
            _ => v.truncate(i.max(v.len() / 2)),
        }
    }
    v
}

/// Cambia valores dentro del documento, que sigue siendo un PDF bien escrito: llega mucho más adentro que cambiar bytes.
fn objetos(pdf: &[u8], azar: &mut Azar) -> Option<Vec<u8>> {
    let mut d = Document::load_mem(pdf).ok()?;
    let ids: Vec<ObjectId> = d.objects.keys().copied().collect();
    for _ in 0..1 + azar.hasta(6) {
        let id = azar.uno(&ids)?;
        let otro = azar.uno(&ids)?;
        match d.objects.get_mut(&id)? {
            Object::Stream(s) => {
                if azar.hasta(4) == 0 {
                    en_diccionario(&mut s.dict, otro, azar);
                } else if let Ok(c) = s.decompressed_content() {
                    let c = if azar.hasta(3) == 0 { bytes(&c, azar) } else { ordenes(&c, azar) };
                    s.dict.remove(b"Filter");
                    s.dict.remove(b"DecodeParms");
                    s.set_content(c);
                }
            }
            o => en_objeto(o, otro, azar),
        }
    }
    let mut v = Vec::new();
    d.save_to(&mut v).ok()?;
    Some(v)
}

fn en_diccionario(d: &mut Dictionary, otro: ObjectId, azar: &mut Azar) {
    let claves: Vec<Vec<u8>> = d.iter().map(|(k, _)| k.clone()).collect();
    let Some(clave) = azar.uno(&claves) else { return };
    if azar.hasta(5) == 0 {
        d.remove(&clave);
    } else if let Ok(o) = d.get_mut(&clave) {
        en_objeto(o, otro, azar);
    }
}

fn en_objeto(o: &mut Object, otro: ObjectId, azar: &mut Azar) {
    match o {
        Object::Dictionary(d) if azar.hasta(8) > 0 => en_diccionario(d, otro, azar),
        Object::Array(v) if !v.is_empty() && azar.hasta(8) > 0 => {
            let i = azar.hasta(v.len());
            match azar.hasta(6) {
                0 => drop(v.remove(i)),
                1 => v.insert(i, v[i].clone()),
                _ => en_objeto(&mut v[i], otro, azar),
            }
        }
        _ => *o = raro(otro, azar),
    }
}

fn raro(otro: ObjectId, azar: &mut Azar) -> Object {
    match azar.hasta(16) {
        0 => Object::Null,
        1 => Object::Boolean(true),
        2 => 0.into(),
        3 => (-1).into(),
        4 => i64::MAX.into(),
        5 => i64::MIN.into(),
        6 => Object::Real(1e30),
        7 => Object::Real(-0.000001),
        8 => Object::Name(b"Identity-H".to_vec()),
        9 => Object::Name(vec![0xFF, 0, b'/']),
        10 => Object::string_literal(vec![0xFE, 0xFF, 0xD8]),
        11 => Object::string_literal(""),
        12 => Object::Array(vec![]),
        13 => Object::Array(vec![Object::Reference(otro); 3]),
        14 => Object::Dictionary(Dictionary::new()),
        _ => Object::Reference(otro),
    }
}

/// Cambia, quita o repite palabras: en las órdenes de dibujo, los números y las propias órdenes.
fn ordenes(c: &[u8], azar: &mut Azar) -> Vec<u8> {
    let mut v: Vec<Vec<u8>> = c.split(|b| *b == b' ' || *b == b'\n').map(<[u8]>::to_vec).collect();
    for _ in 0..1 + azar.hasta(6) {
        let i = azar.hasta(v.len());
        match azar.hasta(4) {
            0 if v.len() > 1 => drop(v.remove(i)),
            1 => v.insert(i, v[i].clone()),
            2 => {
                let k = azar.hasta(v.len());
                v.swap(i, k);
            }
            _ => v[i] = azar.uno(&["0", "-1", "99999999999999999999", "-1e30", ".", "q", "Q", "BT", "ET", "BDC", "EMC", "Do", "Tj", "TJ", "()", "<F", "[", "]", "<<", "cm", "Tf", "W"]).unwrap_or("0").into(),
        }
    }
    v.join(&b' ')
}
