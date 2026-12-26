package java.net;

import java.io.IOException;
import java.security.SecureClassLoader;
import java.util.Enumeration;
import java.util.jar.Manifest;

public class URLClassLoader extends SecureClassLoader {
    private final ClassPath path;

    public URLClassLoader(URL[] urls) {
        path = new ClassPath(urls);
    }

    public URLClassLoader(URL[] urls, ClassLoader parent) {
        super(parent);
        path = new ClassPath(urls);
    }

    /** Classes come from files, so the factory is never asked for a handler. */
    public URLClassLoader(URL[] urls, ClassLoader parent, URLStreamHandlerFactory factory) {
        this(urls, parent);
    }

    public static URLClassLoader newInstance(URL[] urls) {
        return new URLClassLoader(urls);
    }

    public static URLClassLoader newInstance(URL[] urls, ClassLoader parent) {
        return new URLClassLoader(urls, parent);
    }

    protected void addURL(URL url) {
        path.add(url);
    }

    public URL[] getURLs() {
        return path.urls();
    }

    protected Class findClass(String name) throws ClassNotFoundException {
        byte[] data = path.classFile(name);
        return defineClass(name, data, 0, data.length, path.source(name));
    }

    public URL findResource(String name) {
        return path.resource(name);
    }

    protected Package definePackage(String name, Manifest manifest, URL url) throws IllegalArgumentException {
        String[] v = ClassPath.packageInfo(name, manifest);
        return definePackage(name, v[0], v[1], v[2], v[3], v[4], v[5], "true".equalsIgnoreCase(v[6]) ? url : null);
    }

    public Enumeration findResources(String name) throws IOException {
        return path.resources(name).elements();
    }
}
