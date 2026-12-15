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

