package services;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.storage.StorageManager;

/** Exercises local storage, persistent storage, path checks and the read-only disc. */
public class StoreXlet implements Xlet {
    private XletContext ctx;

    public static void print(String s) {
        System.out.println(s);
    }

    public static void line(String tag, Throwable t) {
        print(tag + ":" + t.getClass().getName() + ":" + t.getMessage());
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

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }

    public void startXlet() throws XletStateChangeException {
        try {
            print("st:root-local:" + StorageManager.getLocalStoragePath());
            try (FileOutputStream fos = new FileOutputStream("/LOCAL/note.txt")) {
                fos.write(new byte[] { 1, 2, 3 });
            }
            try (FileInputStream fis = new FileInputStream("/LOCAL/note.txt")) {
                byte[] buf = new byte[16];
                int n = fis.read(buf);
                print("st:local-roundtrip:" + n + ":" + sum(buf, n)
                        + ":" + new File("/LOCAL/note.txt").delete());
            }
            try {
                print("st:root-persistent:" + StorageManager.getPersistentStoragePath());
                org.dvb.io.persistent.File pf =
                        new org.dvb.io.persistent.File("data.bin");
                print("st:persist-path:" + pf.getPath());
                try (FileOutputStream fos = new FileOutputStream(pf)) {
                    fos.write(new byte[] { 9, 8, 7 });
                }
                try (FileInputStream fis = new FileInputStream(pf)) {
                    byte[] buf = new byte[16];
                    int n = fis.read(buf);
                    print("st:persist-roundtrip:" + n + ":" + sum(buf, n));
                }
            } catch (Throwable t) {
                line("st:root-persistent", t);
            }
            policy_legs();
            try (FileInputStream fis = new FileInputStream("/BDMV/index.bdmv")) {
                byte[] buf = new byte[64];
                int n = fis.read(buf);
                print("st:disc-read:" + n + ":" + sum(buf, n));
            }
            print("st:disc-delete:" + new File("/BDMV/index.bdmv").delete());
        } catch (IOException e) {
            line("st:caught-io", e);
        } catch (RuntimeException e) {
            line("st:caught-runtime", e);
        }
        print("st:done");
    }

    private void policy_legs() {
        try {
            new org.dvb.io.persistent.File("../escape");
            print("st:path-escape:no-throw");
        } catch (IllegalArgumentException e) {
            print("st:path-escape:iae");
        } catch (Throwable t) {
            line("st:path-escape", t);
        }
        try {
            new org.dvb.io.persistent.File("/absolute");
            print("st:path-absolute:no-throw");
        } catch (IllegalArgumentException e) {
            print("st:path-absolute:iae");
        } catch (Throwable t) {
            line("st:path-absolute", t);
        }
        try {
            new org.dvb.io.persistent.File("");
            print("st:path-empty:no-throw");
        } catch (IllegalArgumentException e) {
            print("st:path-empty:iae");
        } catch (Throwable t) {
            line("st:path-empty", t);
        }
        try {
            org.dvb.io.persistent.File ok =
                    new org.dvb.io.persistent.File("a/./b.bin");
            print("st:path-clean:" + ok.getPath());
        } catch (Throwable t) {
            line("st:path-clean", t);
        }
    }
}