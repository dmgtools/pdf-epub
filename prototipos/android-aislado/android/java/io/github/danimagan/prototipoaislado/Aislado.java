package io.github.danimagan.prototipoaislado;

import android.app.Service;
import android.content.Intent;
import android.os.Binder;
import android.os.IBinder;
import android.os.Parcel;
import android.os.ParcelFileDescriptor;

/** El servicio aislado: recibe el PDF y un modelo por descriptores y devuelve lo que ha podido hacer. */
public class Aislado extends Service {
    static { System.loadLibrary("protoaislado"); }

    static native String trabajar(int pdf, int det, String secreto);
    static native void colgarse();

    @Override
    public IBinder onBind(Intent intent) {
        return new Binder() {
            @Override
            protected boolean onTransact(int codigo, Parcel datos, Parcel respuesta, int flags) {
                if (codigo == 1) {
                    ParcelFileDescriptor pdf = datos.readFileDescriptor();
                    ParcelFileDescriptor det = datos.readFileDescriptor();
                    String secreto = datos.readString();
                    respuesta.writeString(trabajar(pdf.detachFd(), det.detachFd(), secreto));
                    return true;
                }
                if (codigo == 2) {
                    colgarse();
                    return true;
                }
                return false;
            }
        };
    }
}
