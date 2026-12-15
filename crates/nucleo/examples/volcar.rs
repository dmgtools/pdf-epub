//! Herramienta de desarrollo: vuelca las líneas de unas páginas con su tamaño, estilo y posición.
//! Uso: cargo run --release -p nucleo --example volcar -- <archivo.pdf> <desde> <hasta>
//! Con `OCR=1`, las páginas escaneadas pasan por el OCR.

use nucleo::pdf;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let desde: usize = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1);
    let hasta: usize = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(desde + 2);
    let pdfium = pdf::cargar_pdfium(None).expect("PDFium");
    let op = pdf::OpcionesImagen { incluir: true, lado_max: 64, calidad_jpeg: 50, portada: false };
    let ocr = std::env::var_os("OCR").map(|_| {
        std::sync::Mutex::new(nucleo::ocr::Ocr::cargar(&nucleo::ocr::carpeta(None).expect("carpeta ocr/"), 8).expect("OCR"))
    });
    let leer_ocr = |img: &image::RgbImage| ocr.as_ref().expect("OCR").lock().unwrap().leer(img);
    let lector = ocr.is_some().then_some(pdf::LectorOcr { leer: &leer_ocr, hilos: 1, todas: false });
    let doc = pdf::leer(&pdfium, &pdf::Fuente::abrir(Path::new(&a[1])).expect("abrir"), op, |_, _, _| {}, &|| false, lector).expect("leer");
    println!("título {:?} · autor {:?} · {} marcadores", doc.titulo, doc.autor, doc.marcadores.len());
    if std::env::var_os("MARCADORES").is_some() {
        for m in &doc.marcadores {
            println!("  marcador n{} pág. {} | {}", m.nivel, m.pagina + 1, m.titulo);
        }
    }
    for p in doc.paginas.iter().filter(|p| p.numero >= desde && p.numero <= hasta) {
        println!("--- página {} ({:.0}×{:.0}) ---", p.numero, p.ancho, p.alto);
        for i in &p.imagenes {
            println!("   [imagen y={:.0} {:.0}×{:.0}]", i.y, i.ancho, i.alto);
        }
        for l in &p.lineas {
            let estilo: String = l.tramos.iter().map(|t| match (t.negrita, t.cursiva) {
                (true, true) => 'X', (true, false) => 'N', (false, true) => 'C', _ => '.' }).collect();
            println!("{:6.1} x{:5.1}-{:5.1} t{:4.1} {:4} | {}", l.y, l.x0, l.x1, l.tam, estilo, l.texto());
        }
    }
}
