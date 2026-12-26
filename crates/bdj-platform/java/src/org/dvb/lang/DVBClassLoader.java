package org.dvb.lang;

import java.io.IOException;
import java.net.URL;
import java.security.SecureClassLoader;
import java.util.Enumeration;
import java.util.jar.Manifest;

public abstract class DVBClassLoader extends SecureClassLoader {
    private final ClassPath path;

    private static final class Plain extends DVBClassLoader {
        Plain(URL[] urls) {
            super(urls);
        }

        Plain(URL[] urls, ClassLoader parent) {
            super(urls, parent);
        }
    }

    public DVBClassLoader(URL[] urls) {
        path = new ClassPath(urls);
    }

    public DVBClassLoader(URL[] urls, ClassLoader parent) {
        super(parent);
        path = new ClassPath(urls);
    }

    public static DVBClassLoader newInstance(URL[] urls) {
        return new Plain(urls);
    }

    public static DVBClassLoader newInstance(URL[] urls, ClassLoader parent) {
        return new Plain(urls, parent);
    }

    protected Class findClass(String name) throws ClassNotFoundException {
        byte[] data = path.classFile(name);
        return defineClass(name, data, 0, data.length, path.source(name));
    }

    protected Package definePackage(String name, Manifest manifest, URL url) throws IllegalArgumentException {
        String[] v = ClassPath.packageInfo(name, manifest);
        return definePackage(name, v[0], v[1], v[2], v[3], v[4], v[5], "true".equalsIgnoreCase(v[6]) ? url : null);
    }

    public URL findResource(String name) {
        return path.resource(name);
    }

    public Enumeration findResources(String name) throws IOException {
        return path.resources(name).elements();
    }
}
