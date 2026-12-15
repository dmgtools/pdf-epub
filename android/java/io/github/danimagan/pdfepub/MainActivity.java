package io.github.danimagan.pdfepub;

import android.Manifest;
import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.ServiceConnection;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;
import android.os.ParcelFileDescriptor;
import android.os.Environment;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.util.Log;
import android.widget.Toast;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * La actividad de «pdf->epub». La interfaz y la conversión están en Rust (libpdfepub.so, con Slint); esta clase
 * hace lo que solo se puede hacer desde Java: recibir los PDF de «Abrir con» y «Compartir», los selectores de
 * archivos y carpetas del sistema, el permiso «Acceso a todos los archivos», abrir el EPUB con el lector y las
 * notificaciones (ServicioConversion), y lanzar el proceso aislado en el que se lee cada PDF (Aislado).
 *
 * Rust llama a los métodos públicos de abajo por JNI. Ninguno espera: lo que llega (archivos elegidos, «Cancelar»
 * de la notificación) se guarda aquí y Rust lo recoge con tomarPendientes() y cancelacionPedida().
 */
public class MainActivity extends NativeActivity {
    private static final int ELEGIR_PDF = 1;
    private static final int ELEGIR_CARPETA = 2;
    static final String ACCION_CANCELAR = "io.github.danimagan.pdfepub.CANCELAR";
    private static final String ETIQUETA = "pdf-epub";

    /**
     * Lo que espera a Rust, una cosa por línea: «A<ruta>» si llega de fuera (Abrir con, Compartir), «E<ruta>» si se
     * elige aquí y «X<nombre>» si un archivo no se ha podido leer.
     */
    private final ArrayList<String> pendientes = new ArrayList<>();
    /** Copias de PDF hechas en Descargas/pdf-epub (los que no tienen carpeta propia): se borran al terminar. */
    private final ArrayList<File> copias = new ArrayList<>();
    private volatile boolean cancelar = false;

    @Override
    protected void onCreate(Bundle estado) {
        // PDFium antes que la parte en Rust, para que la encuentre al cargarla por su nombre
        System.loadLibrary("pdfium");
        super.onCreate(estado);
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        }
        new Thread(this::prepararOcr, "pdf-epub-ocr").start();
        leerIntent(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        leerIntent(intent);
    }

    // ---- Lo que llega de fuera: «Abrir con», «Compartir» y el «Cancelar» de la notificación ----

    @SuppressWarnings("deprecation")
    private void leerIntent(Intent intent) {
        if (intent == null || intent.getAction() == null) return;
        ArrayList<Uri> uris = new ArrayList<>();
        switch (intent.getAction()) {
            case ACCION_CANCELAR:
                cancelar = true;
                return;
            case Intent.ACTION_VIEW:
                if (intent.getData() != null) uris.add(intent.getData());
                break;
            case Intent.ACTION_SEND:
                Uri u = intent.getParcelableExtra(Intent.EXTRA_STREAM);
                if (u != null) uris.add(u);
                break;
            case Intent.ACTION_SEND_MULTIPLE:
                ArrayList<Uri> varias = null;
                try {
                    varias = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
                } catch (ClassCastException e) {
                    // Hay apps que mandan una sola URI aunque digan que son varias
                }
                if (varias != null) {
                    uris.addAll(varias);
                } else if (intent.getExtras() != null && intent.getExtras().get(Intent.EXTRA_STREAM) instanceof Uri una) {
                    uris.add(una);
                } else if (intent.getClipData() != null) {
                    ClipData clip = intent.getClipData();
                    for (int i = 0; i < clip.getItemCount(); i++) {
                        if (clip.getItemAt(i).getUri() != null) uris.add(clip.getItemAt(i).getUri());
                    }
                }
                break;
            default:
                return;
        }
        // Que el mismo intent no se lea dos veces (al volver a la app, Android puede darlo otra vez)
        intent.setAction(null);
        recibir(uris, "A");
    }

    /** Averigua la ruta de cada archivo en otro hilo (copiar un PDF de la nube puede tardar) y lo deja pendiente. */
    private void recibir(List<Uri> uris, String origen) {
        if (uris.isEmpty()) return;
        new Thread(() -> {
            for (Uri uri : uris) {
                String ruta = resolver(uri);
                String linea = ruta != null ? origen + ruta : "X" + nombreDe(uri);
                synchronized (pendientes) { pendientes.add(linea); }
            }
        }, "pdf-epub-recibir").start();
    }

    // ---- Selectores del sistema ----

    public void elegirPdf() {
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("application/pdf");
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            startActivityForResult(i, ELEGIR_PDF);
        });
    }

    public void elegirCarpeta() {
        runOnUiThread(() -> startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), ELEGIR_CARPETA));
    }

    @Override
    protected void onActivityResult(int peticion, int resultado, Intent datos) {
        super.onActivityResult(peticion, resultado, datos);
        if (resultado != RESULT_OK || datos == null) return;
        if (peticion == ELEGIR_PDF) {
            ArrayList<Uri> uris = new ArrayList<>();
            ClipData varios = datos.getClipData();
            if (varios != null) {
                for (int i = 0; i < varios.getItemCount(); i++) uris.add(varios.getItemAt(i).getUri());
            } else if (datos.getData() != null) {
                uris.add(datos.getData());
            }
            recibir(uris, "E");
        } else if (peticion == ELEGIR_CARPETA && datos.getData() != null) {
            String ruta = rutaDeCarpeta(datos.getData());
            if (ruta != null) {
                synchronized (pendientes) { pendientes.add("E" + ruta); }
            }
        }
    }

    /** Ruta real de una carpeta elegida con el selector («primary:Download/Libros» → /storage/emulated/0/…). */
    private String rutaDeCarpeta(Uri arbol) {
        try {
            String id = DocumentsContract.getTreeDocumentId(arbol);
            String[] partes = id.split(":", 2);
            String dentro = partes.length == 2 ? partes[1] : "";
            String base;
            if ("primary".equalsIgnoreCase(partes[0])) {
                base = Environment.getExternalStorageDirectory().getPath();
            } else if ("home".equalsIgnoreCase(partes[0])) {
                base = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS).getPath();
            } else if ("raw".equalsIgnoreCase(partes[0])) {
                return new File(dentro).isDirectory() ? dentro : null;
            } else {
                base = "/storage/" + partes[0];   // tarjeta SD: «1A2B-3C4D:Libros»
            }
            File carpeta = dentro.isEmpty() ? new File(base) : new File(base, dentro);
            return carpeta.isDirectory() ? carpeta.getPath() : null;
        } catch (Exception e) {
            return null;
        }
    }

    // ---- De una URI a una ruta de verdad ----

    /** Ruta real del archivo o, si no la tiene o no se puede leer (adjuntos, nube), una copia en Descargas/pdf-epub. */
    private String resolver(Uri uri) {
        if ("file".equals(uri.getScheme())) return legible(uri.getPath());
        String raiz = Environment.getExternalStorageDirectory().getPath();
        try {
            if (DocumentsContract.isDocumentUri(this, uri)) {
                String id = DocumentsContract.getDocumentId(uri);
                if ("com.android.externalstorage.documents".equals(uri.getAuthority())) {
                    String[] partes = id.split(":", 2);
                    if (partes.length == 2) {
                        String r = "primary".equalsIgnoreCase(partes[0])
                                ? legible(raiz + "/" + partes[1]) : legible("/storage/" + partes[0] + "/" + partes[1]);
                        if (r != null) return r;
                    }
                }
                if (id.startsWith("raw:")) {
                    String r = legible(id.substring(4));
                    if (r != null) return r;
                }
            }
        } catch (Exception ignorada) { }
        String datos = columna(uri, "_data");
        if (legible(datos) != null) return datos;
        // Gestores de archivos que llevan la ruta dentro de la URI
        String camino = uri.getPath();
        if (camino != null) {
            int i = camino.indexOf("/storage/");
            if (i >= 0 && legible(camino.substring(i)) != null) return camino.substring(i);
            for (String prefijo : new String[] {"/external_files/", "/external/", "/root/"}) {
                int j = camino.indexOf(prefijo);
                if (j >= 0) {
                    String r = legible(raiz + "/" + camino.substring(j + prefijo.length()));
                    if (r != null) return r;
                }
            }
        }
        return copiarAReserva(uri);
    }

    /** La ruta, si el archivo existe y se puede leer (sin «Acceso a todos los archivos», casi nunca). */
    private String legible(String ruta) {
        if (ruta == null) return null;
        File f = new File(ruta);
        return f.isFile() && f.canRead() ? ruta : null;
    }

    private String nombreDe(Uri uri) {
        String nombre = columna(uri, OpenableColumns.DISPLAY_NAME);
        if (nombre != null) return nombre;
        String ultimo = uri.getLastPathSegment();
        return ultimo != null ? ultimo : uri.toString();
    }

    private String columna(Uri uri, String nombre) {
        try (Cursor c = getContentResolver().query(uri, new String[] {nombre}, null, null, null)) {
            if (c != null && c.moveToFirst() && !c.isNull(0)) return c.getString(0);
        } catch (Exception ignorada) { }
        return null;
    }

    /** Copia el PDF a Descargas/pdf-epub (el EPUB se escribirá a su lado) y la apunta para borrarla al terminar. */
    private String copiarAReserva(Uri uri) {
        String nombre = columna(uri, OpenableColumns.DISPLAY_NAME);
        if (nombre == null || nombre.isEmpty()) nombre = "documento.pdf";
        nombre = nombre.replace('/', '_');
        if (!nombre.toLowerCase().endsWith(".pdf")) nombre = nombre + ".pdf";
        File carpeta = carpetaDeReserva();
        ContentResolver cr = getContentResolver();
        File destino = null;
        try (InputStream in = cr.openInputStream(uri)) {
            if (in == null) return null;
            // La carpeta, solo si de verdad se puede leer el PDF
            carpeta.mkdirs();
            destino = new File(carpeta, nombre);
            String base = nombre.substring(0, nombre.length() - 4);
            for (int n = 2; destino.exists(); n++) destino = new File(carpeta, base + " (" + n + ").pdf");
            try (OutputStream out = new FileOutputStream(destino)) {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            }
        } catch (Exception e) {
            if (destino != null) destino.delete();
            return null;
        }
        synchronized (copias) { copias.add(destino); }
        return destino.getPath();
    }

    private File carpetaDeReserva() {
        return new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "pdf-epub");
    }

    /**
     * Modelos del OCR: van en los assets del APK y se copian a la carpeta de la app (ONNX Runtime los lee de un
     * archivo) la primera vez y después de cada actualización. Rust los busca en files/ocr.
     */
    private void prepararOcr() {
        File carpeta = new File(getFilesDir(), "ocr");
        carpeta.mkdirs();
        File marca = new File(carpeta, "instalado");
        String version;
        try {
            version = String.valueOf(getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime);
        } catch (Exception e) {
            version = "?";
        }
        if (version.equals(leer(marca))) return;
        AssetManager assets = getAssets();
        for (String nombre : new String[] {"det.onnx", "rec.onnx", "dict.txt"}) {
            File destino = new File(carpeta, nombre);
            File parte = new File(carpeta, nombre + ".part");
            try (InputStream in = assets.open("ocr/" + nombre); OutputStream out = new FileOutputStream(parte)) {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            } catch (Exception e) {
                // Sin modelos: las páginas escaneadas van como imagen
                parte.delete();
                return;
            }
            parte.renameTo(destino);
        }
        try (OutputStream out = new FileOutputStream(marca)) {
            out.write(version.getBytes());
        } catch (Exception ignorada) { }
    }

    private static String leer(File f) {
        // readAllBytes() es de Android 13: se lee a mano
        try (InputStream in = new java.io.FileInputStream(f)) {
            java.io.ByteArrayOutputStream leido = new java.io.ByteArrayOutputStream();
            byte[] buf = new byte[256];
            int n;
            while ((n = in.read(buf)) > 0) leido.write(buf, 0, n);
            return leido.toString();
        } catch (Exception e) {
            return null;
        }
    }

    // ---- Métodos que llama Rust por JNI ----

    /** Lo que ha llegado desde la última vez, una ruta por línea (con «A» o «E» delante). */
    public String tomarPendientes() {
        synchronized (pendientes) {
            String r = String.join("\n", pendientes);
            pendientes.clear();
            return r;
        }
    }

    /** ¿Se ha pulsado «Cancelar» en la notificación? (se lee una vez) */
    public boolean cancelacionPedida() {
        boolean r = cancelar;
        cancelar = false;
        return r;
    }

    public String carpetaDatos() {
        return getFilesDir().getPath();
    }

    public float escalaLetra() {
        return getResources().getConfiguration().fontScale;
    }

    public boolean tieneAccesoTotal() {
        if (Build.VERSION.SDK_INT >= 30) return Environment.isExternalStorageManager();
        return checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED;
    }

    public void pedirAccesoTotal() {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT >= 30) {
                try {
                    startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                            Uri.parse("package:" + getPackageName())));
                } catch (Exception e) {
                    startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
                }
            } else {
                requestPermissions(new String[] {Manifest.permission.READ_EXTERNAL_STORAGE,
                        Manifest.permission.WRITE_EXTERNAL_STORAGE}, 2);
            }
        });
    }

    /** Abre una dirección web o un EPUB con el lector que tenga el móvil. */
    public void abrir(String ruta) {
        runOnUiThread(() -> {
            try {
                Intent i = new Intent(Intent.ACTION_VIEW);
                if (ruta.startsWith("https://")) {
                    i.setData(Uri.parse(ruta));
                } else {
                    i.setDataAndType(ProveedorArchivos.uri(this, new File(ruta)), "application/epub+zip");
                    i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                }
                startActivity(Intent.createChooser(i, null));
            } catch (Exception ignorada) { }
        });
    }

    /**
     * Abre la carpeta de un archivo. Primero con el gestor de archivos que tenga el usuario (Material Files y otros
     * aceptan la ruta en «org.openintents.extra.ABSOLUTE_PATH»); si no hay ninguno, con «Archivos» de Android. Si
     * tampoco (Xiaomi, por ejemplo, lo esconde), se abre el gestor de archivos del móvil y se avisa de en qué carpeta
     * están los EPUB.
     */
    public void mostrarCarpeta(String ruta, String aviso) {
        runOnUiThread(() -> {
            File carpeta = new File(ruta).getParentFile();
            if (carpeta == null) return;
            if (abrirConGestor(carpeta) || abrirEnArchivos(carpeta)) return;
            if (Build.VERSION.SDK_INT >= 29) {
                try {
                    Intent i = Intent.makeMainSelectorActivity(Intent.ACTION_MAIN, Intent.CATEGORY_APP_FILES);
                    i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    startActivity(i);
                } catch (ActivityNotFoundException | SecurityException e) {
                    Log.w(ETIQUETA, "no hay gestor de archivos", e);
                }
            }
            Toast.makeText(this, aviso, Toast.LENGTH_LONG).show();
        });
    }

    /** Pide «abrir una carpeta» solo con su tipo y la ruta aparte: así la entienden los gestores de archivos. */
    private boolean abrirConGestor(File carpeta) {
        Intent i = new Intent(Intent.ACTION_VIEW);
        i.setType("inode/directory");
        i.putExtra("org.openintents.extra.ABSOLUTE_PATH", carpeta.getPath());
        try {
            startActivity(i);
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            Log.w(ETIQUETA, "ningún gestor de archivos abre carpetas", e);
            return false;
        }
    }

    private boolean abrirEnArchivos(File carpeta) {
        // Identificador de la carpeta para el proveedor del almacenamiento: «primary:Download/Libros» o, en la
        // tarjeta SD, «1A2B-3C4D:Libros»
        // La ruta de verdad: «/sdcard/…» es un enlace a «/storage/emulated/0/…»
        String ruta;
        try {
            ruta = carpeta.getCanonicalPath();
        } catch (java.io.IOException e) {
            ruta = carpeta.getPath();
        }
        String raiz = Environment.getExternalStorageDirectory().getPath();
        if (ruta.equals("/sdcard") || ruta.startsWith("/sdcard/")) ruta = raiz + ruta.substring("/sdcard".length());
        String id;
        if (ruta.equals(raiz) || ruta.startsWith(raiz + "/")) {
            id = "primary:" + ruta.substring(raiz.length()).replaceFirst("^/", "");
        } else if (ruta.startsWith("/storage/")) {
            String resto = ruta.substring("/storage/".length());
            int barra = resto.indexOf('/');
            id = barra < 0 ? resto + ":" : resto.substring(0, barra) + ":" + resto.substring(barra + 1);
        } else {
            return false;
        }
        Uri uri = DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", id);
        // Sin paquete, lo que el móvil tenga para carpetas; después, «Archivos» de Google y el de Android por su nombre
        String[] paquetes = { null, "com.google.android.documentsui", "com.android.documentsui" };
        for (String paquete : paquetes) {
            Intent i = new Intent(Intent.ACTION_VIEW);
            i.setDataAndType(uri, DocumentsContract.Document.MIME_TYPE_DIR);
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            if (paquete != null) i.setPackage(paquete);
            try {
                startActivity(i);
                return true;
            } catch (ActivityNotFoundException | SecurityException e) {
                Log.w(ETIQUETA, "no se puede abrir la carpeta con " + paquete, e);
            }
        }
        return false;
    }

    public void copiar(String texto) {
        runOnUiThread(() -> {
            ClipboardManager cm = getSystemService(ClipboardManager.class);
            if (cm != null) cm.setPrimaryClip(ClipData.newPlainText("pdf->epub", texto));
        });
    }

    /** Botón de apagado: cierra la app y la quita de «Recientes». */
    public void salir() {
        runOnUiThread(this::finishAndRemoveTask);
    }

    /** «En segundo plano»: la app se va al fondo y solo se ven las notificaciones. */
    public void aSegundoPlano() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    public void empezarServicio(String canal, String cancelar, String titulo) {
        ServicioConversion.empezar(this, canal, cancelar, titulo);
    }

    public void progreso(String titulo, String texto, int milesimas) {
        ServicioConversion.progreso(this, titulo, texto, milesimas);
    }

    // ---- Actualizaciones (solo la variante de GitHub: la de Google Play se actualiza por Play) ----

    /** ¿Puede esta app abrir el instalador de Android? («Instalar apps desconocidas», desde Android 8) */
    public boolean puedeInstalarApks() {
        return Build.VERSION.SDK_INT < 26 || getPackageManager().canRequestPackageInstalls();
    }

    /** Abre los ajustes de «Instalar apps desconocidas» de esta app. */
    public void pedirPermisoInstalar() {
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                        Uri.parse("package:" + getPackageName())));
            } catch (Exception e) {
                Log.w(ETIQUETA, "no se pueden abrir los ajustes de instalar apps", e);
            }
        });
    }

    /**
     * Abre el instalador de Android con el APK nuevo, ya descargado y comprobado (suma SHA-256 y firma minisign) por
     * Rust. Android comprueba además que esté firmado con la misma clave que la app instalada.
     */
    public void instalarApk(String ruta) {
        runOnUiThread(() -> {
            try {
                Intent i = new Intent(Intent.ACTION_VIEW);
                i.setDataAndType(ProveedorArchivos.uriApk(this, new File(ruta)), "application/vnd.android.package-archive");
                i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                startActivity(i);
            } catch (Exception e) {
                Log.w(ETIQUETA, "no se puede abrir el instalador", e);
            }
        });
    }

    /** Fin de la tanda: quita la notificación de progreso y pone la del final (al tocarla abre el EPUB, si es uno). */
    public void terminar(String canal, String titulo, String texto, String epub) {
        ServicioConversion.terminar(this, canal, titulo, texto, epub);
        synchronized (copias) {
            for (File f : copias) f.delete();
            copias.clear();
        }
    }

    // ---- El proceso aislado (Aislado.java) ----

    private static final AtomicInteger AISLADOS = new AtomicInteger();
    private static final Map<Integer, ServiceConnection> CONEXIONES = new ConcurrentHashMap<>();

    /**
     * Lanza un proceso aislado nuevo y le da el socket, el PDF y, si det no es -1, los tres archivos del OCR. Espera
     * hasta que arranca (como mucho 20 s). Devuelve con qué soltarlo, o -1 si no se puede. Los descriptores siguen
     * siendo de Rust: aquí se copian.
     */
    public int lanzarAislado(int canal, int pdf, int det, int rec, int dict) {
        int id = AISLADOS.incrementAndGet();
        Context c = getApplicationContext();
        CountDownLatch listo = new CountDownLatch(1);
        IBinder[] binder = new IBinder[1];
        ServiceConnection conexion = new ServiceConnection() {
            @Override public void onServiceConnected(ComponentName n, IBinder b) { binder[0] = b; listo.countDown(); }
            @Override public void onServiceDisconnected(ComponentName n) {}
        };
        Intent intent = new Intent(c, Aislado.class);
        ArrayList<ParcelFileDescriptor> copias = new ArrayList<>();
        Parcel datos = Parcel.obtain();
        try {
            // Desde Android 10, un proceso distinto para cada uno aunque se lean varios a la vez
            boolean ok = Build.VERSION.SDK_INT >= 29
                    ? c.bindIsolatedService(intent, Context.BIND_AUTO_CREATE, "pdf" + id, getMainExecutor(), conexion)
                    : c.bindService(intent, conexion, Context.BIND_AUTO_CREATE);
            CONEXIONES.put(id, conexion);
            if (!ok || !listo.await(20, TimeUnit.SECONDS)) throw new Exception("el proceso aislado no arranca");
            for (int fd : new int[] {canal, pdf}) copias.add(ParcelFileDescriptor.fromFd(fd));
            if (det >= 0) for (int fd : new int[] {det, rec, dict}) copias.add(ParcelFileDescriptor.fromFd(fd));
            datos.writeFileDescriptor(copias.get(0).getFileDescriptor());
            datos.writeFileDescriptor(copias.get(1).getFileDescriptor());
            datos.writeInt(det >= 0 ? 1 : 0);
            for (int i = 2; i < copias.size(); i++) datos.writeFileDescriptor(copias.get(i).getFileDescriptor());
            // Sin esperar respuesta: el libro llega por el socket
            binder[0].transact(Aislado.LEER, datos, null, IBinder.FLAG_ONEWAY);
            return id;
        } catch (Exception e) {
            Log.w(ETIQUETA, "no se puede lanzar el proceso aislado", e);
            soltarAislado(id);
            return -1;
        } finally {
            datos.recycle();
            for (ParcelFileDescriptor p : copias) {
                try { p.close(); } catch (Exception e) { /* ya cerrado */ }
            }
        }
    }

    /** Suelta el proceso aislado: Android lo cierra, aunque esté ocupado. */
    public void soltarAislado(int id) {
        ServiceConnection c = CONEXIONES.remove(id);
        if (c == null) return;
        try {
            getApplicationContext().unbindService(c);
        } catch (Exception e) {
            Log.w(ETIQUETA, "no se puede soltar el proceso aislado", e);
        }
    }
}
