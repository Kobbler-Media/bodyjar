package fix;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Enumeration;
import java.util.jar.Attributes;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.jar.JarInputStream;
import java.util.jar.JarOutputStream;
import java.util.jar.Manifest;
import java.util.zip.Adler32;
import java.util.zip.CRC32;
import java.util.zip.CheckedInputStream;
import java.util.zip.CheckedOutputStream;
import java.util.zip.Deflater;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import java.util.zip.Inflater;
import java.util.zip.InflaterInputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import java.util.zip.ZipOutputStream;

/** Writing and reading compressed data. Packed bytes are not compared: the JDK's packer is another. */
public class Archives {
    private static byte[] sample() {
        byte[] b = new byte[5000];
        for (int i = 0; i < b.length; i++) {
            b[i] = (byte) (i * i / 100);
        }
        return b;
    }

    private static byte[] all(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] b = new byte[700];
        for (int n; (n = in.read(b)) != -1;) {
            out.write(b, 0, n);
        }
        return out.toByteArray();
    }

    private static boolean same(byte[] a, byte[] b) {
        return java.util.Arrays.equals(a, b);
    }

    private static String hex(byte[] b) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < b.length; i++) {
            out.append(Integer.toHexString(b[i] >> 4 & 15)).append(Integer.toHexString(b[i] & 15));
        }
        return out.toString();
    }

    static String checksums() throws Exception {
        Adler32 a = new Adler32();
        a.update(sample());
        long first = a.getValue();
        a.reset();
        a.update(1);
        a.update(sample(), 10, 20);
        CheckedOutputStream out = new CheckedOutputStream(new ByteArrayOutputStream(), new CRC32());
        out.write(sample());
        out.write(7);
        CheckedInputStream in = new CheckedInputStream(new ByteArrayInputStream(sample()), new CRC32());
        in.read();
        in.skip(100);
        in.read(new byte[50]);
        return first + " " + a.getValue() + " " + out.getChecksum().getValue() + " " + in.getChecksum().getValue();
    }

    static String deflater() throws Exception {
        String out = "";
        int[] levels = {-1, 0, 1, 9};
        for (int i = 0; i < levels.length; i++) {
            boolean nowrap = i % 2 == 1;
            Deflater d = new Deflater(levels[i], nowrap);
            d.setInput(sample());
            d.finish();
            byte[] packed = new byte[6000];
            int n = 0;
            while (!d.finished()) {
                n += d.deflate(packed, n, 100);
            }
            Inflater inf = new Inflater(nowrap);
            inf.setInput(packed, 0, n);
            byte[] back = new byte[5000];
            inf.inflate(back);
            out += same(back, sample()) + "" + (n < 5000 || levels[i] == 1) + d.getTotalIn() + (d.getTotalOut() == n) + inf.finished()
                    + (nowrap ? "" : d.getAdler() + "," + inf.getAdler()) + d.needsInput();
            d.reset();
            out += d.finished() + "" + d.getTotalIn() + " ";
            d.end();
            inf.end();
        }
        return out + Fix.thrown(new Fix.Step() {
            public Object run() {
                return new Deflater(10);
            }
        });
    }

    static String streams() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DeflaterOutputStream d = new DeflaterOutputStream(bytes);
        d.write(sample(), 0, 4000);
        d.write(sample(), 4000, 1000);
        d.close();
        boolean plain = same(all(new InflaterInputStream(new ByteArrayInputStream(bytes.toByteArray()))), sample());
        bytes.reset();
        for (int i = 0; i < 2; i++) {
            GZIPOutputStream g = new GZIPOutputStream(bytes);
            g.write(sample());
            g.finish();
            g.close();
        }
        final byte[] packed = bytes.toByteArray();
        GZIPInputStream in = new GZIPInputStream(new ByteArrayInputStream(packed));
        int length = all(in).length;
        packed[packed.length - 5] ^= 1;
        return plain + "" + length + in.read() + Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return all(new GZIPInputStream(new ByteArrayInputStream(packed)));
            }
        }) + Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new GZIPInputStream(new ByteArrayInputStream(new byte[20]));
            }
        });
    }

    private static byte[] zip() throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ZipOutputStream out = new ZipOutputStream(bytes);
        out.setComment("about");
        ZipEntry stored = new ZipEntry("dir/stored \u00e9.txt");
        stored.setMethod(ZipEntry.STORED);
        stored.setSize(3);
        CRC32 crc = new CRC32();
        crc.update("abc".getBytes());
        stored.setCrc(crc.getValue());
        stored.setTime(1000000000000L);
        stored.setComment("note");
        stored.setExtra(new byte[] {0x77, 0x77, 1, 0, 5});
        out.putNextEntry(stored);
        out.write("abc".getBytes());
        out.closeEntry();
        ZipEntry empty = new ZipEntry("dir/");
        empty.setMethod(ZipEntry.STORED);
        empty.setSize(0);
        empty.setCrc(0);
        empty.setTime(1000000000000L);
        out.putNextEntry(empty);
        out.close();
        return bytes.toByteArray();
    }

    static String storedBytes() throws Exception {
        return hex(zip());
    }

    static String zips() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        final ZipOutputStream out = new ZipOutputStream(bytes);
        out.setLevel(9);
        out.putNextEntry(new ZipEntry("a"));
        out.write(sample());
        ZipEntry b = new ZipEntry("b");
        out.putNextEntry(b);
        out.write(5);
        String text = Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                out.putNextEntry(new ZipEntry("a"));
                return null;
            }
        }) + Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                ZipEntry e = new ZipEntry("c");
                e.setMethod(ZipEntry.STORED);
                out.putNextEntry(e);
                return null;
            }
        });
        out.close();
        ZipInputStream in = new ZipInputStream(new ByteArrayInputStream(bytes.toByteArray()));
        for (ZipEntry e; (e = in.getNextEntry()) != null;) {
            byte[] content = all(in);
            text += e.getName() + e.getMethod() + e.getSize() + (e.getSize() == content.length) + e.getCrc() + ";";
        }
        return text + b.getSize() + same(sample(), sample());
    }

    static String jars() throws Exception {
        Manifest m = new Manifest();
        m.getMainAttributes().put(Attributes.Name.MANIFEST_VERSION, "1.0");
        m.getMainAttributes().putValue("Main-Class", "a.B");
        Attributes own = new Attributes();
        own.putValue("Sealed", "true");
        m.getEntries().put("x", own);
        File f = new File(System.getProperty("fixture.base"), "made.jar");
        JarOutputStream out = new JarOutputStream(new FileOutputStream(f), m);
        out.putNextEntry(new JarEntry("x"));
        out.write(1);
        out.close();
        JarFile jar = new JarFile(f);
        String text = jar.getManifest().equals(m) + jar.getJarEntry("x").getAttributes().getValue("sealed") + jar.size();
        for (Enumeration e = jar.entries(); e.hasMoreElements();) {
            text += ((ZipEntry) e.nextElement()).getName() + ",";
        }
        jar.close();
        JarInputStream in = new JarInputStream(new java.io.FileInputStream(f));
        text += in.getManifest().getMainAttributes().getValue("main-class") + in.getNextJarEntry() + in.read() + in.read()
                + in.getNextJarEntry();
        in.close();
        java.net.JarURLConnection c =
                (java.net.JarURLConnection) new java.net.URL("jar:" + f.toURI() + "!/x").openConnection();
        c.setUseCaches(false);
        text += c.getMainAttributes().getValue("Main-Class") + c.getAttributes().size() + c.getManifest().equals(m) + c.getInputStream().read()
                + new java.net.URL("jar:" + f.toURI() + "!/x").openConnection().getContentLength();
        f.delete();
        return text;
    }

    static String manifests() throws Exception {
        String text = "Manifest-Version: 1.0\r\nLong: 123456789 123456789 123456789 123456789 123456789 123456789 1234\r\n"
                + " 56789\r\n\r\nName: b\nK: \u00e9\nk2: \n\n\nName: a/\nK: v\n";
        Manifest m = new Manifest(new ByteArrayInputStream(text.getBytes("UTF-8")));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        m.write(out);
        Manifest again = new Manifest(new ByteArrayInputStream(out.toByteArray()));
        Attributes.Name name = new Attributes.Name("SEALED");
        return m.getMainAttributes().getValue("long") + m.getEntries().size() + m.getAttributes("a/").getValue("K")
                + m.getAttributes("b").size() + again.equals(m) + m.clone().equals(m) + out.toString("UTF-8")
                + name.equals(Attributes.Name.SEALED) + (name.hashCode() == Attributes.Name.SEALED.hashCode()) + name
                + Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new Manifest(new ByteArrayInputStream("nonsense\n".getBytes()));
                    }
                }).startsWith("java.io.IOException") + Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return new Attributes.Name("a b");
                    }
                });
    }
}
