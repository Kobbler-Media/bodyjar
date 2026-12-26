package fix;

import java.io.File;
import java.io.FileDescriptor;
import java.io.FileFilter;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.FilenameFilter;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.net.URL;
import java.util.Arrays;

/** Runs under the directory the {@code fixture.base} property names, which starts out empty. */
public class Files {
    private static File dir(String name) {
        File d = new File(System.getProperty("fixture.base"), name);
        d.mkdirs();
        return d;
    }

    private static void write(File f, String text) throws Exception {
        FileWriter w = new FileWriter(f);
        w.write(text);
        w.close();
    }

    private static String read(File f) throws Exception {
        FileReader r = new FileReader(f);
        char[] c = new char[200];
        int n = r.read(c);
        r.close();
        return n < 0 ? "" : new String(c, 0, n);
    }

    static String paths() throws Exception {
        File f = new File(new File("/a/b"), "c//d.txt");
        return Fix.of(File.separator, File.separatorChar, File.pathSeparator, File.pathSeparatorChar, f, f.getName(),
                f.getParent(), f.getParentFile().getParentFile(), f.compareTo(new File("/a/b/c/d.txt")),
                f.equals(new File("/a/b/c/d.txt")), f.hashCode() == new File("/a/b/c/d.txt").hashCode(), f.isAbsolute(),
                new File("/x/../y/./z").getCanonicalPath(), new File("/x/y").getAbsoluteFile(), new File("/q").getParent(),
                new File("q").getParentFile(), new File((File) null, "r"), new File("/a").compareTo(new File("/b")),
                new File("/x y").toURL());
    }

    static String directories() throws Exception {
        File d = dir("dirs");
        File deep = new File(d, "p/q/r");
        String made = Fix.of(new File(d, "p/q").mkdir(), deep.mkdirs(), deep.mkdirs(), deep.isDirectory(), deep.exists());
        File f = new File(deep, "f.txt");
        String file = Fix.of(f.createNewFile(), f.createNewFile(), f.isFile(), f.length(), f.canRead(), f.canWrite(),
                f.lastModified() >= 0);
        write(f, "hello");
        File g = new File(deep, "g.txt");
        return Fix.of(made, file, f.length(), f.renameTo(g), f.exists(), read(g), new File(d, "p").delete(), g.delete(),
                deep.delete(), deep.exists(), new File(d, "missing").delete());
    }

    static String listings() throws Exception {
        File d = dir("list");
        write(new File(d, "b.txt"), "b");
        write(new File(d, "a.dat"), "aa");
        new File(d, "sub").mkdir();
        String[] names = d.list();
        Arrays.sort(names);
        FilenameFilter txt = new FilenameFilter() {
            public boolean accept(File where, String name) {
                return where.equals(d) && name.endsWith(".txt");
            }
        };
        FileFilter dirs = new FileFilter() {
            public boolean accept(File f) {
                return f.isDirectory();
            }
        };
        File[] all = d.listFiles();
        Arrays.sort(all);
        return Fix.of(Arrays.asList(names), d.list(txt).length, d.listFiles(txt)[0].getName(), d.listFiles(dirs)[0].getName(),
                all.length, all[0].getName(), new File(d, "b.txt").list() == null, new File(d, "none").listFiles() == null);
    }

    static String descriptors() throws Exception {
        File f = new File(dir("fds"), "shared");
        FileOutputStream out = new FileOutputStream(f);
        out.write("abcdef".getBytes());
        FileDescriptor ofd = out.getFD();
        ofd.sync();
        boolean open = ofd.valid();
        out.close();
        FileInputStream a = new FileInputStream(f);
        FileInputStream b = new FileInputStream(a.getFD());
        String shared = Fix.of((char) a.read(), (char) b.read(), (char) a.read(), b.available(), a.skip(1), (char) b.read());
        a.close();
        return Fix.of(open, ofd.valid(), shared, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(b.read());
            }
        }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new FileInputStream(new File(f, "x"));
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new FileInputStream((FileDescriptor) null);
                    }
                }));
    }

    static String appending() throws Exception {
        File f = new File(dir("app"), "log");
        FileOutputStream a = new FileOutputStream(f.getPath(), false);
        a.write('1');
        a.close();
        FileOutputStream b = new FileOutputStream(f, true);
        b.write("23x".getBytes(), 0, 2);
        b.close();
        String kept = read(f);
        new FileOutputStream(f).close();
        return Fix.of(kept, f.length(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new FileOutputStream(f.getParentFile());
            }
        }));
    }

    static String randomAccess() throws Exception {
        File f = new File(dir("raf"), "r.bin");
        RandomAccessFile r = new RandomAccessFile(f, "rw");
        r.writeInt(0x01020304);
        r.writeShort(-2);
        r.writeByte(-1);
        r.writeLong(-5L);
        r.writeUTF("u\u00e9");
        r.writeBoolean(true);
        r.writeDouble(0.5);
        r.writeBytes("line\nrest");
        long at = r.getFilePointer();
        r.seek(0);
        String values = Fix.of(r.readByte(), r.readUnsignedByte(), r.readUnsignedShort(), r.readShort(), r.readUnsignedByte(),
                r.readLong(), r.readUTF(), r.readBoolean(), r.readDouble(), r.readLine());
        r.seek(0);
        int first = r.readInt();
        byte[] two = new byte[2];
        r.readFully(two);
        r.seek(1);
        r.write(new byte[] {9, 9});
        r.seek(0);
        int patched = r.readInt();
        r.setLength(3);
        String sizes = Fix.of(at, r.length(), r.getFilePointer(), r.getFD().valid(), r.skipBytes(10));
        r.close();
        RandomAccessFile ro = new RandomAccessFile(f.getPath(), "r");
        return Fix.of(values, first, Fix.bytes(two), patched, sizes, f.length(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                ro.readFully(new byte[9]);
                return null;
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                ro.write(1);
                return null;
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new RandomAccessFile(f, "w");
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new RandomAccessFile(new File(f.getParentFile(), "no"), "r");
            }
        }));
    }

    static String urls() throws Exception {
        File f = new File(dir("url"), "u.txt");
        write(f, "via url");
        InputStream in = f.toURL().openStream();
        byte[] b = new byte[20];
        int n = in.read(b);
        in.close();
        URL u = new URL("http://me@host:8080/a/b.html?q=1#top");
        return Fix.of(new String(b, 0, n), u, u.getProtocol(), u.getHost(), u.getPort(), u.getPath(), u.getFile(), u.getQuery(),
                u.getRef(), u.getAuthority(), new URL(u, "../c/./d.txt"), new URL(u, "/root"), new URL(u, "#frag"),
                new URL("http", "h", "/f"), new URL("file:/x/y").getFile(), new URL("file:///x/y"),
                new URL("file:/x").equals(new URL("file:/x")), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new URL("nothing");
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new URL("zzz://x");
                    }
                }));
    }

    static String remote() {
        java.rmi.RemoteException e = new java.rmi.RemoteException("call", new IllegalStateException("inner"));
        return Fix.of(e.getMessage().replace('\n', ' '), e.getCause(), e.detail, e instanceof java.io.IOException,
                java.rmi.Remote.class.isInterface());
    }
}
