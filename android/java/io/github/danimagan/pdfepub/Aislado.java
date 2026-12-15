package io.github.danimagan.pdfepub;

import android.app.Service;
import android.content.Intent;
import android.os.Binder;
import android.os.IBinder;
import android.os.Parcel;
import android.util.Log;

/**
 * El proceso aislado en el que se lee cada PDF (android:isolatedProcess en el manifiesto): otro usuario, sin permisos,
 * sin red y sin acceso a los archivos, uno nuevo para cada PDF. La app (MainActivity.lanzarAislado) le da abiertos el
 * PDF, los modelos del OCR y un socket por el que hablan; la parte en Rust se encierra además con seccomp, lee el PDF
 * y devuelve el libro por el socket. Android cierra el proceso en cuanto la app lo suelta, aunque esté ocupado.
 */
public class Aislado extends Service {
    static final int LEER = 1;
    private static boolean usado = false;

    static {
        // Antes de encerrarse: PDFium y ONNX Runtime ya cargados, y la parte en Rust
        for (String b : new String[] {"pdfium", "onnxruntime"}) {
            try {
                System.loadLibrary(b);
            } catch (UnsatisfiedLinkError e) {
                Log.w("pdf-epub", "el proceso aislado no carga " + b);
            }
        }
        System.loadLibrary("pdfepub");
    }

    /** En Rust (android.rs): el socket, el PDF y los tres archivos del OCR (-1 si no los hay). No vuelve hasta acabar. */
    private static native void leer(int canal, int pdf, int det, int rec, int dict);

    @Override
    public IBinder onBind(Intent intent) {
        return new Binder() {
            @Override
            protected boolean onTransact(int codigo, Parcel datos, Parcel respuesta, int flags) {
                if (codigo != LEER) return false;
                // Un PDF por proceso
                synchronized (Aislado.class) {
                    if (usado) return false;
                    usado = true;
                }
                int canal = datos.readFileDescriptor().detachFd();
                int pdf = datos.readFileDescriptor().detachFd();
                int det = -1, rec = -1, dict = -1;
                if (datos.readInt() == 1) {
                    det = datos.readFileDescriptor().detachFd();
                    rec = datos.readFileDescriptor().detachFd();
                    dict = datos.readFileDescriptor().detachFd();
                }
                leer(canal, pdf, det, rec, dict);
                return true;
            }
        };
    }
}
