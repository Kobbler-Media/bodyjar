package exec;

import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FilterInputStream;
import java.io.FilterOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InterruptedIOException;
import java.io.InvalidObjectException;
import java.io.ObjectStreamException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.Serializable;
import java.io.StringReader;
import java.io.StringWriter;
import java.io.UTFDataFormatException;

// java.io classes without the host file system, so the JDK and the VM give the same results.
public class Io {

    public static int baiSurface() {
        int r = 0;
        try {
            ByteArrayInputStream in = new ByteArrayInputStream(new byte[] { 7, 8, 9 });
            if (in.read() == 7) r |= 1;
            if (in.available() == 2) r |= 2;
            byte[] all = new byte[4];
            int n = in.read(all);
            if (n == 2 && all[0] == 8 && all[1] == 9 && all[2] == 0) r |= 4;
            if (in.read() == -1) r |= 8;
            if (in.skip(5) == 0) r |= 16;
            in.close();
            if (in.read() == -1) r |= 32;
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    public static int baoSurface() {
        int r = 0;
        try {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            out.write(255);
            out.write(new byte[] { 2, 3 });
            if (out.size() == 3) r |= 1;
            byte[] b = out.toByteArray();
            if (b.length == 3 && (b[0] & 0xFF) == 255 && b[1] == 2 && b[2] == 3) r |= 2;
            for (int i = 0; i < 10; i++) {
                out.write(65 + i);
            }
            if (out.size() == 13) r |= 4;
            out.reset();
            if (out.size() == 0) r |= 8;
            out.write(1);
            out.close();
            out.write(2);
            if (out.size() == 1 && out.toByteArray()[0] == 2) r |= 16;
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    public static int srSurface() {
        int r = 0;
        try {
            StringReader sr = new StringReader("h\u00e9llo");
            if (sr.read() == 'h') r |= 1;
            char[] buf = new char[4];
            int n = sr.read(buf, 0, 3);
            if (n == 3 && buf[0] == '\u00e9' && buf[1] == 'l' && buf[2] == 'l') r |= 2;
            if (sr.read() == 'o') r |= 4;
            if (sr.read() == -1) r |= 8;
            sr.close();
        } catch (IOException e) {
            return -1;
        }
        try {
            StringWriter sw = new StringWriter();
            sw.write("ab");
            sw.write('c');
            sw.append('d');
            if (sw.toString().equals("abcd")) r |= 16;
            char[] cb = new char[2];
            sw.write(new char[] { 'e', 'f', 'g' }, 1, 2);
            if (sw.toString().equals("abcdefg")) r |= 32;
            sw.flush();
            sw.close();
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    public static int dataSurface() {
        int r = 0;
        try {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            DataOutputStream dos = new DataOutputStream(bos);
            dos.writeInt(-1);
            dos.writeLong(Long.MIN_VALUE);
            dos.writeShort(-2);
            dos.writeByte((byte) 0xE0);
            dos.writeBoolean(true);
            dos.writeChar(65);
            dos.writeFloat(1.5f);
            dos.writeDouble(2.5);
            dos.flush();
            DataInputStream dis = new DataInputStream(
                new ByteArrayInputStream(bos.toByteArray()));
            if (dis.readInt() == -1) r |= 1;
            if (dis.readLong() == Long.MIN_VALUE) r |= 2;
            if (dis.readShort() == -2) r |= 4;
            if (dis.readUnsignedByte() == 224) r |= 8;
            if (dis.readBoolean()) r |= 16;
            if (dis.readChar() == 65) r |= 32;
            if (dis.readFloat() == 1.5f) r |= 64;
            if (dis.readDouble() == 2.5) r |= 128;
            if (dis.available() == 0) r |= 256;
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    public static int dataUtfBits() {
        int r = 0;
        try {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            DataOutputStream dos = new DataOutputStream(bos);
            dos.writeUTF("");
            dos.writeUTF("A");
            dos.writeUTF("\u00e9");
            dos.writeUTF("\u20ac");
            dos.writeUTF("\u0000");
            dos.writeUTF("\ud840\udc00");
            dos.writeUTF("mix\u00e9\u20ac");
            byte[] wire = bos.toByteArray();
            DataInputStream dis = new DataInputStream(new ByteArrayInputStream(wire));
            if (dis.readUTF().equals("")) r |= 1;
            if (dis.readUTF().equals("A")) r |= 2;
            if (dis.readUTF().equals("\u00e9")) r |= 4;
            if (dis.readUTF().equals("\u20ac")) r |= 8;
            if (dis.readUTF().equals("\u0000")) r |= 16;
            if (dis.readUTF().equals("\ud840\udc00")) r |= 32;
            if (dis.readUTF().equals("mix\u00e9\u20ac")) r |= 64;
            DataInputStream dis2 = new DataInputStream(
                new ByteArrayInputStream(new byte[] { 0, 6, (byte) 0xED, (byte) 0xA0,
                                                     (byte) 0x80, (byte) 0xED, (byte) 0xB0,
                                                     (byte) 0x80 }));
            if (dis2.readUTF().equals("\ud840\udc00")) r |= 128;
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    public static int bisSurface() {
        int r = 0;
        try {
            BufferedInputStream bis = new BufferedInputStream(
                new ByteArrayInputStream(new byte[] { 1, 2, 3, 4 }), 128);
            if (bis.read() == 1) r |= 1;
            if (bis.available() == 3) r |= 2;
            bis.mark(2);
            if (bis.read() == 2) r |= 4;
            bis.reset();
            if (bis.read() == 2) r |= 8;
            byte[] buf = new byte[2];
            if (bis.read(buf, 0, 2) == 2 && buf[0] == 3 && buf[1] == 4) r |= 16;
            if (bis.read() == -1) r |= 32;
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    // A buffer of 4 over 8 bytes makes fill() move the mark to position 0.
    public static int bisCompact() {
        int r = 0;
        try {
            BufferedInputStream bis = new BufferedInputStream(
                new ByteArrayInputStream(new byte[] { 1, 2, 3, 4, 5, 6, 7, 8 }), 4);
            if (bis.read() == 1) r |= 1;
            bis.mark(4);
            if (bis.read() == 2) r |= 2;
            if (bis.read() == 3) r |= 4;
            if (bis.read() == 4) r |= 8;
            if (bis.read() == 5) r |= 16;
            bis.reset();
            if (bis.read() == 2) r |= 32;
            if (bis.read() == 3) r |= 64;
            if (bis.read() == 4) r |= 128;
            if (bis.read() == 5) r |= 256;
            if (bis.read() == 6) r |= 512;
            if (bis.read() == 7) r |= 1024;
            if (bis.read() == 8) r |= 2048;
            if (bis.read() == -1) r |= 4096;
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    public static int bosSurface() {
        int r = 0;
        try {
            ByteArrayOutputStream inner = new ByteArrayOutputStream();
            BufferedOutputStream bos = new BufferedOutputStream(inner, 8);
            bos.write('a');
            bos.write('b');
            bos.flush();
            bos.write('c');
            bos.flush();
            if (inner.size() == 3) r |= 1;
            byte[] b = inner.toByteArray();
            if (b[0] == 'a' && b[1] == 'b' && b[2] == 'c') r |= 2;
            bos.write('d');
            bos.close();
            if (inner.size() == 4) r |= 4;
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    public static int psSurface() {
        int r = 0;
        {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            PrintStream ps = new PrintStream(bos);
            ps.println("hi");
            ps.println(42);
            ps.println(1.5f);
            ps.println(true);
            ps.print('x');
            ps.flush();
            byte[] w = bos.toByteArray();
            byte[] want = { 'h', 'i', '\n', '4', '2', '\n', '1', '.', '5',
                            '\n', 't', 'r', 'u', 'e', '\n', 'x' };
            if (w.length == want.length) {
                boolean same = true;
                for (int i = 0; i < w.length; i++) {
                    if (w[i] != want[i]) same = false;
                }
                if (same) r |= 1;
            }
            bos.reset();
            ps.println("\u00e9");
            byte[] b = bos.toByteArray();
            if (b.length == 3 && (b[0] & 0xFF) == 0xC3 && (b[1] & 0xFF) == 0xA9) r |= 2;
            bos.reset();
            ps.close();
            ps.println("gone");
            if (bos.size() == 0 && ps.checkError()) r |= 4;
        }
        return r;
    }

    public static int pwSurface() {
        int r = 0;
        {
            StringWriter sw = new StringWriter();
            PrintWriter pw = new PrintWriter(sw);
            pw.println("line");
            pw.print(7);
            pw.flush();
            if (sw.toString().equals("line\n7\n")) r |= 1;
            if (!pw.checkError()) r |= 2;
            pw.close();
        }
        return r;
    }

    public static int filterSurface() {
        int r = 0;
        try {
            FilterIn fi = new FilterIn(new ByteArrayInputStream(new byte[] { 5, 6 }));
            if (fi.read() == 5) r |= 1;
            byte[] buf = new byte[2];
            if (fi.read(buf, 0, 2) == 2 && buf[0] == 6 && buf[1] == 0) r |= 2;
            FilterOut fo = new FilterOut();
            fo.write(65);
            fo.write(new byte[] { 66, 67 });
            fo.flush();
            byte[] out = fo.sink.toByteArray();
            if (out.length == 3 && out[0] == 65 && out[1] == 66 && out[2] == 67) r |= 4;
        } catch (IOException e) {
            return -1;
        }
        return r;
    }

    static class FilterIn extends FilterInputStream {
        FilterIn(InputStream in) {
            super(in);
        }
    }

    static class FilterOut extends FilterOutputStream {
        final ByteArrayOutputStream sink;

        FilterOut() {
            this(new ByteArrayOutputStream());
        }

        private FilterOut(ByteArrayOutputStream s) {
            super(s);
            this.sink = s;
        }
    }

    public static int fileSurface() {
        int r = 0;
        File f = new File("a/b.txt");
        if (f.getPath().equals("a/b.txt")) r |= 1;
        if ("a".equals(f.getParent())) r |= 2;
        if ("b.txt".equals(f.getName())) r |= 4;
        if (!f.isAbsolute()) r |= 8;
        if (f.toString().equals("a/b.txt")) r |= 16;
        File root = new File("/x/y");
        if (root.isAbsolute()) r |= 32;
        if ("/".equals(root.getParent())) r |= 64;
        File bare = new File("c");
        if (bare.getParent() == null) r |= 128;
        File two = new File("d", "e.txt");
        if (two.getPath().equals("d/e.txt")) r |= 256;
        File missing = new File("definitely-missing-7391");
        if (!missing.exists()) r |= 512;
        if (!missing.delete()) r |= 1024;
        return r;
    }

    public static int excSurface() {
        int r = 0;
        try {
            throw new FileNotFoundException("nope");
        } catch (IOException e) {
            r |= 1;
        }
        if (new EOFException() instanceof IOException) r |= 2;
        if (new InterruptedIOException() instanceof IOException) r |= 4;
        if (new UTFDataFormatException() instanceof IOException) r |= 8;
        if (new InvalidObjectException("x") instanceof ObjectStreamException) r |= 16;
        if (new EOFException().getMessage() == null) r |= 32;
        if ("boom".equals(new IOException("boom").getMessage())) r |= 64;
        if (new InterruptedIOException().bytesTransferred == 0) r |= 128;
        return r;
    }

    public static int serialMarker() {
        int r = 0;
        if (new File("a") instanceof Serializable) r |= 1;
        if (!(new ByteArrayOutputStream() instanceof Serializable)) r |= 2;
        if (!(new StringReader("x") instanceof Serializable)) r |= 4;
        return r;
    }

    public static int faultDataEof() throws IOException {
        DataInputStream dis = new DataInputStream(new ByteArrayInputStream(new byte[0]));
        return dis.readInt();
    }

    public static int faultSrClosed() throws IOException {
        StringReader sr = new StringReader("abc");
        sr.close();
        return sr.read();
    }

    public static int faultUtfMalformed() throws IOException {
        DataInputStream dis = new DataInputStream(
            new ByteArrayInputStream(new byte[] { 0, 2, (byte) 0xED, (byte) 0xA0 }));
        return dis.readUTF().length();
    }

    public static int faultFisMissing() throws IOException {
        FileInputStream fis = new FileInputStream("definitely-missing-7391");
        return fis.read();
    }
}