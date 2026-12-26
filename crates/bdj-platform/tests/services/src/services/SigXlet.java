package services;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.security.Permission;

import javax.tv.media.MediaSelectPermission;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.storage.StorageManager;
import org.bluray.system.RegisterAccess;
import org.bodyjar.AppContext;

/** Checks permissions and both storage roots and prints each outcome. */
public class SigXlet implements Xlet {

    private static final Permission GATED =
        new MediaSelectPermission("/MediaSelect/1", "");

    private XletContext ctx;

    public static void print(String s) {
        System.out.println(s);
    }

    static int sum(byte[] buf, int n) {
        int s = 0;
        for (int i = 0; i < n; i++) {
            s += buf[i];
        }
        return s;
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean unconditional) {
    }

    public void startXlet() throws XletStateChangeException {
        try {
            print("sg:psr31:" + Integer.toHexString(
                RegisterAccess.getInstance().getPSR(31)));
            try {
                ((AppContext) ctx).checkPermission(GATED);
                print("sg:permission:granted");
            } catch (SecurityException e) {
                print("sg:permission:denied:" + e.getMessage());
            }
            try {
                print("sg:root-local:" + StorageManager.getLocalStoragePath());
                roundtrip("/LOCAL/sig.dat");
            } catch (Throwable t) {
                line("sg:root-local", t);
            }
            try {
                print("sg:root-persistent:" + StorageManager.getPersistentStoragePath());
                roundtrip("/PERSISTENT/sig.dat");
            } catch (Throwable t) {
                line("sg:root-persistent", t);
            }
        } catch (RuntimeException e) {
            print("sg:caught-runtime:" + e.getClass().getName());
        }
        print("sg:done");
    }

    private static void line(String tag, Throwable t) {
        print(tag + ":" + t.getClass().getName() + ":" + t.getMessage());
    }

    private static void roundtrip(String path) throws IOException {
        try (FileOutputStream fos = new FileOutputStream(path)) {
            fos.write(new byte[] { 6, 7 });
        }
        try (FileInputStream fis = new FileInputStream(path)) {
            byte[] buf = new byte[16];
            int n = fis.read(buf);
            print("sg:" + (path.startsWith("/LOCAL") ? "local" : "persistent")
                + "-roundtrip:" + n + ":" + sum(buf, n));
        }
        new File(path).delete();
    }
}