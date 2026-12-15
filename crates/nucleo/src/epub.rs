//! Escritura del EPUB 3 (con `toc.ncx` para lectores antiguos y Kindle).

use crate::Error;
use crate::idioma::textos;
use crate::libro::{Bloque, EnLinea, Libro};
use std::collections::HashMap;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Estilo del texto del libro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estilo {
    /// Justificado y con sangría, como un libro impreso.
    Clasico,
    /// Párrafos separados por un espacio, sin sangría.
    Moderno,
}

/// Texto escapado para XML, sin los caracteres de control que XML no admite.
pub fn xml(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\u{0}'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}' => {}
            c => s.push(c),
        }
    }
    s
}

fn css(estilo: Estilo) -> String {
    let parrafos = match estilo {
        Estilo::Clasico => "p{margin:0;text-indent:1.5em;text-align:justify;}\n\
             h1+p,h2+p,h3+p,hr+p,figure+p,p.primero{text-indent:0;}",
        Estilo::Moderno => "p{margin:0 0 .8em;text-indent:0;text-align:left;}",
    };
    format!(
        "@charset \"utf-8\";\n\
         @namespace epub \"http://www.idpf.org/2007/ops\";\n\
         body{{margin:0 4%;line-height:1.45;hyphens:auto;-webkit-hyphens:auto;widows:2;orphans:2;}}\n\
         {parrafos}\n\
         p.centrado{{text-align:center;text-indent:0;}}\n\
         h1,h2,h3{{line-height:1.25;text-align:center;hyphens:none;-webkit-hyphens:none;page-break-after:avoid;break-after:avoid;}}\n\
         h1{{font-size:1.5em;margin:2.5em 0 1.5em;}}\n\
         h2{{font-size:1.25em;margin:2em 0 1em;}}\n\
         h3{{font-size:1.1em;margin:1.5em 0 .8em;}}\n\
         hr.escena{{border:0;text-align:center;margin:1.2em 0;}}\n\
         hr.escena::after{{content:\"* * *\";}}\n\
         figure{{margin:1em 0;text-align:center;page-break-inside:avoid;break-inside:avoid;}}\n\
         figure img{{max-width:100%;max-height:95vh;}}\n\
         body.portada{{margin:0;padding:0;text-align:center;}}\n\
         body.portada img{{max-width:100%;max-height:100vh;}}\n\
         nav ol{{list-style:none;padding-left:1em;}}\n\
         a[epub|type~=\"noteref\"]{{text-decoration:none;}}\n\
         sup{{font-size:.7em;line-height:0;vertical-align:super;}}\n\
         a.llamada{{text-decoration:none;}}\n\
         .nota{{font-size:.9em;margin:.6em 0;}}\n\
         .nota p{{text-indent:0;text-align:left;}}\n\
         section.indice-impreso p{{text-indent:0;text-align:left;margin:.35em 0;hyphens:none;-webkit-hyphens:none;}}\n\
         section.indice-impreso p.n1{{margin-top:.7em;}}\n\
         section.indice-impreso p.n2{{margin-left:1.5em;}}\n\
         section.indice-impreso p.n3{{margin-left:3em;}}\n\
         section.indice-impreso p.desc{{font-style:italic;font-size:.9em;margin:0 0 .6em 1.5em;}}\n\
         section.indice-impreso a{{text-decoration:none;color:inherit;}}\n"
    )
}

fn cabecera_xhtml(idioma: &str, titulo: &str, clase: Option<&str>) -> String {
    let clase = clase.map(|c| format!(" class=\"{c}\"")).unwrap_or_default();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" \
         xml:lang=\"{idioma}\" lang=\"{idioma}\">\n<head>\n<meta charset=\"UTF-8\"/>\n<title>{}</title>\n\
         <link rel=\"stylesheet\" type=\"text/css\" href=\"estilo.css\"/>\n</head>\n<body{clase}>\n",
        xml(titulo)
    )
}

fn en_linea(contenido: &[EnLinea], notas: &[crate::libro::Nota], llamadas: &mut Vec<usize>, s: &mut String) {
    for e in contenido {
        match e {
            EnLinea::Texto { texto, cursiva, negrita } => {
                let t = xml(texto);
                match (cursiva, negrita) {
                    (true, true) => s.push_str(&format!("<b><i>{t}</i></b>")),
                    (true, false) => s.push_str(&format!("<i>{t}</i>")),
                    (false, true) => s.push_str(&format!("<b>{t}</b>")),
                    (false, false) => s.push_str(&t),
                }
            }
            EnLinea::Pagina(n) => marca(*n, s),
            EnLinea::Nota(id) => {
                let Some(nota) = notas.get(*id) else { continue };
                // Solo la primera llamada lleva el id al que vuelve la nota
                let id_llamada = if llamadas.contains(id) {
                    String::new()
                } else {
                    llamadas.push(*id);
                    format!(" id=\"r{id}\"")
                };
                s.push_str(&format!(
                    "<a epub:type=\"noteref\" role=\"doc-noteref\"{id_llamada} href=\"#n{id}\"><sup>{}</sup></a>",
                    xml(&nota.marca)
                ));
            }
        }
    }
}

fn marca(n: usize, s: &mut String) {
    s.push_str(&format!("<span epub:type=\"pagebreak\" role=\"doc-pagebreak\" id=\"pag{n}\" aria-label=\"{n}\"></span>"));
}

/// Destino de un enlace del índice impreso: (texto normalizado, enlace, posición, página del PDF).
type Destino = (String, String, usize, Option<usize>);

/// Texto para comparar títulos: solo letras y números, en minúscula, y sin la numeración del principio
/// («1. Lo más preciado», «XII: La vuelta» → «lomáspreciado», «lavuelta»).
fn normalizar(t: &str) -> String {
    let t = t.trim();
    let num = t.chars().take_while(|c| c.is_ascii_digit() || "IVXLCDM".contains(*c)).count();
    let resto = t.chars().skip(num).collect::<String>();
    let sin_num = if num > 0 && resto.starts_with(['.', ':', '-', ')', '—', '–']) { resto.as_str() } else { t };
    let n: String = sin_num.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if n.chars().count() >= 3 { n } else { t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
}

fn nombre_capitulo(i: usize) -> String {
    format!("cap{:04}.xhtml", i + 1)
}

/// Escribe el libro en `destino` (normalmente `<nombre>.epub.part`).
/// Con `notas_emergentes`, las notas al pie se marcan como tales (`epub:type="noteref"` y `footnote`) y los lectores
/// las abren en una ventanita; si no, son enlaces normales a las notas del final de cada archivo.
pub fn escribir(libro: &Libro, destino: &std::path::Path, estilo: Estilo, notas_emergentes: bool) -> Result<(), Error> {
    let archivo = std::fs::File::create(destino).map_err(|e| Error::Escritura(e.to_string()))?;
    let mut z = ZipWriter::new(std::io::BufWriter::new(archivo));
    let guardado = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let comprimido = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let tx = textos(libro.idioma);
    let lang = libro.idioma.codigo();
    let err = |e: std::io::Error| Error::Escritura(e.to_string());
    let zerr = |e: zip::result::ZipError| Error::Escritura(e.to_string());

    let poner = |z: &mut ZipWriter<_>, nombre: &str, datos: &[u8], op: SimpleFileOptions| -> Result<(), Error> {
        z.start_file(nombre, op).map_err(zerr)?;
        z.write_all(datos).map_err(err)
    };

    // 1. mimetype (sin comprimir y el primero) y container.xml
    poner(&mut z, "mimetype", b"application/epub+zip", guardado)?;
    poner(
        &mut z,
        "META-INF/container.xml",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" \
          xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile \
          full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>",
        comprimido,
    )?;
    poner(&mut z, "OEBPS/estilo.css", css(estilo).as_bytes(), comprimido)?;

    let mut manifiesto = String::new();
    let mut lomo = String::new();

    // 2. Portada
    if let Some(p) = &libro.portada {
        poner(&mut z, &format!("OEBPS/img/portada.{}", p.extension), &p.datos, guardado)?;
        manifiesto.push_str(&format!(
            "<item id=\"img-portada\" href=\"img/portada.{}\" media-type=\"{}\" properties=\"cover-image\"/>\n",
            p.extension,
            tipo(p.extension)
        ));
        let mut s = cabecera_xhtml(lang, tx.portada, Some("portada"));
        s.push_str(&format!(
            "<section epub:type=\"cover\"><img role=\"doc-cover\" src=\"img/portada.{}\" alt=\"{}\"/></section>\n</body>\n</html>\n",
            p.extension,
            xml(&format!("{}: {}", tx.portada, libro.titulo))
        ));
        poner(&mut z, "OEBPS/portada.xhtml", s.as_bytes(), comprimido)?;
        manifiesto.push_str("<item id=\"portada\" href=\"portada.xhtml\" media-type=\"application/xhtml+xml\"/>\n");
        lomo.push_str("<itemref idref=\"portada\" linear=\"yes\"/>\n");
    }
    // El índice va en el orden de lectura, tras la portada, como en los libros comerciales
    lomo.push_str("<itemref idref=\"nav\"/>\n");

    // 3. Imágenes
    for img in &libro.imagenes {
        let nombre = format!("img/i{:04}.{}", img.id, img.extension);
        poner(&mut z, &format!("OEBPS/{nombre}"), &img.datos, guardado)?;
        manifiesto.push_str(&format!("<item id=\"i{}\" href=\"{nombre}\" media-type=\"{}\"/>\n", img.id, tipo(img.extension)));
    }
    let imagenes: HashMap<usize, &crate::libro::Imagen> =
        libro.imagenes.iter().map(|i| (i.id, i)).collect();

    // 4. Capítulos. Uno grande se parte en varios archivos (unos 100 KB cada uno): los lectores modestos
    //    van lentos con archivos enormes. `k` es el archivo actual; cada capítulo recuerda su primer archivo.
    const TAM_ARCHIVO: usize = 100_000;
    let mut paginas: Vec<(usize, usize)> = Vec::new(); // (página, archivo)
    // Dónde acaba cada ancla: (archivo, posición en el libro), para enlazar bien y en orden
    let mut anclas: HashMap<String, (usize, usize)> = HashMap::new();
    let mut inicio_capitulo: Vec<usize> = Vec::new();
    let mut primer_archivo: Vec<usize> = Vec::new();
    let mut posicion = 0usize;
    let mut k = 0usize;
    // Índices impresos: van en su propio archivo, que se escribe al final (cuando ya se sabe dónde cae cada
    // título al que enlazan). (archivo, posición, bloque)
    let mut reservados: Vec<(usize, usize, &Option<String>, &Vec<crate::libro::EntradaImpresa>)> = Vec::new();
    // Títulos escritos: (texto normalizado, enlace, posición, página del PDF), para enlazar las entradas del
    // índice impreso
    let mut titulos_escritos: Vec<Destino> = Vec::new();
    let mut pagina_actual = 0usize;
    // Cierra el archivo: notas al pie al final (los lectores las muestran emergentes desde la llamada)
    let cerrar = |z: &mut ZipWriter<_>,
                  s: &mut String,
                  llamadas: &[usize],
                  k: usize,
                  manifiesto: &mut String,
                  lomo: &mut String|
     -> Result<(), Error> {
        for id in llamadas {
            let nota = &libro.notas[*id];
            s.push_str(&format!(
                "<aside epub:type=\"footnote\" role=\"doc-footnote\" class=\"nota\" id=\"n{id}\"><p><a href=\"#r{id}\">{}</a> ",
                xml(&nota.marca)
            ));
            en_linea(&nota.contenido, &libro.notas, &mut Vec::new(), s);
            s.push_str("</p></aside>\n");
        }
        s.push_str("</section>\n</body>\n</html>\n");
        if !notas_emergentes {
            // Enlaces normales: sin epub:type, los lectores no abren la nota en una ventanita
            *s = s
                .replace("<a epub:type=\"noteref\" role=\"doc-noteref\"", "<a class=\"llamada\"")
                .replace("<aside epub:type=\"footnote\" role=\"doc-footnote\" class=\"nota\"", "<div class=\"nota\"")
                .replace("</p></aside>\n", "</p></div>\n");
        }
        let nombre = nombre_capitulo(k);
        poner(z, &format!("OEBPS/{nombre}"), s.as_bytes(), comprimido)?;
        manifiesto.push_str(&format!("<item id=\"c{}\" href=\"{nombre}\" media-type=\"application/xhtml+xml\"/>\n", k + 1));
        lomo.push_str(&format!("<itemref idref=\"c{}\"/>\n", k + 1));
        Ok(())
    };
    for cap in &libro.capitulos {
        inicio_capitulo.push(posicion);
        primer_archivo.push(k);
        let titulo = cap.titulo.clone().unwrap_or_else(|| libro.titulo.clone());
        let seccion = if cap.titulo.is_some() { "chapter" } else { "frontmatter" };
        let abrir = || format!("{}<section epub:type=\"{seccion}\">\n", cabecera_xhtml(lang, &titulo, None));
        let mut s = abrir();
        let vacio = s.len();
        let mut llamadas: Vec<usize> = Vec::new();
        for (ib, b) in cap.bloques.iter().enumerate() {
            if s.len() > TAM_ARCHIVO && ib + 1 < cap.bloques.len() && !matches!(b, Bloque::MarcaPagina(_)) {
                cerrar(&mut z, &mut s, &llamadas, k, &mut manifiesto, &mut lomo)?;
                k += 1;
                s = abrir();
                llamadas.clear();
            }
            match b {
                Bloque::Parrafo { contenido, centrado } => {
                    s.push_str(if *centrado { "<p class=\"centrado\">" } else { "<p>" });
                    en_linea(contenido, &libro.notas, &mut llamadas, &mut s);
                    s.push_str("</p>\n");
                    for e in contenido {
                        if let EnLinea::Pagina(n) = e {
                            pagina_actual = *n;
                            paginas.push((*n, k));
                            posicion += 1;
                            anclas.entry(format!("pag{n}")).or_insert((k, posicion));
                        }
                    }
                }
                Bloque::Titulo { nivel, texto, ancla } => {
                    let n = (*nivel).clamp(1, 3);
                    posicion += 1;
                    anclas.entry(ancla.clone()).or_insert((k, posicion));
                    titulos_escritos.push((normalizar(texto), format!("{}#{ancla}", nombre_capitulo(k)), posicion, Some(pagina_actual)));
                    s.push_str(&format!("<h{n} id=\"{ancla}\">{}</h{n}>\n", xml(texto)));
                }
                Bloque::Imagen { id } => {
                    if let Some(img) = imagenes.get(id) {
                        s.push_str(&format!(
                            "<figure><img src=\"img/i{:04}.{}\" alt=\"{}\"/></figure>\n",
                            img.id,
                            img.extension,
                            xml(&img.alt.clone().unwrap_or_else(|| format!("{} {}", tx.imagen_de_pagina, img.pagina)))
                        ));
                    }
                }
                Bloque::Separador => s.push_str("<hr class=\"escena\"/>\n"),
                Bloque::Indice { titulo: t, entradas } => {
                    // Salto de página antes: cierra lo que haya en el archivo actual
                    if s.len() > vacio {
                        cerrar(&mut z, &mut s, &llamadas, k, &mut manifiesto, &mut lomo)?;
                        k += 1;
                        llamadas.clear();
                    }
                    posicion += 1;
                    reservados.push((k, posicion, t, entradas));
                    manifiesto.push_str(&format!(
                        "<item id=\"c{}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>\n",
                        k + 1,
                        nombre_capitulo(k)
                    ));
                    lomo.push_str(&format!("<itemref idref=\"c{}\"/>\n", k + 1));
                    // …y después: lo que sigue va en otro archivo
                    k += 1;
                    s = abrir();
                }
                Bloque::MarcaPagina(n) => {
                    pagina_actual = *n;
                    marca(*n, &mut s);
                    s.push('\n');
                    paginas.push((*n, k));
                    posicion += 1;
                    anclas.entry(format!("pag{n}")).or_insert((k, posicion));
                }
            }
        }
        // Sin archivo vacío al final de un capítulo que ya tiene alguno (tras un índice impreso)
        if s.len() > vacio || k == *primer_archivo.last().unwrap_or(&0) {
            cerrar(&mut z, &mut s, &llamadas, k, &mut manifiesto, &mut lomo)?;
            k += 1;
        }
    }
    paginas.sort_unstable();
    paginas.dedup_by_key(|p| p.0);

    // 5. Índice (nav.xhtml) con niveles anidados, puntos de referencia y páginas del original
    // Cada entrada apunta al capítulo donde de verdad quedó su ancla; las que irían hacia atrás se quitan
    let enlace = |cap: usize, ancla: &Option<String>| -> (String, usize) {
        match ancla.as_ref().and_then(|a| anclas.get(a).map(|p| (a, p))) {
            Some((a, (c, pos))) => (format!("{}#{a}", nombre_capitulo(*c)), *pos),
            None => {
                let c = cap.min(libro.capitulos.len().saturating_sub(1));
                (nombre_capitulo(primer_archivo.get(c).copied().unwrap_or(0)), inicio_capitulo.get(c).copied().unwrap_or(0))
            }
        }
    };
    // Índices impresos, con cada entrada enlazada al título que mejor le corresponde (el más largo que coincide;
    // mejor uno de después del índice)
    let mut destinos = titulos_escritos;
    for e in &libro.indice {
        let (href, pos) = enlace(e.capitulo, &e.ancla);
        destinos.push((normalizar(&e.titulo), href, pos, None));
    }
    for (kk, pos, titulo, entradas) in &reservados {
        // Destino por el título
        let por_titulo: Vec<Option<&Destino>> = entradas
            .iter()
            .map(|e| {
                let n = normalizar(&e.texto);
                if e.descripcion || n.chars().count() < 3 {
                    return None;
                }
                destinos
                    .iter()
                    .filter(|(d, _, p, _)| *p > *pos && d.chars().count() >= 3 && (n.starts_with(d.as_str()) || d.starts_with(n.as_str())))
                    .max_by_key(|(d, _, p, pag)| (d.len().min(n.len()), std::cmp::Reverse(*p), pag.is_some()))
            })
            .collect();
        // Desfase entre la página impresa y la del PDF, según las entradas ya enlazadas (el más repetido, si
        // lo comparten al menos tres y la mitad)
        let mut desfases: HashMap<i64, usize> = HashMap::new();
        for (e, d) in entradas.iter().zip(&por_titulo) {
            if let (Some(impresa), Some((_, _, _, Some(pdf)))) = (e.pagina, d) {
                *desfases.entry(*pdf as i64 - impresa as i64).or_default() += 1;
            }
        }
        let total: usize = desfases.values().sum();
        let desfase = desfases.iter().max_by_key(|(d, n)| (**n, std::cmp::Reverse(d.abs()), std::cmp::Reverse(**d))).filter(|(_, n)| **n >= 3 && **n * 2 >= total).map(|(d, _)| *d);

        let mut s = cabecera_xhtml(lang, titulo.as_deref().unwrap_or(tx.indice), None);
        s.push_str("<section class=\"indice-impreso\">\n");
        s.push_str(&format!("<h1>{}</h1>\n", xml(titulo.as_deref().unwrap_or(tx.indice))));
        for (e, d) in entradas.iter().zip(&por_titulo) {
            let clase = format!("n{}{}", e.nivel.clamp(1, 3), if e.descripcion { " desc" } else { "" });
            // Sin título equivalente: a su página, si se sabe el desfase
            let destino = d.map(|d| d.1.clone()).or_else(|| {
                let pag = (e.pagina? as i64 + desfase?) as usize;
                let (archivo, p) = anclas.get(&format!("pag{pag}"))?;
                (*p > *pos && !e.descripcion).then(|| format!("{}#pag{pag}", nombre_capitulo(*archivo)))
            });
            match destino {
                Some(h) => s.push_str(&format!("<p class=\"{clase}\"><a href=\"{h}\">{}</a></p>\n", xml(&e.texto))),
                None => s.push_str(&format!("<p class=\"{clase}\">{}</p>\n", xml(&e.texto))),
            }
        }
        s.push_str("</section>\n</body>\n</html>\n");
        poner(&mut z, &format!("OEBPS/{}", nombre_capitulo(*kk)), s.as_bytes(), comprimido)?;
    }

    let mut nav = cabecera_xhtml(lang, tx.indice, None);
    nav.push_str(&format!("<nav epub:type=\"toc\" role=\"doc-toc\" id=\"toc\">\n<h1>{}</h1>\n", xml(tx.indice)));
    let mut ncx_puntos = String::new();
    {
        let mut abiertos: Vec<u8> = Vec::new();
        let mut orden = 0;
        let mut puntos = 0;
        let mut orden_de: HashMap<String, usize> = HashMap::new();
        let entradas: Vec<(String, u8, String)> = if libro.indice.is_empty() {
            libro
                .capitulos
                .iter()
                .enumerate()
                .filter_map(|(i, c)| c.titulo.clone().map(|t| (t, 1, nombre_capitulo(primer_archivo[i]))))
                .collect()
        } else {
            let mut ultima = 0usize;
            let mut nivel_previo = 0u8;
            let mut v = Vec::new();
            for e in &libro.indice {
                let (href, pos) = enlace(e.capitulo, &e.ancla);
                if pos < ultima {
                    continue;
                }
                ultima = pos;
                let nivel = e.nivel.clamp(1, nivel_previo + 1);
                nivel_previo = nivel;
                v.push((e.titulo.clone(), nivel, href));
            }
            v
        };
        let entradas = if entradas.is_empty() {
            vec![(libro.titulo.clone(), 1, nombre_capitulo(0))]
        } else {
            entradas
        };
        // `abiertos`: niveles de los <li> que siguen abiertos (los niveles nunca saltan: 1, 2, 3…)
        nav.push_str("<ol>\n");
        let mut ncx_abiertos: Vec<u8> = Vec::new();
        for (titulo, nivel, href) in &entradas {
            let nivel = *nivel;
            match abiertos.last() {
                None => {}
                Some(&ultimo) if nivel > ultimo => nav.push_str("\n<ol>\n"),
                Some(_) => {
                    while abiertos.last().is_some_and(|n| *n > nivel) {
                        abiertos.pop();
                        nav.push_str("</li>\n</ol>\n");
                    }
                    abiertos.pop();
                    nav.push_str("</li>\n");
                }
            }
            nav.push_str(&format!("<li><a href=\"{href}\">{}</a>", xml(titulo)));
            abiertos.push(nivel);
            // NCX: la misma estructura con navPoint anidados
            while ncx_abiertos.last().is_some_and(|n| *n >= nivel) {
                ncx_abiertos.pop();
                ncx_puntos.push_str("</navPoint>\n");
            }
            let po = *orden_de.entry(href.clone()).or_insert_with(|| {
                orden += 1;
                orden
            });
            puntos += 1;
            ncx_puntos.push_str(&format!(
                "<navPoint id=\"np{puntos}\" playOrder=\"{po}\"><navLabel><text>{}</text></navLabel><content src=\"{href}\"/>\n",
                xml(titulo)
            ));
            ncx_abiertos.push(nivel);
        }
        while abiertos.pop().is_some() {
            nav.push_str("</li>\n");
            if !abiertos.is_empty() {
                nav.push_str("</ol>\n");
            }
        }
        nav.push_str("</ol>\n");
        for _ in ncx_abiertos {
            ncx_puntos.push_str("</navPoint>\n");
        }
    }
    nav.push_str("</nav>\n");
    // Puntos de referencia
    nav.push_str(&format!("<nav epub:type=\"landmarks\" id=\"landmarks\" hidden=\"\">\n<h2>{}</h2>\n<ol>\n", xml(tx.puntos_referencia)));
    if libro.portada.is_some() {
        nav.push_str(&format!("<li><a epub:type=\"cover\" href=\"portada.xhtml\">{}</a></li>\n", xml(tx.portada)));
    }
    nav.push_str(&format!("<li><a epub:type=\"toc\" href=\"nav.xhtml#toc\">{}</a></li>\n", xml(tx.indice)));
    let primer_capitulo = libro.capitulos.iter().position(|c| c.titulo.is_some()).unwrap_or(0);
    nav.push_str(&format!(
        "<li><a epub:type=\"bodymatter\" href=\"{}\">{}</a></li>\n</ol>\n</nav>\n",
        nombre_capitulo(primer_archivo.get(primer_capitulo).copied().unwrap_or(0)),
        xml(tx.texto_principal)
    ));
    // Páginas del original
    if !paginas.is_empty() {
        nav.push_str(&format!("<nav epub:type=\"page-list\" id=\"page-list\" hidden=\"\">\n<h2>{}</h2>\n<ol>\n", xml(tx.lista_paginas)));
        for (n, cap) in &paginas {
            nav.push_str(&format!("<li><a href=\"{}#pag{n}\">{n}</a></li>\n", nombre_capitulo(*cap)));
        }
        nav.push_str("</ol>\n</nav>\n");
    }
    nav.push_str("</body>\n</html>\n");
    poner(&mut z, "OEBPS/nav.xhtml", nav.as_bytes(), comprimido)?;

    // 6. toc.ncx
    let mut ncx = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\" \
         xml:lang=\"{lang}\">\n<head><meta name=\"dtb:uid\" content=\"{}\"/></head>\n<docTitle><text>{}</text></docTitle>\n<navMap>\n",
        xml(&libro.identificador),
        xml(&libro.titulo)
    );
    ncx.push_str(&ncx_puntos);
    ncx.push_str("</navMap>\n");
    if !paginas.is_empty() {
        ncx.push_str(&format!("<pageList><navLabel><text>{}</text></navLabel>\n", xml(tx.lista_paginas)));
        for (n, cap) in &paginas {
            ncx.push_str(&format!(
                "<pageTarget id=\"pt{n}\" type=\"normal\" value=\"{n}\"><navLabel><text>{n}</text></navLabel><content src=\"{}#pag{n}\"/></pageTarget>\n",
                nombre_capitulo(*cap)
            ));
        }
        ncx.push_str("</pageList>\n");
    }
    ncx.push_str("</ncx>\n");
    poner(&mut z, "OEBPS/toc.ncx", ncx.as_bytes(), comprimido)?;

    // 7. content.opf
    let modificado = fecha_utc();
    let autor = libro
        .autor
        .as_ref()
        .map(|a| format!("<dc:creator id=\"autor\">{}</dc:creator>\n", xml(a)))
        .unwrap_or_default();
    let portada_meta = if libro.portada.is_some() { "<meta name=\"cover\" content=\"img-portada\"/>\n" } else { "" };
    let mut accesibilidad = String::from(
        "<meta property=\"schema:accessMode\">textual</meta>\n\
         <meta property=\"schema:accessModeSufficient\">textual</meta>\n\
         <meta property=\"schema:accessibilityFeature\">structuralNavigation</meta>\n\
         <meta property=\"schema:accessibilityFeature\">tableOfContents</meta>\n\
         <meta property=\"schema:accessibilityHazard\">none</meta>\n",
    );
    if !libro.imagenes.is_empty() || libro.portada.is_some() {
        accesibilidad.push_str("<meta property=\"schema:accessMode\">visual</meta>\n");
    }
    if !paginas.is_empty() {
        accesibilidad.push_str("<meta property=\"schema:accessibilityFeature\">printPageNumbers</meta>\n");
        accesibilidad.push_str(&format!("<meta property=\"pageBreakSource\">{}</meta>\n", xml(&libro.titulo)));
    }
    accesibilidad.push_str(
        "<meta property=\"schema:accessibilitySummary\">Converted from PDF by pdf-epub: reflowable text with \
         headings, table of contents and print page numbers.</meta>\n",
    );
    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" \
         unique-identifier=\"bookid\" xml:lang=\"{lang}\" prefix=\"schema: http://schema.org/\">\n\
         <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
         <dc:identifier id=\"bookid\">{}</dc:identifier>\n<dc:title>{}</dc:title>\n{autor}<dc:language>{lang}</dc:language>\n\
         <meta property=\"dcterms:modified\">{modificado}</meta>\n{portada_meta}{accesibilidad}</metadata>\n\
         <manifest>\n<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n\
         <item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>\n\
         <item id=\"css\" href=\"estilo.css\" media-type=\"text/css\"/>\n{manifiesto}</manifest>\n\
         <spine toc=\"ncx\">\n{lomo}</spine>\n</package>\n",
        xml(&libro.identificador),
        xml(&libro.titulo)
    );
    poner(&mut z, "OEBPS/content.opf", opf.as_bytes(), comprimido)?;

    let escritor = z.finish().map_err(zerr)?;
    escritor.into_inner().map_err(|e| Error::Escritura(e.to_string()))?.sync_all().map_err(err)?;
    Ok(())
}

pub(crate) fn tipo(ext: crate::libro::Formato) -> &'static str {
    match ext {
        crate::libro::Formato::Png => "image/png",
        crate::libro::Formato::Jpg => "image/jpeg",
    }
}

/// Fecha y hora UTC actual en formato `AAAA-MM-DDThh:mm:ssZ`, sin dependencias.
pub(crate) fn fecha_utc() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (dias, resto) = ((s / 86400) as i64, s % 86400);
    // Algoritmo de días civiles (Howard Hinnant)
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", resto / 3600, resto % 3600 / 60, resto % 60)
}

/// El último repaso del EPUB ya escrito, antes de guardarlo: solo puede llevar los archivos que escribe la app (XHTML,
/// OPF, NCX, CSS, JPEG y PNG), sin programas (`<script>`, atributos `on…`, `javascript:`), sin nada incrustado de fuera
/// (`<iframe>`, `<object>`…) y con enlaces solo dentro del libro. Si no, no se guarda (`Error::Rechazado`). Vale
/// también para el de páginas como imagen.
pub fn revisar(ruta: &std::path::Path) -> Result<(), Error> {
    use std::io::Read;
    let malo = || Error::Rechazado;
    let archivo = std::fs::File::open(ruta).map_err(|e| Error::Escritura(e.to_string()))?;
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(archivo)).map_err(|_| malo())?;
    for i in 0..z.len() {
        let entrada = z.by_index(i).map_err(|_| malo())?;
        let nombre = entrada.name().map_err(|_| malo())?.into_owned();
        let extension = nombre.rsplit_once('.').map_or("", |(_, e)| e);
        if nombre.starts_with('/') || nombre.contains("..") || nombre.contains('\\') {
            return Err(malo());
        }
        let mut datos = Vec::new();
        entrada.take(1 << 30).read_to_end(&mut datos).map_err(|_| malo())?;
        let bien = match extension {
            _ if nombre == "mimetype" => datos == b"application/epub+zip",
            "jpg" => datos.starts_with(&[0xFF, 0xD8, 0xFF]),
            "png" => datos.starts_with(b"\x89PNG\r\n\x1a\n"),
            "xhtml" | "opf" | "ncx" | "xml" => std::str::from_utf8(&datos).is_ok_and(marcado_limpio),
            "css" => std::str::from_utf8(&datos).is_ok_and(|c| {
                let c = c.to_ascii_lowercase();
                !c.contains("url(") && !c.contains("@import") && !c.contains("expression(")
            }),
            _ => false,
        };
        if !bien {
            return Err(malo());
        }
    }
    Ok(())
}

/// XML sin programas, sin nada incrustado de fuera y con los enlaces dentro del libro. Mira solo las etiquetas: el
/// texto del libro va escapado y puede decir lo que quiera.
fn marcado_limpio(texto: &str) -> bool {
    const PROHIBIDAS: [&str; 9] = ["script", "iframe", "object", "embed", "form", "frame", "applet", "base", "foreignobject"];
    let t = texto.to_ascii_lowercase();
    let mut resto = t.as_str();
    while let Some(i) = resto.find('<') {
        let Some(fin) = resto[i..].find('>') else { return false };
        let etiqueta = &resto[i + 1..i + fin];
        resto = &resto[i + fin + 1..];
        if etiqueta.starts_with('?') {
            continue; // <?xml ...?>
        }
        if let Some(declaracion) = etiqueta.strip_prefix('!') {
            // Solo <!DOCTYPE html> y similares, sin entidades ni nada dentro
            if !declaracion.starts_with("doctype") || declaracion.contains('[') {
                return false;
            }
            continue;
        }
        let etiqueta = etiqueta.trim_start_matches('/').trim_end_matches('/');
        let (nombre, mut atributos) = etiqueta.split_once(|c: char| c.is_ascii_whitespace()).unwrap_or((etiqueta, ""));
        let nombre = nombre.rsplit(':').next().unwrap_or(nombre);
        if PROHIBIDAS.contains(&nombre) {
            return false;
        }
        // Cada atributo: nombre="valor" o nombre='valor'
        loop {
            atributos = atributos.trim_start();
            if atributos.is_empty() {
                break;
            }
            let Some((atributo, tras)) = atributos.split_once('=') else { return false };
            let atributo = atributo.trim();
            let tras = tras.trim_start();
            let Some(comilla) = tras.chars().next().filter(|c| *c == '"' || *c == '\'') else { return false };
            let Some((valor, despues)) = tras[1..].split_once(comilla) else { return false };
            atributos = despues;
            let local = atributo.rsplit(':').next().unwrap_or(atributo);
            if local.starts_with("on") || local == "style" {
                return false;
            }
            // Enlaces y recursos: dentro del libro (sin esquema, como `http:` o `javascript:`, ni rutas absolutas)
            if matches!(local, "href" | "src" | "data" | "action" | "formaction" | "poster" | "background")
                && (valor.contains(':') || valor.starts_with('/') || valor.contains('&'))
            {
                return false;
            }
        }
    }
    true
}

