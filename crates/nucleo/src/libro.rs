//! Modelo intermedio del libro: lo que sale de maquetar el PDF y lo que se escribe como EPUB.

use crate::Idioma;
use serde::{Deserialize, Serialize};

/// Un trozo de texto con el mismo estilo, o una marca de página del PDF original.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EnLinea {
    Texto { texto: String, cursiva: bool, negrita: bool },
    /// Aquí empieza la página `n` (1, 2, 3…) del PDF: sirve para la *page-list* del EPUB.
    Pagina(usize),
    /// Llamada a la nota al pie `id` (el índice en `Libro::notas`).
    Nota(usize),
}

/// Nota al pie: se muestra emergente desde su llamada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Nota {
    /// Marca original: `3`, `*`, `†`…
    pub marca: String,
    pub contenido: Vec<EnLinea>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Bloque {
    Parrafo { contenido: Vec<EnLinea>, centrado: bool },
    Titulo { nivel: u8, texto: String, ancla: String },
    Imagen { id: usize },
    /// Separador de escena (`* * *`, `***`, `—`…).
    Separador,
    /// Empieza la página `n` del PDF entre dos bloques (si cae dentro de un párrafo, va en `EnLinea::Pagina`).
    MarcaPagina(usize),
    /// Índice impreso del libro (el de papel), sin guías ni números de página. Va en su propio archivo, con
    /// salto de página antes y después, y cada entrada enlaza a su capítulo.
    Indice { titulo: Option<String>, entradas: Vec<EntradaImpresa> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntradaImpresa {
    pub texto: String,
    /// 1, 2, 3 (por la sangría).
    pub nivel: u8,
    /// Texto que acompaña a una entrada (el resumen de un capítulo): va sin enlace.
    pub descripcion: bool,
    /// Número de página impreso (sirve para enlazar las entradas sin título equivalente en el texto).
    pub pagina: Option<u32>,
}

/// Formato de una imagen del libro: al escribirlo, su extensión (`jpg` o `png`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Formato {
    Jpg,
    Png,
}

impl std::fmt::Display for Formato {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Formato::Jpg => "jpg",
            Formato::Png => "png",
        })
    }
}

/// Una imagen sin codificar: así sale del proceso aislado, y es la app la que la codifica ([`Pixeles::codificar`]). La
/// app no lee ningún formato de imagen que venga de él: solo píxeles, que comprueba por su tamaño. Sus bytes van aparte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pixeles {
    /// El de la [`Imagen`] que le corresponde (que llega sin datos).
    pub id: usize,
    /// Es la portada (que tiene su propia numeración).
    pub portada: bool,
    pub ancho: u32,
    pub alto: u32,
    /// 1 (gris), 2 (gris y transparencia), 3 (RGB) o 4 (RGBA), de 8 bits.
    pub canales: u8,
    pub formato: Formato,
    /// Calidad del JPEG.
    pub calidad: u8,
}

impl Pixeles {
    /// La imagen en su formato. `None` si los datos no son lo que dice (tamaño, canales).
    pub fn codificar(&self, datos: &[u8]) -> Option<Vec<u8>> {
        use image::ImageEncoder;
        use image::ExtendedColorType as Tipo;
        let tipo = match (self.canales, self.formato) {
            (3, Formato::Jpg) => Tipo::Rgb8,
            (1, Formato::Png) => Tipo::L8,
            (2, Formato::Png) => Tipo::La8,
            (3, Formato::Png) => Tipo::Rgb8,
            (4, Formato::Png) => Tipo::Rgba8,
            _ => return None,
        };
        // JPEG no pasa de 65 535 píxeles de lado
        let lados = 1..=65_535;
        let esperado = u64::from(self.ancho) * u64::from(self.alto) * u64::from(self.canales);
        if !lados.contains(&self.ancho) || !lados.contains(&self.alto) || datos.len() as u64 != esperado {
            return None;
        }
        let mut v = Vec::new();
        match self.formato {
            Formato::Jpg => image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, self.calidad.clamp(1, 100))
                .write_image(datos, self.ancho, self.alto, tipo)
                .ok()?,
            Formato::Png => image::codecs::png::PngEncoder::new(&mut v).write_image(datos, self.ancho, self.alto, tipo).ok()?,
        }
        Some(v)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Imagen {
    pub id: usize,
    pub datos: Vec<u8>,
    pub extension: Formato,
    pub ancho: u32,
    pub alto: u32,
    /// Página del PDF de la que sale (para el texto alternativo).
    pub pagina: usize,
    /// Texto alternativo (p. ej. las etiquetas de un dibujo o el texto de una tabla).
    pub alt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capitulo {
    /// Título para el índice (`None`: no sale en el índice, p. ej. lo que va antes del primer capítulo).
    pub titulo: Option<String>,
    pub bloques: Vec<Bloque>,
}

/// Entrada del índice: apunta a un capítulo y, dentro, a un ancla.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntradaIndice {
    pub titulo: String,
    pub nivel: u8,
    pub capitulo: usize,
    pub ancla: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Libro {
    pub titulo: String,
    pub autor: Option<String>,
    pub idioma: Idioma,
    /// Identificador estable (el mismo PDF da siempre el mismo identificador).
    pub identificador: String,
    pub portada: Option<Imagen>,
    pub capitulos: Vec<Capitulo>,
    pub indice: Vec<EntradaIndice>,
    pub imagenes: Vec<Imagen>,
    pub notas: Vec<Nota>,
    pub paginas_pdf: usize,
}

/// Un ancla de las que pone la maquetación: `t` y un número (un título) o `pag` y un número (una página).
fn ancla_buena(a: &str) -> bool {
    let numero = |n: &str| !n.is_empty() && n.len() <= 10 && n.bytes().all(|b| b.is_ascii_digit());
    a.strip_prefix("pag").or_else(|| a.strip_prefix('t')).is_some_and(numero)
}

impl Libro {
    /// Lo que no puede salir de leer un PDF de verdad y el EPUB no escaparía: anclas que no son las que pone la
    /// maquetación (van tal cual en un atributo), notas, capítulos o imágenes que no existen o repetidas. El libro llega
    /// del proceso aislado, que ha leído el PDF: no es de fiar.
    pub fn comprobar(&self) -> bool {
        let notas = self.notas.len();
        let en_linea = |c: &[EnLinea]| c.iter().all(|e| !matches!(e, EnLinea::Nota(id) if *id >= notas));
        let mut ids = std::collections::HashSet::new();
        self.imagenes.iter().all(|i| ids.insert(i.id))
            && self.notas.iter().all(|n| en_linea(&n.contenido))
            && self.indice.iter().all(|e| e.capitulo < self.capitulos.len() && e.ancla.as_deref().is_none_or(ancla_buena))
            && self.capitulos.iter().flat_map(|c| &c.bloques).all(|b| match b {
                Bloque::Parrafo { contenido, .. } => en_linea(contenido),
                Bloque::Titulo { ancla, .. } => ancla_buena(ancla),
                _ => true,
            })
    }
}

