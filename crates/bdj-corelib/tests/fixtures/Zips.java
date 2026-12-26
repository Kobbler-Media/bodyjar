package fix;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.util.Enumeration;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.zip.CRC32;
import java.util.zip.Inflater;
import java.util.zip.InflaterInputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipInputStream;

public class Zips {
    /** dir/, dir/a.txt (stored, with a comment) and big.txt (deflated). */
    private static final String ARCHIVE = "504b0304140000000000a3204350000000000000000000000000040000006469722f504b0304140000000000a3204350"
            + "8ea373240c0000000c000000090000006469722f612e74787468656c6c6f2073746f726564504b0304140000000800a3"
            + "204350fbb8342f2600000060090000070000006269672e7478744b4c4a4e494d4bcf481ca547c361341d8ce683d17260"
            + "b41c182d0746cb81d17220851af90000504b01021400140000000000a320435000000000000000000000000004000000"
            + "00000000000000008001000000006469722f504b01021400140000000000a32043508ea373240c0000000c0000000900"
            + "000004000000000000008001220000006469722f612e7478746e6f7465504b01021400140000000800a3204350fbb834"
            + "2f26000000600900000700000000000000000000008001550000006269672e747874504b05060000000003000300a200"
            + "0000a00000000000";
    /** One deflated entry whose sizes follow it. */
    private static final String STREAMED = "504b0304140008000800a320435000000000000000000000000005000000732e7478742b2e294a4dcc4d4d5128466700"
            + "00504b070824e4038b0e0000001a000000504b01021400140008000800a320435024e4038b0e0000001a000000050000"
            + "000000000000000000800100000000732e747874504b0506000000000100010033000000410000000000";
    /** "inflate me " twenty times, in zlib framing. */
    private static final String DEFLATED = "789ccbcc4bcb492c4955c84d55c81c6e4c0055244f25";

    private static byte[] hex(String s) {
        byte[] out = new byte[s.length() / 2];
        for (int i = 0; i < out.length; i++) {
            out[i] = (byte) Integer.parseInt(s.substring(2 * i, 2 * i + 2), 16);
        }
        return out;
    }

    private static File archive(String name) throws Exception {
        File d = new File(System.getProperty("fixture.base"), "zips");
        d.mkdirs();
        File f = new File(d, name);
        FileOutputStream out = new FileOutputStream(f);
        out.write(hex(ARCHIVE));
        out.close();
        return f;
    }

    private static String read(InputStream in) throws Exception {
        StringBuffer out = new StringBuffer();
        byte[] b = new byte[700];
        for (int n = in.read(b); n != -1; n = in.read(b)) {
            out.append(new String(b, 0, n, "ISO-8859-1"));
        }
        return out.length() < 40 ? out.toString() : out.length() + ":" + out.toString().hashCode();
    }

    private static String describe(ZipEntry e) {
        return Fix.of(e, e.isDirectory(), e.getMethod(), e.getSize(), e.getCompressedSize(), e.getCrc(), e.getTime(),
                e.getComment(), e.getExtra() == null);
    }

    static String files() throws Exception {
        ZipFile z = new ZipFile(archive("a.zip"));
        StringBuffer out = new StringBuffer();
        for (Enumeration e = z.entries(); e.hasMoreElements();) {
            ZipEntry entry = (ZipEntry) e.nextElement();
            out.append(describe(entry)).append(' ').append(read(z.getInputStream(entry))).append(';');
        }
        InputStream big = z.getInputStream(z.getEntry("big.txt"));
        String skipped = Fix.of(big.skip(8), big.read(), big.skip(5000), big.read());
        String lookups = Fix.of(z.size(), z.getEntry("dir"), z.getEntry("none"), z.getInputStream(new ZipEntry("none")),
                new File(z.getName()).getName());
        z.close();
        return Fix.of(out, skipped, lookups, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return z.getEntry("dir/");
            }
        }));
    }

    static String jars() throws Exception {
        JarFile j = new JarFile(archive("b.jar"));
        return Fix.of(j.getJarEntry("dir/a.txt"), read(j.getInputStream(j.getJarEntry("dir/a.txt"))),
                j.getJarEntry("none"), j.entries().nextElement() instanceof JarEntry, JarFile.MANIFEST_NAME);
    }

    static String broken() throws Exception {
        File f = new File(archive("c.zip").getParentFile(), "bad.zip");
        FileOutputStream out = new FileOutputStream(f);
        out.write(new byte[50]);
        out.close();
        byte[] corrupt = hex(ARCHIVE);
        corrupt[4 + corrupt.length / 4] ^= 1;
        return Fix.of(Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new ZipFile(f);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new ZipFile(new File(f.getParentFile(), "missing.zip")) == null;
            }
        }).startsWith("java."), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return read(new InflaterInputStream(new ByteArrayInputStream(new byte[] {1, 2, 3, 4})));
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return read(new InflaterInputStream(new ByteArrayInputStream(hex(DEFLATED), 0, 9)));
            }
        }));
    }

    static String streams() throws Exception {
        StringBuffer out = new StringBuffer();
        String[] archives = {ARCHIVE, STREAMED};
        for (int i = 0; i < archives.length; i++) {
            ZipInputStream z = new ZipInputStream(new ByteArrayInputStream(hex(archives[i])));
            for (ZipEntry e = z.getNextEntry(); e != null; e = z.getNextEntry()) {
                out.append(e).append(' ').append(z.available()).append(' ').append(read(z)).append(' ')
                        .append(z.available()).append(' ').append(e.getSize()).append(' ').append(e.getCrc())
                        .append(';');
            }
        }
        ZipInputStream skipping = new ZipInputStream(new ByteArrayInputStream(hex(ARCHIVE)));
        skipping.getNextEntry();
        skipping.getNextEntry();
        return Fix.of(out, skipping.getNextEntry(), (char) skipping.read(), skipping.getNextEntry());
    }

    static String inflater() throws Exception {
        byte[] data = hex(DEFLATED);
        Inflater inf = new Inflater();
        StringBuffer out = new StringBuffer();
        byte[] part = new byte[64];
        int fed = 0;
        while (!inf.finished()) {
            if (inf.needsInput() && fed < data.length) {
                int n = Math.min(7, data.length - fed);
                inf.setInput(data, fed, n);
                fed += n;
            }
            out.append(new String(part, 0, inf.inflate(part), "US-ASCII"));
        }
        String done = Fix.of(out, inf.getTotalIn(), inf.getTotalOut(), inf.getRemaining(), inf.needsDictionary());
        inf.reset();
        inf.setInput(data);
        String again = Fix.of(inf.inflate(new byte[5]), inf.finished(), inf.getTotalOut());
        inf.end();
        return Fix.of(done, again);
    }

    static String crc() {
        CRC32 c = new CRC32();
        c.update("123456789".getBytes());
        long all = c.getValue();
        c.reset();
        c.update("x123456789".getBytes(), 1, 4);
        c.update('5');
        c.update("6789".getBytes());
        return Fix.of(all, c.getValue() == all);
    }
}
