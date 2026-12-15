//! EPUB de maquetación fija: cada página del PDF es una imagen (cómics, álbumes ilustrados, escaneados sin OCR).

use crate::Error;
use crate::epub::{fecha_utc, tipo, xml};
use crate::idioma::textos;
use crate::libro::Imagen;
use crate::pdf::Marcador;
use crate::Idioma;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LibroFijo {
    pub titulo: String,
    pub autor: Option<String>,
    pub idioma: Idioma,
    pub identificador: String,
    pub paginas: Vec<Imagen>,
    pub marcadores: Vec<Marcador>,
}

impl LibroFijo {
    /// Como [`crate::libro::Libro::comprobar`]: páginas repetidas o marcadores que apuntan fuera.
    pub fn comprobar(&self) -> bool {
        let mut ids = std::collections::HashSet::new();
        self.paginas.iter().all(|p| ids.insert(p.id)) && self.marcadores.iter().all(|m| m.pagina < self.paginas.len())
    }
}

fn nombre_pagina(i: usize) -> String {
    format!("p{:04}.xhtml", i + 1)
}

pub fn escribir(libro: &LibroFijo, destino: &std::path::Path) -> Result<(), Error> {
    let archivo = std::fs::File::create(destino).map_err(|e| Error::Escritura(e.to_string()))?;
    let mut z = ZipWriter::new(std::io::BufWriter::new(archivo));
    let guardado = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let comprimido = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let tx = textos(libro.idioma);
    let lang = libro.idioma.codigo();
    let poner = |z: &mut ZipWriter<_>, nombre: &str, datos: &[u8], op: SimpleFileOptions| -> Result<(), Error> {
        z.start_file(nombre, op).map_err(|e| Error::Escritura(e.to_string()))?;
        z.write_all(datos).map_err(|e| Error::Escritura(e.to_string()))
    };

    poner(&mut z, "mimetype", b"application/epub+zip", guardado)?;
    poner(
        &mut z,
        "META-INF/container.xml",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" \
          xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile \
          full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>",
        comprimido,
    )?;

    let mut manifiesto = String::new();
    let mut lomo = String::new();
    for (i, p) in libro.paginas.iter().enumerate() {
        let img = format!("img/p{:04}.{}", i + 1, p.extension);
        poner(&mut z, &format!("OEBPS/{img}"), &p.datos, guardado)?;
        let portada = if i == 0 { " properties=\"cover-image\"" } else { "" };
        manifiesto.push_str(&format!("<item id=\"img{}\" href=\"{img}\" media-type=\"{}\"{portada}/>\n", i + 1, tipo(p.extension)));
        let texto_alt = if i == 0 { tx.portada.to_string() } else { format!("{} {}", tx.pagina, i + 1) };
        // La página se dibuja con un SVG que ocupa el 100 % de la pantalla (lo mismo que hace Calibre con los cómics), y
        // no con medidas fijas en píxeles. Los lectores de maquetación fija toman el tamaño de la etiqueta `viewport`;
        // los que no la entienden (el visor de Calibre, entre otros) ajustan la imagen a la ventana. Con una altura
        // fija de 1600 px, el visor de Calibre partía cada página en dos: la imagen y otra en blanco.
        let x = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" \
             xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" lang=\"{lang}\">\n<head>\n<meta charset=\"UTF-8\"/>\n\
             <meta name=\"viewport\" content=\"width={w}, height={h}\"/>\n<title>{t}</title>\n\
             <style>html,body{{margin:0;padding:0;width:100%;height:100%;overflow:hidden;}}\
             span{{position:absolute;}}svg{{display:block;width:100%;height:100%;}}</style>\n\
             </head>\n<body>\n<span epub:type=\"pagebreak\" role=\"doc-pagebreak\" id=\"pag{n}\" aria-label=\"{n}\"></span>\
             <svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" version=\"1.1\" \
             width=\"100%\" height=\"100%\" viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"xMidYMid meet\" role=\"img\" \
             aria-label=\"{t}\"><image width=\"{w}\" height=\"{h}\" xlink:href=\"{img}\"/></svg>\n</body>\n</html>\n",
            w = p.ancho,
            h = p.alto,
            t = xml(&texto_alt),
            n = i + 1
        );
        let nombre = nombre_pagina(i);
        poner(&mut z, &format!("OEBPS/{nombre}"), x.as_bytes(), comprimido)?;
        manifiesto.push_str(&format!(
            "<item id=\"p{}\" href=\"{nombre}\" media-type=\"application/xhtml+xml\" properties=\"svg\"/>\n",
            i + 1
        ));
        lomo.push_str(&format!("<itemref idref=\"p{}\"/>\n", i + 1));
    }

    // Índice: los marcadores del PDF (solo el primer nivel y el segundo), o el título si no hay
    let total = libro.paginas.len().max(1);
    let mut entradas: Vec<(String, usize)> = libro
        .marcadores
        .iter()
        .filter(|m| m.nivel == 0 && m.pagina < total)
        .map(|m| (m.titulo.clone(), m.pagina))
        .collect();
    entradas.sort_by_key(|e| e.1);
    if entradas.is_empty() {
        entradas.push((libro.titulo.clone(), 0));
    }
    let mut nav = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" \
         xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang}\" lang=\"{lang}\">\n<head>\n<meta charset=\"UTF-8\"/>\n\
         <title>{i}</title>\n</head>\n<body>\n<nav epub:type=\"toc\" role=\"doc-toc\" id=\"toc\">\n<h1>{i}</h1>\n<ol>\n",
        i = xml(tx.indice)
    );
    let mut ncx_puntos = String::new();
    // Varias entradas en la misma página comparten playOrder (lo exige el NCX)
    let mut orden = 0;
    let mut pagina_previa = usize::MAX;
    for (k, (t, p)) in entradas.iter().enumerate() {
        nav.push_str(&format!("<li><a href=\"{}\">{}</a></li>\n", nombre_pagina(*p), xml(t)));
        if *p != pagina_previa {
            orden += 1;
            pagina_previa = *p;
        }
        ncx_puntos.push_str(&format!(
            "<navPoint id=\"np{}\" playOrder=\"{orden}\"><navLabel><text>{}</text></navLabel><content src=\"{}\"/></navPoint>\n",
            k + 1,
            xml(t),
            nombre_pagina(*p)
        ));
    }
    nav.push_str(&format!(
        "</ol>\n</nav>\n<nav epub:type=\"landmarks\" id=\"landmarks\" hidden=\"\">\n<h2>{}</h2>\n<ol>\n\
         <li><a epub:type=\"cover\" href=\"{}\">{}</a></li>\n</ol>\n</nav>\n\
         <nav epub:type=\"page-list\" id=\"page-list\" hidden=\"\">\n<h2>{}</h2>\n<ol>\n",
        xml(tx.puntos_referencia),
        nombre_pagina(0),
        xml(tx.portada),
        xml(tx.lista_paginas)
    ));
    for i in 0..libro.paginas.len() {
        nav.push_str(&format!("<li><a href=\"{}#pag{n}\">{n}</a></li>\n", nombre_pagina(i), n = i + 1));
    }
    nav.push_str("</ol>\n</nav>\n</body>\n</html>\n");
    poner(&mut z, "OEBPS/nav.xhtml", nav.as_bytes(), comprimido)?;

    let ncx = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\" \
         xml:lang=\"{lang}\">\n<head><meta name=\"dtb:uid\" content=\"{}\"/></head>\n<docTitle><text>{}</text></docTitle>\n\
         <navMap>\n{ncx_puntos}</navMap>\n</ncx>\n",
        xml(&libro.identificador),
        xml(&libro.titulo)
    );
    poner(&mut z, "OEBPS/toc.ncx", ncx.as_bytes(), comprimido)?;

    let autor = libro.autor.as_ref().map(|a| format!("<dc:creator>{}</dc:creator>\n", xml(a))).unwrap_or_default();
    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" \
         unique-identifier=\"bookid\" xml:lang=\"{lang}\" prefix=\"rendition: http://www.idpf.org/vocab/rendition/# schema: http://schema.org/\">\n\
         <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
         <dc:identifier id=\"bookid\">{}</dc:identifier>\n<dc:title>{}</dc:title>\n{autor}<dc:language>{lang}</dc:language>\n\
         <meta property=\"dcterms:modified\">{}</meta>\n<meta name=\"cover\" content=\"img1\"/>\n\
         <meta property=\"rendition:layout\">pre-paginated</meta>\n<meta property=\"rendition:spread\">auto</meta>\n\
         <meta property=\"schema:accessMode\">visual</meta>\n<meta property=\"schema:accessModeSufficient\">visual</meta>\n\
         <meta property=\"schema:accessibilityFeature\">printPageNumbers</meta>\n\
         <meta property=\"schema:accessibilityHazard\">none</meta>\n\
         <meta property=\"pageBreakSource\">{}</meta>\n\
         <meta property=\"schema:accessibilitySummary\">Converted from PDF by pdf-epub: each page is an image \
         (fixed layout).</meta>\n</metadata>\n\
         <manifest>\n<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n\
         <item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>\n{manifiesto}</manifest>\n\
         <spine toc=\"ncx\">\n{lomo}</spine>\n</package>\n",
        xml(&libro.identificador),
        xml(&libro.titulo),
        fecha_utc(),
        xml(&libro.titulo)
    );
    poner(&mut z, "OEBPS/content.opf", opf.as_bytes(), comprimido)?;
    let escritor = z.finish().map_err(|e| Error::Escritura(e.to_string()))?;
    escritor
        .into_inner()
        .map_err(|e| Error::Escritura(e.to_string()))?
        .sync_all()
        .map_err(|e| Error::Escritura(e.to_string()))
}
