package java.lang;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.MalformedURLException;
import java.net.URL;
import java.security.CodeSource;
import java.util.Vector;
import java.util.jar.Attributes;
import java.util.jar.Manifest;

/** The URLs a loader takes classes and resources from; not part of the API. */
public final class ClassPath {
    private final Vector urls = new Vector();

    public ClassPath(URL[] urls) {
        for (int i = 0; i < urls.length; i++) add(urls[i]);
    }

    public void add(URL url) {
        if (url != null) urls.addElement(url);
    }

    /** The directory, or the inside of the jar, a URL stands for; null for one out of reach. */
    private static String place(URL url) {
        String protocol = url.getProtocol();
        String path = url.getPath();
        if (protocol.equals("jar")) {
            return path.startsWith("file:") ? path.substring(5) : null;
        }
        if (protocol.equals("bd")) {
            String locator = url.toExternalForm();
            int id = locator.indexOf("JAR:") + 4;
            return id < 4 || locator.length() < id + 5 ? null : "/BDMV/JAR/" + locator.substring(id, id + 5) + ".jar!/";
        }
        if (!protocol.equals("file")) return null;
        return path.endsWith("/") || path.indexOf("!/") >= 0 ? path : path + "!/";
    }

    public URL[] urls() {
        return (URL[]) urls.toArray(new URL[urls.size()]);
    }

    public Vector resources(String name) {
        Vector found = new Vector();
        for (int i = 0; i < urls.size(); i++) {
            String place = place((URL) urls.elementAt(i));
            if (place == null) continue;
            String path = place.endsWith("/") ? place + name : place + "/" + name;
            try {
                if (new java.io.File(path).isFile()) found.addElement(new URL("file:" + path));
            } catch (MalformedURLException e) {
                // A name no URL can hold is not there.
            }
        }
        return found;
    }

    public byte[] classFile(String name) throws ClassNotFoundException {
        URL url = resource(name.replace('.', '/') + ".class");
        if (url == null) throw new ClassNotFoundException(name);
        try {
            InputStream in = url.openStream();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] part = new byte[4096];
            for (int n = in.read(part); n > 0; n = in.read(part)) out.write(part, 0, n);
            in.close();
            return out.toByteArray();
        } catch (IOException e) {
            throw new ClassNotFoundException(name + ": " + e);
        }
    }

    /** The jar or directory a class comes from. */
    public CodeSource source(String className) {
        String file = className.replace('.', '/') + ".class";
        for (int i = 0; i < urls.size(); i++) {
            URL url = (URL) urls.elementAt(i);
            if (new ClassPath(new URL[] {url}).resource(file) != null) return new CodeSource(url, null);
        }
        return null;
    }

    public URL resource(String name) {
        Vector found = resources(name);
        return found.isEmpty() ? null : (URL) found.firstElement();
    }

    /** A package's titles, versions and vendors, and "true" at the end if it is sealed. */
    public static String[] packageInfo(String name, Manifest manifest) {
        Attributes.Name[] about = {Attributes.Name.SPECIFICATION_TITLE, Attributes.Name.SPECIFICATION_VERSION,
            Attributes.Name.SPECIFICATION_VENDOR, Attributes.Name.IMPLEMENTATION_TITLE,
            Attributes.Name.IMPLEMENTATION_VERSION, Attributes.Name.IMPLEMENTATION_VENDOR, Attributes.Name.SEALED};
        Attributes own = manifest.getAttributes(name.replace('.', '/') + "/");
        String[] values = new String[about.length];
        for (int i = 0; i < values.length; i++) {
            values[i] = own == null ? null : own.getValue(about[i]);
            if (values[i] == null) {
                values[i] = manifest.getMainAttributes().getValue(about[i]);
            }
        }
        return values;
    }
}
