package java.lang;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.InputStream;
import java.io.PrintStream;
import java.util.HashSet;
import java.util.Iterator;
import java.util.Properties;
import java.util.Set;

/** The System members that need no native support; the class delegates to these. */
final class SystemExt {
    private SystemExt() {}

    /** Copied into {@code System.in} when System initializes: a disc has no console. */
    static final InputStream in = new ByteArrayInputStream(new byte[0]);

    private static final String[] KNOWN = {
        "line.separator", "file.separator", "path.separator", "java.version", "os.name", "java.home", "java.io.tmpdir",
        "file.encoding", "user.language", "user.country", "user.timezone", "user.dir"
    };

    /** What {@link #setProperty} was given before there was a table. */
    private static final Set NAMED = new HashSet();

    /** The properties, once someone has asked for them all; until then only the host has them. */
    private static Properties table;

    private static SecurityManager manager;

    private static native String hosted(String name);

    private static native String host(String name, String value);

    /** Starts as what the host has and still finds what it adds. */
    private static class Hosted extends Properties {
        private final Set removed = new HashSet();

        Hosted() {
            for (int i = 0; i < KNOWN.length; i++) {
                adopt(KNOWN[i]);
            }
            for (Iterator it = NAMED.iterator(); it.hasNext();) {
                adopt((String) it.next());
            }
        }

        private void adopt(String name) {
            String value = hosted(name);
            if (value != null) {
                super.put(name, value);
            }
        }

        public String getProperty(String name) {
            String value = super.getProperty(name);
            return value == null && !removed.contains(name) ? hosted(name) : value;
        }

        public synchronized Object put(Object key, Object value) {
            removed.remove(key);
            return super.put(key, value);
        }

        public synchronized Object remove(Object key) {
            removed.add(key);
            return super.remove(key);
        }
    }

    private static void check(String name) {
        if (name == null) {
            throw new NullPointerException("key can't be null");
        }
        if (name.length() == 0) {
            throw new IllegalArgumentException("key can't be empty");
        }
    }

    static synchronized String getProperty(String name) {
        check(name);
        return table == null ? hosted(name) : table.getProperty(name);
    }

    static String getProperty(String name, String otherwise) {
        String value = getProperty(name);
        return value == null ? otherwise : value;
    }

    static synchronized String setProperty(String name, String value) {
        String old = getProperty(name);
        if (value == null) {
            throw new NullPointerException();
        }
        host(name, value);
        if (table != null) {
            table.put(name, value);
        } else {
            NAMED.add(name);
        }
        return old;
    }

    static synchronized String clearProperty(String name) {
        String old = getProperty(name);
        getProperties().remove(name);
        return old;
    }

    static synchronized Properties getProperties() {
        if (table == null) {
            table = new Hosted();
        }
        return table;
    }

    static synchronized void setProperties(Properties properties) {
        table = properties;
    }

    static void setIn(InputStream stream) {
        System.in = stream;
    }

    static void setOut(PrintStream stream) {
        System.out = stream;
    }

    static void setErr(PrintStream stream) {
        System.err = stream;
    }

    static SecurityManager getSecurityManager() {
        return manager;
    }

    static void setSecurityManager(SecurityManager s) {
        manager = s;
    }

    static void load(String path) {
        if (!new File(path).isAbsolute()) {
            throw new UnsatisfiedLinkError("Expecting an absolute path of the library: " + path);
        }
        throw new UnsatisfiedLinkError("Can't load library: " + path);
    }

    static void loadLibrary(String name) {
        if (name.indexOf('/') >= 0) {
            throw new UnsatisfiedLinkError("Directory separator should not appear in library name: " + name);
        }
        throw new UnsatisfiedLinkError("no " + name + " in java.library.path");
    }

    static String mapLibraryName(String name) {
        return "lib".concat(name) + ".so";
    }

    static void runFinalizersOnExit(boolean value) {}
}
