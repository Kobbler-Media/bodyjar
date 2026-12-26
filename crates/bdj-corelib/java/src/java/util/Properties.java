package java.util;

import java.io.BufferedWriter;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.io.OutputStreamWriter;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.Reader;
import java.io.Writer;

public class Properties extends Hashtable {
    private static final long serialVersionUID = 4112578634029874840L;

    protected Properties defaults;

    public Properties() {}

    public Properties(Properties defaults) {
        this.defaults = defaults;
    }

    public Object setProperty(String key, String value) {
        return put(key, value);
    }

    public String getProperty(String key) {
        Object value = get(key);
        if (value instanceof String) {
            return (String) value;
        }
        return defaults == null ? null : defaults.getProperty(key);
    }

    public String getProperty(String key, String defaultValue) {
        String value = getProperty(key);
        return value == null ? defaultValue : value;
    }

    public void load(InputStream in) throws IOException {
        load(new InputStreamReader(in, "8859_1"));
    }

    public void load(Reader in) throws IOException {
        char[] text = new char[8192];
        int count = 0;
        int n;
        while ((n = in.read(text, count, text.length - count)) >= 0) {
            count += n;
            if (count == text.length) {
                char[] grown = new char[count * 2];
                System.arraycopy(text, 0, grown, 0, count);
                text = grown;
            }
        }
        String[] pairs = parse(text, count);
        for (int i = 0; i < pairs.length; i += 2) {
            put(pairs[i], pairs[i + 1]);
        }
    }

    /** The key/value pairs of a properties file, flattened. */
    private static native String[] parse(char[] text, int length);

    public void store(OutputStream out, String comments) throws IOException {
        store(new BufferedWriter(new OutputStreamWriter(out, "8859_1")), comments, true);
    }

    public void store(Writer out, String comments) throws IOException {
        store(out instanceof BufferedWriter ? (BufferedWriter) out : new BufferedWriter(out), comments, false);
    }

    private void store(BufferedWriter w, String comments, boolean ascii) throws IOException {
        if (comments != null) {
            comment(w, comments, ascii);
        }
        w.write("#" + new Date());
        w.newLine();
        synchronized (this) {
            for (Enumeration e = keys(); e.hasMoreElements();) {
                String key = (String) e.nextElement();
                w.write(escape(key, true, ascii) + "=" + escape((String) get(key), false, ascii));
                w.newLine();
            }
        }
        w.flush();
    }

    public void save(OutputStream out, String comments) {
        try {
            store(out, comments);
        } catch (IOException e) {
            // Documented to lose write errors; store() reports them.
        }
    }

    private static void comment(BufferedWriter w, String comments, boolean ascii) throws IOException {
        StringBuffer out = new StringBuffer("#");
        int length = comments.length();
        for (int i = 0; i < length; i++) {
            char c = comments.charAt(i);
            if (c == '\r' || c == '\n') {
                if (c == '\r' && i + 1 < length && comments.charAt(i + 1) == '\n') {
                    i++;
                }
                out.append('\n');
                char next = i + 1 < length ? comments.charAt(i + 1) : 0;
                if (next != '#' && next != '!') {
                    out.append('#');
                }
            } else if (ascii && c > 0xff) {
                appendUnicode(out, c);
            } else {
                out.append(c);
            }
        }
        w.write(out.toString());
        w.newLine();
    }

    private static void appendUnicode(StringBuffer out, char c) {
        String hex = Integer.toHexString(c).toUpperCase();
        out.append("\\u").append("0000".substring(hex.length())).append(hex);
    }

    private static String escape(String s, boolean key, boolean ascii) {
        StringBuffer out = new StringBuffer(s.length() * 2);
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case ' ':
                    out.append(i == 0 || key ? "\\ " : " ");
                    break;
                case '\t':
                    out.append("\\t");
                    break;
                case '\n':
                    out.append("\\n");
                    break;
                case '\r':
                    out.append("\\r");
                    break;
                case '\f':
                    out.append("\\f");
                    break;
                case '\\':
                case '=':
                case ':':
                case '#':
                case '!':
                    out.append('\\').append(c);
                    break;
                default:
                    if (ascii && (c < 0x20 || c > 0x7e)) {
                        appendUnicode(out, c);
                    } else {
                        out.append(c);
                    }
            }
        }
        return out.toString();
    }

    private void collect(Hashtable into) {
        if (defaults != null) {
            defaults.collect(into);
        }
        for (Enumeration e = keys(); e.hasMoreElements();) {
            String key = (String) e.nextElement();
            into.put(key, get(key));
        }
    }

    public Set stringPropertyNames() {
        Set names = new HashSet();
        for (Properties p = this; p != null; p = p.defaults) {
            for (Iterator it = p.entrySet().iterator(); it.hasNext();) {
                Map.Entry e = (Map.Entry) it.next();
                if (e.getKey() instanceof String && getProperty((String) e.getKey()) != null) {
                    names.add(e.getKey());
                }
            }
        }
        return names;
    }

    public Enumeration propertyNames() {
        Hashtable all = new Hashtable();
        collect(all);
        return all.keys();
    }

    public void list(PrintStream out) {
        list(new PrintWriter(out, true));
    }

    public void list(PrintWriter out) {
        out.println("-- listing properties --");
        Hashtable all = new Hashtable();
        collect(all);
        for (Enumeration e = all.keys(); e.hasMoreElements();) {
            String key = (String) e.nextElement();
            String value = (String) all.get(key);
            out.println(key + "=" + (value.length() > 40 ? value.substring(0, 37) + "..." : value));
        }
    }
}
