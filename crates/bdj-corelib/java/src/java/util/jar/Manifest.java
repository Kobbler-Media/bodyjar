package java.util.jar;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;

public class Manifest implements Cloneable {
    /** Bytes on a line, without its end. */
    private static final int WIDTH = 70;

    private final Attributes main = new Attributes();
    private final Map entries = new LinkedHashMap();

    public Manifest() {}

    public Manifest(InputStream in) throws IOException {
        read(in);
    }

    public Manifest(Manifest other) {
        main.putAll(other.main);
        entries.putAll(other.entries);
    }

    public Attributes getMainAttributes() {
        return main;
    }

    public Map getEntries() {
        return entries;
    }

    public Attributes getAttributes(String name) {
        return (Attributes) entries.get(name);
    }

    public void clear() {
        main.clear();
        entries.clear();
    }

    public void read(InputStream in) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        byte[] chunk = new byte[512];
        for (int n; (n = in.read(chunk)) >= 0;) {
            bytes.write(chunk, 0, n);
        }
        String text = new String(bytes.toByteArray(), "UTF-8");
        Attributes section = main;
        String name = null;
        String value = null;
        boolean fresh = false;
        for (int at = 0; at <= text.length();) {
            int end = at;
            while (end < text.length() && text.charAt(end) != '\n' && text.charAt(end) != '\r') {
                end++;
            }
            String line = text.substring(at, end);
            at = end + (text.startsWith("\r\n", end) ? 2 : 1);
            if (line.startsWith(" ")) {
                if (name == null) {
                    throw new IOException("misplaced continuation line");
                }
                value += line.substring(1);
                continue;
            }
            if (name != null) {
                section = add(section, fresh, name, value);
                fresh = false;
                name = null;
            }
            if (line.length() == 0) {
                fresh = true;
                continue;
            }
            int colon = line.indexOf(": ");
            if (colon < 0) {
                throw new IOException("invalid header field");
            }
            name = line.substring(0, colon);
            value = line.substring(colon + 2);
        }
    }

    /** Add an attribute; one that starts a section names it. */
    private Attributes add(Attributes section, boolean fresh, String name, String value) throws IOException {
        if (fresh && (section != main || main.size() > 0)) {
            if (!name.equalsIgnoreCase("Name")) {
                throw new IOException("invalid manifest format");
            }
            Attributes known = getAttributes(value);
            if (known == null) {
                known = new Attributes();
                entries.put(value, known);
            }
            return known;
        }
        try {
            section.putValue(name, value);
        } catch (IllegalArgumentException e) {
            throw new IOException("invalid header field name: " + name);
        }
        return section;
    }

    public void write(OutputStream out) throws IOException {
        Attributes.Name version = Attributes.Name.MANIFEST_VERSION;
        if (main.getValue(version) == null) {
            version = Attributes.Name.SIGNATURE_VERSION;
        }
        if (main.getValue(version) != null) {
            line(out, version.toString(), main.getValue(version));
            write(out, main, version);
        }
        line(out, null, "");
        for (Iterator it = entries.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            line(out, "Name", (String) e.getKey());
            write(out, (Attributes) e.getValue(), null);
            line(out, null, "");
        }
        out.flush();
    }

    private static void write(OutputStream out, Attributes attributes, Attributes.Name but) throws IOException {
        for (Iterator it = attributes.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            if (!e.getKey().equals(but)) {
                line(out, e.getKey().toString(), (String) e.getValue());
            }
        }
    }

    private static void line(OutputStream out, String name, String value) throws IOException {
        byte[] text = (name == null ? value : name + ": " + value).getBytes("UTF-8");
        int used = 0;
        for (int i = 0; i < text.length; i++) {
            // Continuation lines start with a space.
            if (used == WIDTH + 2) {
                out.write('\r');
                out.write('\n');
                out.write(' ');
                used = 1;
            }
            out.write(text[i]);
            used++;
        }
        out.write('\r');
        out.write('\n');
    }

    public boolean equals(Object o) {
        return o instanceof Manifest && main.equals(((Manifest) o).main) && entries.equals(((Manifest) o).entries);
    }

    public int hashCode() {
        return main.hashCode() + entries.hashCode();
    }

    public Object clone() {
        return new Manifest(this);
    }
}
