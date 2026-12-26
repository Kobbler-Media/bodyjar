package fix;

import java.io.BufferedInputStream;
import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.PushbackInputStream;
import java.io.Reader;
import java.io.StringReader;
import java.io.StringWriter;
import java.io.Writer;

public class Streams {
    static String printStream() {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        PrintStream p = new PrintStream(b, true);
        p.print(true);
        p.print('c');
        p.print(1);
        p.print(2L);
        p.print(1.5f);
        p.print(2.5);
        p.print(new char[] {'x', 'y'});
        p.print("s");
        p.print((Object) null);
        p.println();
        p.println(false);
        p.println('d');
        p.println(3);
        p.println(4L);
        p.println(0.5f);
        p.println(0.25);
        p.println(new char[] {'z'});
        p.println("t");
        p.println(new StringBuffer("object"));
        p.write(65);
        return Fix.of(b, p.checkError());
    }

    static String printWriter() {
        StringWriter w = new StringWriter();
        PrintWriter p = new PrintWriter(w);
        p.print(true);
        p.print('c');
        p.print(1.5);
        p.println(new StringBuffer("object"));
        p.println(9L);
        p.write("abcdef", 1, 2);
        p.flush();
        StringBuffer live = w.getBuffer();
        live.insert(0, ">");
        return Fix.of(w, live.length(), p.checkError());
    }

    static String readers() throws Exception {
        byte[] text = "one\r\ntwo\n\nthr\u00e9\u20ac".getBytes("UTF-8");
        BufferedReader r = new BufferedReader(new InputStreamReader(new ByteArrayInputStream(text), "UTF-8"), 4);
        String first = r.readLine();
        r.mark(20);
        String second = r.readLine();
        r.reset();
        return Fix.of(first, second, r.readLine(), r.readLine().length(), (char) r.read(), r.readLine(), r.readLine(),
                new InputStreamReader(new ByteArrayInputStream(text)).getEncoding(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new InputStreamReader(new ByteArrayInputStream(text), "nope");
                    }
                }));
    }

    static String writers() throws Exception {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        BufferedWriter w = new BufferedWriter(new OutputStreamWriter(b, "ISO-8859-1"));
        w.write("caf\u00e9");
        w.newLine();
        w.write(new char[] {'a', 'b', 'c'}, 1, 2);
        w.write('!');
        w.close();
        return Fix.of(Fix.bytes(b.toByteArray()), b.size(), b.toString("ISO-8859-1").length(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                w.write("x");
                return null;
            }
        }));
    }

    static String data() throws Exception {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream o = new DataOutputStream(b);
        o.writeBoolean(true);
        o.writeByte(-2);
        o.writeShort(-300);
        o.writeChar('\u20ac');
        o.writeInt(-70000);
        o.writeLong(1L << 40);
        o.writeFloat(1.25f);
        o.writeDouble(-2.5);
        o.writeUTF("h\u00e9\u0000");
        o.writeBytes("ab");
        DataInputStream i = new DataInputStream(new ByteArrayInputStream(b.toByteArray()));
        String all = Fix.of(o.size(), i.readBoolean(), i.readByte(), i.readUnsignedShort(), (int) i.readChar(), i.readInt(),
                i.readLong(), i.readFloat(), i.readDouble(), i.readUTF().length(), i.readUnsignedByte(), i.skipBytes(5));
        return Fix.of(all, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(i.readInt());
            }
        }));
    }

    static String buffered() throws Exception {
        BufferedInputStream in = new BufferedInputStream(new ByteArrayInputStream("abcdefgh".getBytes()), 3);
        StringBuffer out = new StringBuffer();
        out.append((char) in.read());
        in.mark(6);
        byte[] five = new byte[5];
        out.append(in.read(five)).append(new String(five));
        in.reset();
        out.append((char) in.read()).append(in.skip(2)).append(in.available());
        PushbackInputStream back = new PushbackInputStream(in, 2);
        int c = back.read();
        back.unread(c);
        back.unread('!');
        return Fix.of(out, (char) back.read(), (char) back.read(), in.markSupported(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                back.unread(new byte[5]);
                return null;
            }
        }));
    }

    static class Digits extends InputStream {
        int next = 0;

        public int read() {
            return next < 5 ? '0' + next++ : -1;
        }
    }

    static class Upper extends Writer {
        final StringBuffer out = new StringBuffer();

        public void write(char[] c, int off, int len) {
            out.append(new String(c, off, len).toUpperCase());
        }

        public void flush() {}

        public void close() {}
    }

    static String ownSubclasses() throws Exception {
        byte[] b = new byte[10];
        Digits d = new Digits();
        long skipped = d.skip(1);
        int n = d.read(b, 2, 8);
        Upper u = new Upper();
        u.write("abc");
        u.write('d');
        u.write("xyz", 1, 1);
        Reader r = new StringReader("hello");
        r.skip(1);
        char[] c = new char[3];
        return Fix.of(skipped, n, b[2], d.read(b), d.available(), u.out, r.read(c), new String(c), r.ready(), r.markSupported());
    }
}
