#!/usr/bin/env python3
"""Crea un PDF de prueba pequeño y público (para la CI y las autopruebas de los paquetes), sin dependencias.

Uso: python3 -I herramientas/pdf-de-prueba.py [--clave <contraseña>] <salida.pdf>

Con `--clave`, el PDF pide esa contraseña para abrirse (cifrado estándar de PDF, RC4 de 128 bits): es el PDF
protegido de las pruebas (`tests/corpus/quijote-protegido.pdf`, con la contraseña «inventada»).

Es un librito con portada, tres capítulos con su título en letra grande, párrafos con sangría, números de página
abajo y marcadores (índice del PDF). El texto es el principio de los tres primeros capítulos de «Don Quijote de la
Mancha» (Miguel de Cervantes, 1605: dominio público), así que tiene tildes, eñes, «¿» y «¡».
"""
import hashlib
import re
import sys

ANCHO, ALTO = 420, 595          # A5 en puntos
MARGEN, CUERPO, INTERLINEA = 50, 11, 15

LIBRO = [
    ("Capítulo I", "Que trata de la condición y ejercicio del famoso hidalgo don Quijote de la Mancha", [
        "En un lugar de la Mancha, de cuyo nombre no quiero acordarme, no ha mucho tiempo que vivía un hidalgo de "
        "los de lanza en astillero, adarga antigua, rocín flaco y galgo corredor. Una olla de algo más vaca que "
        "carnero, salpicón las más noches, duelos y quebrantos los sábados, lentejas los viernes, algún palomino de "
        "añadidura los domingos, consumían las tres partes de su hacienda.",
        "El resto della concluían sayo de velarte, calzas de velludo para las fiestas, con sus pantuflos de lo mesmo, "
        "y los días de entresemana se honraba con su vellorí de lo más fino. Tenía en su casa una ama que pasaba de "
        "los cuarenta, y una sobrina que no llegaba a los veinte, y un mozo de campo y plaza, que así ensillaba el "
        "rocín como tomaba la podadera.",
        "Frisaba la edad de nuestro hidalgo con los cincuenta años; era de complexión recia, seco de carnes, enjuto "
        "de rostro, gran madrugador y amigo de la caza. Quieren decir que tenía el sobrenombre de Quijada, o "
        "Quesada, que en esto hay alguna diferencia en los autores que deste caso escriben; aunque, por conjeturas "
        "verosímiles, se deja entender que se llamaba Quejana. Pero esto importa poco a nuestro cuento: basta que "
        "en la narración dél no se salga un punto de la verdad.",
        "Es, pues, de saber que este sobredicho hidalgo, los ratos que estaba ocioso, que eran los más del año, se "
        "daba a leer libros de caballerías con tanta afición y gusto, que olvidó casi de todo punto el ejercicio "
        "de la caza, y aun la administración de su hacienda.",
    ]),
    ("Capítulo II", "Que trata de la primera salida que de su tierra hizo el ingenioso don Quijote", [
        "Hechas, pues, estas prevenciones, no quiso aguardar más tiempo a poner en efeto su pensamiento, "
        "apretándole a ello la falta que él pensaba que hacía en el mundo su tardanza, según eran los agravios que "
        "pensaba deshacer, tuertos que enderezar, sinrazones que emendar, y abusos que mejorar y deudas que "
        "satisfacer.",
        "Y así, sin dar parte a persona alguna de su intención, y sin que nadie le viese, una mañana, antes del "
        "día, que era uno de los calurosos del mes de julio, se armó de todas sus armas, subió sobre Rocinante, "
        "puesta su mal compuesta celada, embrazó su adarga, tomó su lanza, y por la puerta falsa de un corral salió "
        "al campo con grandísimo contento y alborozo de ver con cuánta facilidad había dado principio a su buen "
        "deseo.",
        "¿Quién duda sino que en los venideros tiempos, cuando salga a luz la verdadera historia de mis famosos "
        "hechos, que el sabio que los escribiere no ponga, cuando llegue a contar esta mi primera salida tan de "
        "mañana, desta manera? ¡Dichosa edad y siglo dichoso aquel adonde saldrán a luz las famosas hazañas mías!",
    ]),
    ("Capítulo III", "Donde se cuenta la graciosa manera que tuvo don Quijote en armarse caballero", [
        "Y así, fatigado deste pensamiento, abrevió su venteril y limitada cena; la cual acabada, llamó al ventero, "
        "y, encerrándose con él en la caballeriza, se hincó de rodillas ante él, diciéndole: No me levantaré "
        "jamás de donde estoy, valeroso caballero, fasta que la vuestra cortesía me otorgue un don que pedirle "
        "quiero, el cual redundará en alabanza vuestra y en pro del género humano.",
        "El ventero, que vio a su huésped a sus pies y oyó semejantes razones, estaba confuso mirándole, sin saber "
        "qué hacerse ni decirle, y porfiaba con él que se levantase, y jamás quiso, hasta que le hubo de decir que "
        "él le otorgaba el don que le pedía.",
    ]),
]


def lineas(texto, tamano, ancho, sangria=0.0):
    """Parte un párrafo en líneas (ancho aproximado de Helvetica: medio cuerpo por letra)."""
    palabras, actual, out, primera = texto.split(), "", [], True
    for p in palabras:
        disponible = ancho - (sangria if primera else 0)
        prueba = (actual + " " + p).strip()
        if len(prueba) * tamano * 0.5 > disponible and actual:
            out.append((actual, sangria if primera else 0))
            actual, primera = p, False
        else:
            actual = prueba
    if actual:
        out.append((actual, sangria if primera else 0))
    return out


def cadena(t):
    b = t.encode("cp1252")
    return b"(" + b.replace(b"\\", b"\\\\").replace(b"(", b"\\(").replace(b")", b"\\)") + b")"


def paginas():
    """Devuelve [(contenido, capítulo o None)] con los operadores de cada página."""
    out = []
    # Portada
    c = [b"BT /F2 26 Tf 60 400 Td " + cadena("Don Quijote de la Mancha") + b" Tj ET",
         b"BT /F1 14 Tf 60 370 Td " + cadena("Miguel de Cervantes") + b" Tj ET",
         b"BT /F1 10 Tf 60 340 Td " + cadena("Primeros capítulos (dominio público)") + b" Tj ET"]
    out.append((c, None))
    for titulo, subtitulo, parrafos in LIBRO:
        y, c, capitulo = ALTO - 120, [], titulo
        c.append(b"BT /F2 20 Tf %d %d Td " % (MARGEN, y) + cadena(titulo) + b" Tj ET")
        y -= 30
        for linea, _ in lineas(subtitulo, 13, ANCHO - 2 * MARGEN):
            c.append(b"BT /F3 13 Tf %d %d Td " % (MARGEN, y) + cadena(linea) + b" Tj ET")
            y -= 18
        y -= 20
        for parrafo in parrafos:
            for linea, sangria in lineas(parrafo, CUERPO, ANCHO - 2 * MARGEN, 15):
                if y < 70:
                    out.append((c, capitulo))
                    c, capitulo, y = [], None, ALTO - 60
                c.append(b"BT /F1 %d Tf %d %d Td " % (CUERPO, MARGEN + sangria, y) + cadena(linea) + b" Tj ET")
                y -= INTERLINEA
        out.append((c, capitulo))
    # Número de página abajo (menos en la portada)
    for i, (c, _) in enumerate(out[1:], start=2):
        c.append(b"BT /F1 9 Tf %d 35 Td " % (ANCHO // 2 - 5) + cadena(str(i)) + b" Tj ET")
    return out


# Cifrado estándar de PDF (revisión 3, RC4 de 128 bits): ISO 32000-1, 7.6.3
RELLENO = bytes.fromhex("28bf4e5e4e758a4164004e56fffa01082e2e00b6d0683e802f0ca9fe6453697a")
PERMISOS = -4


def rc4(clave, datos):
    s, j = list(range(256)), 0
    for i in range(256):
        j = (j + s[i] + clave[i % len(clave)]) % 256
        s[i], s[j] = s[j], s[i]
    out, i, j = bytearray(), 0, 0
    for b in datos:
        i = (i + 1) % 256
        j = (j + s[i]) % 256
        s[i], s[j] = s[j], s[i]
        out.append(b ^ s[(s[i] + s[j]) % 256])
    return bytes(out)


def rc4_20_veces(clave, datos):
    for n in range(20):
        datos = rc4(bytes(b ^ n for b in clave), datos)
    return datos


def md5_51_veces(datos):
    h = hashlib.md5(datos).digest()
    for _ in range(50):
        h = hashlib.md5(h[:16]).digest()
    return h[:16]


def claves(contrasena, ident):
    """Las entradas /O y /U y la clave del documento (la misma contraseña de usuario y de propietario)."""
    rellena = (contrasena.encode("latin-1") + RELLENO)[:32]
    o = rc4_20_veces(md5_51_veces(rellena), rellena)
    clave = md5_51_veces(rellena + o + PERMISOS.to_bytes(4, "little", signed=True) + ident)
    u = rc4_20_veces(clave, hashlib.md5(RELLENO + ident).digest()) + bytes(16)
    return o, u, clave


def cifrar_objeto(cuerpo, numero, clave):
    """Cifra las cadenas y el flujo de un objeto con la clave de ese objeto."""
    k = hashlib.md5(clave + numero.to_bytes(3, "little") + bytes(2)).digest()[:16]

    def cadena_cifrada(m):
        t = m.group(0)[1:-1].replace(b"\\(", b"(").replace(b"\\)", b")").replace(b"\\\\", b"\\")
        return b"<" + rc4(k, t).hex().encode() + b">"

    if b"\nstream\n" in cuerpo:
        cabecera, resto = cuerpo.split(b"\nstream\n", 1)
        flujo = rc4(k, resto[: -len(b"\nendstream")])
        cabecera = re.sub(rb"/Length \d+", b"/Length %d" % len(flujo), cabecera)
        return cabecera + b"\nstream\n" + flujo + b"\nendstream"
    return re.sub(rb"\((?:\\.|[^\\()])*\)", cadena_cifrada, cuerpo)


def main():
    argumentos = sys.argv[1:]
    contrasena = None
    if argumentos[:1] == ["--clave"]:
        contrasena, argumentos = argumentos[1], argumentos[2:]
    salida = argumentos[0]
    objetos = []  # cuerpo de cada objeto; el número es la posición + 1

    def nuevo(cuerpo=b""):
        objetos.append(cuerpo)
        return len(objetos)

    catalogo, arbol, contornos = nuevo(), nuevo(), nuevo()
    fuentes = {}
    for nombre, base in (("F1", "Helvetica"), ("F2", "Helvetica-Bold"), ("F3", "Helvetica-Oblique")):
        fuentes[nombre] = nuevo(b"<< /Type /Font /Subtype /Type1 /BaseFont /%s /Encoding /WinAnsiEncoding >>"
                                % base.encode())
    recursos = b"<< /Font << " + b" ".join(b"/%s %d 0 R" % (n.encode(), o) for n, o in fuentes.items()) + b" >> >>"
    hojas, marcadores = [], []
    for contenido, capitulo in paginas():
        flujo = b"\n".join(contenido)
        c = nuevo(b"<< /Length %d >>\nstream\n" % len(flujo) + flujo + b"\nendstream")
        p = nuevo(b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 %d %d] /Resources %s /Contents %d 0 R >>"
                  % (arbol, ANCHO, ALTO, recursos, c))
        hojas.append(p)
        if capitulo:
            marcadores.append((capitulo, p))
    objetos[arbol - 1] = b"<< /Type /Pages /Kids [%s] /Count %d >>" % (
        b" ".join(b"%d 0 R" % h for h in hojas), len(hojas))
    # Marcadores: uno por capítulo
    ids = [nuevo() for _ in marcadores]
    for i, ((titulo, pagina), o) in enumerate(zip(marcadores, ids)):
        enlaces = b""
        if i > 0:
            enlaces += b" /Prev %d 0 R" % ids[i - 1]
        if i < len(ids) - 1:
            enlaces += b" /Next %d 0 R" % ids[i + 1]
        objetos[o - 1] = (b"<< /Title " + cadena(titulo) + b" /Parent %d 0 R /Dest [%d 0 R /XYZ null null null]%s >>"
                          % (contornos, pagina, enlaces))
    objetos[contornos - 1] = b"<< /Type /Outlines /First %d 0 R /Last %d 0 R /Count %d >>" % (ids[0], ids[-1], len(ids))
    objetos[catalogo - 1] = (b"<< /Type /Catalog /Pages %d 0 R /Outlines %d 0 R /PageMode /UseOutlines /Lang (es) >>"
                             % (arbol, contornos))
    info = nuevo(b"<< /Title " + cadena("Don Quijote de la Mancha") + b" /Author " + cadena("Miguel de Cervantes")
                 + b" >>")

    # Con contraseña: cada objeto cifrado y el diccionario /Encrypt (que no se cifra), con un /ID fijo para que el
    # archivo salga siempre igual
    final = b""
    if contrasena is not None:
        ident = hashlib.md5(b"pdf-epub: PDF protegido de prueba").digest()
        o, u, clave = claves(contrasena, ident)
        objetos = [cifrar_objeto(c, i, clave) for i, c in enumerate(objetos, start=1)]
        cifrado = nuevo(b"<< /Filter /Standard /V 2 /R 3 /Length 128 /O <%s> /U <%s> /P %d >>"
                        % (o.hex().encode(), u.hex().encode(), PERMISOS))
        final = b" /Encrypt %d 0 R /ID [<%s> <%s>]" % (cifrado, ident.hex().encode(), ident.hex().encode())

    datos = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    posiciones = []
    for i, cuerpo in enumerate(objetos, start=1):
        posiciones.append(len(datos))
        datos += b"%d 0 obj\n" % i + cuerpo + b"\nendobj\n"
    xref = len(datos)
    datos += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objetos) + 1)
    for p in posiciones:
        datos += b"%010d 00000 n \n" % p
    datos += b"trailer\n<< /Size %d /Root %d 0 R /Info %d 0 R%s >>\nstartxref\n%d\n%%%%EOF\n" % (
        len(objetos) + 1, catalogo, info, final, xref)
    with open(salida, "wb") as f:
        f.write(datos)
    print(f"{salida}: {len(hojas)} páginas")


main()
