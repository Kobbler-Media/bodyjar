package services;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.storage.StorageManager;
import org.bluray.vfs.VirtualFileSystem;

/** Reads a disc served over HTTP while writing to local storage. */
public class BdliveXlet implements Xlet {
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

    static String join(String[] names) {
        if (names == null) {
            return "null";
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < names.length; i++) {
            if (i > 0) {
                sb.append(',');
            }
            sb.append(names[i]);
        }
        return sb.toString();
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
            try (FileInputStream fis = new FileInputStream("/BDMV/index.bdmv")) {
                byte[] buf = new byte[64];
                int n = fis.read(buf);
                print("bl:disc-read:" + n + ":" + sum(buf, n));
            }
            VirtualFileSystem vfs = VirtualFileSystem.getInstance();
            print("bl:disc-list:" + join(vfs.listBdFiles("/BDMV", true)));
            print("bl:disc-delete:" + new File("/BDMV/index.bdmv").delete());
            print("bl:local-root:" + StorageManager.getLocalStoragePath());
            try (FileOutputStream fos = new FileOutputStream("/LOCAL/cache.bin")) {
                fos.write(new byte[] { 4, 5, 6 });
            }
            try (FileInputStream fis = new FileInputStream("/LOCAL/cache.bin")) {
                byte[] buf = new byte[16];
                int n = fis.read(buf);
                print("bl:local-roundtrip:" + n + ":" + sum(buf, n));
            }
            try (FileOutputStream fos = new FileOutputStream("/BDMV/extra.txt")) {
                fos.write(new byte[] { 0 });
            }
            print("bl:merged-list:" + join(vfs.listBdFiles("/BDMV", false)));
            try (FileInputStream fis = new FileInputStream("/BDMV/index.bdmv")) {
                byte[] buf = new byte[64];
                int n = fis.read(buf);
                print("bl:disc-intact:" + n + ":" + sum(buf, n));
            }
            print("bl:vp:" + vfs.setVirtualPackage("/LOCAL/vp", true));
        } catch (IOException e) {
            print("bl:caught-io:" + e.getClass().getName());
        } catch (RuntimeException e) {
            print("bl:caught-runtime:" + e.getClass().getName());
        }
        print("bl:done");
    }
}