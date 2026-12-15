//! Lo que se dicen los dos procesos. Cada mensaje lleva detrás, aparte, los bytes de una imagen.

use nucleo::libro::{Capitulo, Pixeles};
use nucleo::{Diagnostico, Encargo, Error, Leido};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

/// Del programa al proceso aislado: lo único que se le pide.
#[derive(Serialize, Deserialize)]
pub enum Orden {
    /// Leer el PDF que ha heredado (`archivo` es su número en el proceso) con PDFium de `pdfium`.
    Leer { pdfium: PathBuf, encargo: Encargo, archivo: u64 },
    /// Analizarlo sin convertirlo (la pantalla previa).
    Analizar { pdfium: PathBuf, encargo: Encargo, archivo: u64 },
}

/// Del proceso aislado al programa. El libro llega por partes: cada imagen sin codificar en cuanto se tiene, mientras
/// lee; al final, los capítulos uno a uno y lo demás, con las imágenes sin datos y sin capítulos.
#[derive(Serialize, Deserialize)]
pub enum Respuesta {
    Avance { ocr: bool, pagina: u32, de: u32 },
    /// Una imagen del libro (o la portada, o una página del de páginas como imagen), sin codificar. Con sus píxeles
    /// detrás, no dentro.
    Pixeles(Pixeles),
    Capitulo(Capitulo),
    /// En una caja: es mucho más grande que los demás.
    Leido(Box<Leido>),
    Error(Error),
    /// Lo que se le ha pedido con `Orden::Analizar`.
    Analisis(Diagnostico),
}

/// Lo más que pueden ocupar los bytes de una imagen: un proceso aislado con malas intenciones no llena la memoria.
const MAXIMO: u32 = 256 << 20;
/// Y el propio mensaje. Menos, porque al leerlo ocupa varias veces más. Da para un capítulo enorme.
const MAXIMO_MENSAJE: u32 = 64 << 20;
/// Y todo junto, para un libro: muy por encima de cualquiera de verdad (son píxeles sin comprimir, que el programa
/// codifica según llegan: no los guarda).
pub const MAXIMO_TOTAL: u64 = 256 << 30;

/// Las dos tuberías por las que habla un proceso.
pub struct Canal {
    pub entrada: File,
    pub salida: File,
    /// Lo que ha llegado hasta ahora.
    pub recibido: u64,
}

impl Canal {
    pub fn nuevo(entrada: File, salida: File) -> Canal {
        Canal { entrada, salida, recibido: 0 }
    }

    pub fn enviar(&mut self, mensaje: &impl Serialize, datos: &[u8]) -> io::Result<()> {
        let m = postcard::to_stdvec(mensaje).map_err(io::Error::other)?;
        for (parte, maximo) in [(&m[..], MAXIMO_MENSAJE), (datos, MAXIMO)] {
            let n = u32::try_from(parte.len()).ok().filter(|n| *n <= maximo).ok_or(io::ErrorKind::FileTooLarge)?;
            self.salida.write_all(&n.to_le_bytes())?;
            self.salida.write_all(parte)?;
        }
        Ok(())
    }

    pub fn recibir<T: DeserializeOwned>(&mut self) -> io::Result<(T, Vec<u8>)> {
        let m = self.parte(MAXIMO_MENSAJE)?;
        Ok((postcard::from_bytes(&m).map_err(io::Error::other)?, self.parte(MAXIMO)?))
    }

    fn parte(&mut self, maximo: u32) -> io::Result<Vec<u8>> {
        let mut n = [0; 4];
        self.entrada.read_exact(&mut n)?;
        let n = u32::from_le_bytes(n);
        if n > maximo || self.recibido + u64::from(n) > MAXIMO_TOTAL {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.recibido += u64::from(n) + 4;
        // La memoria se pide según llega, no por lo que diga el tamaño
        let mut v = Vec::with_capacity(n.min(1 << 20) as usize);
        (&mut self.entrada).take(n.into()).read_to_end(&mut v)?;
        if v.len() == n as usize { Ok(v) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nucleo::Limite as L;

    /// Un canal que se lee a sí mismo, en un archivo temporal.
    fn eco(nombre: &str, escribir: impl FnOnce(&mut Canal)) -> Canal {
        let ruta = std::env::temp_dir().join(format!("pdf-epub-{}-{nombre}", std::process::id()));
        let salida = File::create(&ruta).unwrap();
        let mut c = Canal::nuevo(File::open(&ruta).unwrap(), salida);
        escribir(&mut c);
        let _ = std::fs::remove_file(ruta);
        c
    }

    #[test]
    fn los_errores_llegan_iguales() {
        use Error::*;
        let todos = [
            SinPdfium,
            NoEsPdf,
            Protegido,
            PdfDanado("x".into()),
            Lectura("y".into()),
            Escritura("z".into()),
            Cancelado,
            Ocr("o".into()),
            Limite(L::Tamano),
            Limite(L::Paginas),
            Limite(L::Tiempo),
            Detenido,
            SinAislar,
            Rechazado,
        ];
        for e in todos {
            let mut c = eco("errores", |c| c.enviar(&Respuesta::Error(e.clone()), b"detras").unwrap());
            let (r, datos) = c.recibir::<Respuesta>().unwrap();
            assert!(matches!(&r, Respuesta::Error(x) if *x == e), "{e:?}");
            assert_eq!(datos, b"detras");
        }
    }

    #[test]
    fn mensajes_con_malas_intenciones() {
        let leer = |b: &[u8]| eco("malos", |c| c.salida.write_all(b).unwrap()).recibir::<Respuesta>().is_ok();
        // Cortado, más grande de lo permitido, más corto de lo que dice y con una variante que no existe
        assert!(!leer(&[1, 0]));
        assert!(!leer(&[0xFF; 8]));
        assert!(!leer(&[0, 0, 0, 0x20, 1, 2, 3]));
        assert!(!leer(&[1, 0, 0, 0, 200, 0, 0, 0, 0]));
        // Un mensaje enorme, aunque llegue entero: `Avance` (variante 0, tres ceros) y relleno
        let con = |n: u32| [&n.to_le_bytes()[..], &[0, 0, 0], &vec![0; n as usize - 3], &[0; 4]].concat();
        assert!(leer(&con(4)) && leer(&con(MAXIMO_MENSAJE)) && !leer(&con(MAXIMO_MENSAJE + 1)));
    }

    #[test]
    fn no_se_pasa_del_total() {
        let mut c = eco("total", |c| c.enviar(&Respuesta::Avance { ocr: false, pagina: 1, de: 1 }, &[]).unwrap());
        c.recibido = MAXIMO_TOTAL - 4;
        assert!(c.recibir::<Respuesta>().is_err());
    }
}
