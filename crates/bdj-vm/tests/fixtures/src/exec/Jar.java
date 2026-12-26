package exec;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;

// Reads a jar as a plain file. The JDK and the VM serve the same bytes at JAR_PATH.
public class Jar {

    public static final String JAR_PATH = "/tmp/bodyjar-jar-test/00001.jar";

    public static final String MISSING_PATH = "/tmp/bodyjar-jar-test/nope-00002.jar";

    public static final String ROUNDTRIP_PATH = "/tmp/bodyjar-jar-test/roundtrip.jar";

    public static int jarSurface() {
        int r = 0;
        try {
            r = jarSurfaceInner();
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    static int jarSurfaceInner() throws IOException {
        int r = 0;
        File j = new File(JAR_PATH);
        if (j.exists()) r |= 1;
        if (j.isFile()) r |= 2;
        if (!j.isDirectory()) r |= 4;

        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        FileInputStream in = new FileInputStream(JAR_PATH);
        byte[] chunk = new byte[64];
        int n;
        while ((n = in.read(chunk)) > 0) {
            buf.write(chunk, 0, n);
        }
        in.close();
        byte[] all = buf.toByteArray();
        if (all.length == j.length()) r |= 8;
        if (all.length > 4 && all[0] == 'P' && all[1] == 'K' && all[2] == 3 && all[3] == 4) r |= 16;
        if (all.length >= 22 && all[all.length - 22] == 'P' && all[all.length - 21] == 'K'
                && all[all.length - 20] == 5 && all[all.length - 19] == 6) r |= 32;
        // A literal array: the VM's String has no getBytes.
        if (contains(all, new byte[] { 'm', 'e', 'n', 'u', '.', 'b', 'i', 'n' })) r |= 64;

        FileOutputStream out = new FileOutputStream(ROUNDTRIP_PATH);
        out.write(all);
        out.close();
        FileInputStream back = new FileInputStream(ROUNDTRIP_PATH);
        ByteArrayOutputStream buf2 = new ByteArrayOutputStream();
        while ((n = back.read(chunk)) > 0) {
            buf2.write(chunk, 0, n);
        }
        back.close();
        if (buf2.size() == all.length) r |= 128;

        File m = new File(MISSING_PATH);
        if (!m.exists()) r |= 256;
        if (m.length() == 0 && !m.isFile()) r |= 512;
        return r;
    }

    public static int faultJarMissing() throws IOException {
        FileInputStream in = new FileInputStream(MISSING_PATH);
        in.close();
        return 0;
    }

    static boolean contains(byte[] hay, byte[] needle) {
        if (needle.length > hay.length) return false;
        outer:
        for (int i = 0; i + needle.length <= hay.length; i++) {
            for (int k = 0; k < needle.length; k++) {
                if (hay[i + k] != needle[k]) continue outer;
            }
            return true;
        }
        return false;
    }
}