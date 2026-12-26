package fix;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.CharArrayReader;
import java.io.CharArrayWriter;
import java.io.File;
import java.io.FilterReader;
import java.io.FilterWriter;
import java.io.IOException;
import java.io.InputStream;
import java.io.LineNumberReader;
import java.io.PipedInputStream;
import java.io.PipedOutputStream;
import java.io.PipedReader;
import java.io.PipedWriter;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.PushbackReader;
import java.io.Reader;
import java.io.SequenceInputStream;
import java.io.StreamTokenizer;
import java.io.StringReader;
import java.io.StringWriter;
import java.util.Vector;

/** The less common streams of java.io. */
public class Readers {
    private static String rest(Reader in) throws IOException {
        StringBuffer out = new StringBuffer();
        for (int c; (c = in.read()) != -1;) {
            out.append((char) c);
        }
        return out.toString();
    }

    private static String rest(InputStream in) throws IOException {
        StringBuffer out = new StringBuffer();
        byte[] b = new byte[3];
        for (int n; (n = in.read(b)) != -1;) {
            out.append(new String(b, 0, n)).append('|');
        }
        return out.toString();
    }

    static String charArrays() throws Exception {
        CharArrayWriter w = new CharArrayWriter(2);
        w.write('a');
        w.write("bcdef", 1, 3);
        w.write(new char[] {'x', 'y', 'z'}, 1, 2);
        StringWriter copy = new StringWriter();
        w.writeTo(copy);
        CharArrayReader r = new CharArrayReader(w.toCharArray(), 1, 4);
        char[] two = new char[2];
        r.mark(0);
        String out = copy + " " + w.size() + r.read(two) + new String(two) + r.ready() + r.skip(9) + r.read() + r.ready();
        r.reset();
        out += rest(r);
        r.close();
        w.reset();
        return out + w + Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                CharArrayReader closed = new CharArrayReader(new char[1]);
                closed.close();
                return new Integer(closed.read());
            }
        });
    }

    static class Upper extends FilterReader {
        Upper(Reader in) {
            super(in);
        }

        public int read() throws IOException {
            int c = super.read();
            return c < 0 ? c : Character.toUpperCase((char) c);
        }
    }

    static class Doubled extends FilterWriter {
        Doubled(java.io.Writer out) {
            super(out);
        }

        public void write(int c) throws IOException {
            super.write(c);
            super.write(c);
        }
    }

    static String filters() throws Exception {
        StringWriter out = new StringWriter();
        Doubled d = new Doubled(out);
        d.write('a');
        d.write("bc", 0, 2);
        d.flush();
        d.close();
        return rest(new Upper(new StringReader("up"))) + out;
    }

    static String lineNumbers() throws Exception {
        LineNumberReader r = new LineNumberReader(new StringReader("a\r\nb\rc\n\nlast"), 4);
        String out = r.getLineNumber() + r.readLine() + r.getLineNumber() + (char) r.read();
        r.mark(10);
        out += r.read() + "," + r.getLineNumber();
        r.reset();
        out += r.getLineNumber() + "" + r.read() + r.readLine() + r.readLine().length() + r.getLineNumber();
        r.setLineNumber(40);
        out += r.readLine() + r.getLineNumber() + r.readLine() + r.getLineNumber();
        LineNumberReader block = new LineNumberReader(new StringReader("1\r\n2\n3\r"));
        char[] all = new char[20];
        return out + block.read(all, 0, 20) + block.getLineNumber()
                + new LineNumberReader(new StringReader("skip\nme")).skip(6);
    }

    static String pushback() throws Exception {
        final PushbackReader r = new PushbackReader(new StringReader("cdef"), 3);
        int c = r.read();
        r.unread(c);
        r.unread(new char[] {'a', 'b'});
        char[] some = new char[4];
        return r.read(some) + new String(some) + r.ready() + rest(r) + r.markSupported() + Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                r.unread("four".toCharArray());
                return null;
            }
        });
    }

    static String sequences() throws Exception {
        Vector parts = new Vector();
        parts.add(new ByteArrayInputStream("one".getBytes()));
        parts.add(new ByteArrayInputStream(new byte[0]));
        parts.add(new ByteArrayInputStream("three".getBytes()));
        SequenceInputStream two = new SequenceInputStream(new ByteArrayInputStream("x".getBytes()),
                new ByteArrayInputStream("yz".getBytes()));
        String out = "" + two.available() + (char) two.read() + (char) two.read() + two.available();
        two.close();
        return out + rest(new SequenceInputStream(parts.elements())) + two.read() + two.available();
    }

    static String bytesThroughAPipe() throws Exception {
        final PipedInputStream in = new PipedInputStream();
        final PipedOutputStream out = new PipedOutputStream(in);
        Thread writer = new Thread() {
            public void run() {
                try {
                    for (int i = 0; i < 3000; i++) {
                        out.write(i);
                    }
                    out.close();
                } catch (IOException e) {
                    e.printStackTrace();
                }
            }
        };
        writer.start();
        int sum = 0;
        int count = 0;
        for (int b; (b = in.read()) != -1; count++) {
            sum += b;
        }
        writer.join();
        return count + "," + sum + Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                in.connect(new PipedOutputStream());
                return null;
            }
        }) + Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(new PipedInputStream().read());
            }
        });
    }

    static String charsThroughAPipe() throws Exception {
        PipedReader in = new PipedReader();
        PipedWriter out = new PipedWriter(in);
        out.write("text\u20ac");
        boolean ready = in.ready();
        out.close();
        return ready + rest(in);
    }

    static String abandonedPipe() throws Exception {
        final PipedReader in = new PipedReader();
        final PipedWriter out = new PipedWriter(in);
        Thread writer = new Thread() {
            public void run() {
                try {
                    out.write('x');
                } catch (IOException e) {
                    e.printStackTrace();
                }
            }
        };
        writer.start();
        writer.join();
        return (char) in.read() + Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(in.read());
            }
        });
    }

    private static String tokens(StreamTokenizer t) throws IOException {
        StringBuffer out = new StringBuffer();
        do {
            t.nextToken();
            out.append(t).append(t.ttype).append(';');
        } while (t.ttype != StreamTokenizer.TT_EOF);
        return out.toString();
    }

    static String tokenizer() throws Exception {
        String text = "Volume = -12.50 // rest\n'it\\'s \\101\\tx' /* over\r\nlines */ a1.b .5 - \"open\n(x)";
        StreamTokenizer plain = new StreamTokenizer(new StringReader(text));
        StreamTokenizer set = new StreamTokenizer(new StringReader(text));
        set.slashSlashComments(true);
        set.slashStarComments(true);
        set.eolIsSignificant(true);
        set.lowerCaseMode(true);
        set.ordinaryChar('.');
        StreamTokenizer own = new StreamTokenizer(new StringReader("a,b;;c#d\ne"));
        own.resetSyntax();
        own.wordChars('a', 'z');
        own.whitespaceChars(',', ',');
        own.commentChar('#');
        own.nextToken();
        own.pushBack();
        return tokens(plain) + "\n" + tokens(set) + "\n" + tokens(own);
    }

    static String printers() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PrintStream s = new PrintStream(bytes);
        s.append('c').append("text").append("range", 1, 3).append(null);
        s.flush();
        File f = new File(System.getProperty("fixture.base"), "printed");
        PrintWriter w = new PrintWriter(f, "ISO-8859-1");
        w.append("\u00e9").append('!').println();
        w.close();
        long length = f.length();
        PrintStream p = new PrintStream(f.getPath());
        p.print("abc");
        p.close();
        return bytes.toString() + length + f.length() + f.delete() + bytes.toString(1).length();
    }

    static String temporaryFiles() throws Exception {
        File base = new File(System.getProperty("fixture.base"));
        File a = File.createTempFile("pre", null, base);
        File b = File.createTempFile("pre", ".x", base);
        String out = "" + a.exists() + a.getName().startsWith("pre") + a.getName().endsWith(".tmp") + b.getName().endsWith(".x")
                + a.equals(b) + a.length() + a.getParentFile().equals(base) + a.delete() + b.delete();
        return out + new File(new File("/x y/#z").toURI()) + new File("/x y/#z").toURI() + File.listRoots()[0]
                + File.separatorChar + File.pathSeparatorChar + Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return File.createTempFile("ab", null);
                    }
                }) + Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new File(new java.net.URI("http://host/x"));
                    }
                });
    }
}
