package io.github.danimagan.prototipoaislado;

import android.app.Activity;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;
import android.os.ParcelFileDescriptor;
import android.util.Log;
import android.widget.TextView;
import java.io.File;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/** Abre el PDF y el modelo (la app sí puede), se los pasa al servicio aislado y escribe el resultado en el log. */
public class MainActivity extends Activity {
    private static final String CARPETA = "/sdcard/Download/prueba-aislado/";
    private volatile IBinder binder;
    private final CountDownLatch conectado = new CountDownLatch(1);
    private final ServiceConnection conexion = new ServiceConnection() {
        @Override public void onServiceConnected(ComponentName n, IBinder b) { binder = b; conectado.countDown(); }
        @Override public void onServiceDisconnected(ComponentName n) { Log.i("PROTO", "servicio desconectado"); }
    };

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        TextView t = new TextView(this);
        setContentView(t);
        bindService(new Intent(this, Aislado.class), conexion, Context.BIND_AUTO_CREATE);
        new Thread(() -> {
            String r;
            try {
                if (!conectado.await(20, TimeUnit.SECONDS)) throw new Exception("el servicio no arranca");
                Parcel d = Parcel.obtain(), resp = Parcel.obtain();
                d.writeFileDescriptor(ParcelFileDescriptor.open(new File(CARPETA + "quijote-escaneado.pdf"), ParcelFileDescriptor.MODE_READ_ONLY).getFileDescriptor());
                d.writeFileDescriptor(ParcelFileDescriptor.open(new File(CARPETA + "det.onnx"), ParcelFileDescriptor.MODE_READ_ONLY).getFileDescriptor());
                d.writeString(CARPETA + "secreto.txt");
                binder.transact(1, d, resp, 0);
                r = resp.readString();
            } catch (Exception e) {
                r = "ERROR: " + e;
            }
            for (String l : r.split("\n")) Log.i("PROTO", l);
            final String texto = r;
            runOnUiThread(() -> t.setText(texto));
            // Que se cuelgue, y soltarlo: ¿lo cierra Android?
            try {
                binder.transact(2, Parcel.obtain(), null, IBinder.FLAG_ONEWAY);
                Thread.sleep(3000);
                Log.i("PROTO", "colgado: suelto el servicio");
                unbindService(conexion);
                Log.i("PROTO", "suelto");
            } catch (Exception e) {
                Log.i("PROTO", "ERROR al colgar: " + e);
            }
        }).start();
    }
}
