package java.lang;

import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.security.ProtectionDomain;
import java.util.Enumeration;
import java.util.Hashtable;
import java.util.Vector;

/** A loader owns one of the machine's class scopes, and the machine asks it for what the scope lacks. */
public abstract class ClassLoader {
    /** Stands for the machine's own classes where no application runs. */
    private static ClassLoader hostLoader;

    private final ClassLoader parent;
    private final int scope;
    private final Hashtable classes = new Hashtable();
    private final Hashtable packages = new Hashtable();
    private final Hashtable domains = new Hashtable();

    /** The loader of the classes an application was started with. */
    private static final class Application extends ClassLoader {
        Application(int scope) {
            super(null, scope);
        }

        protected Class findClass(String name) throws ClassNotFoundException {
            Class c = find(super.scope, name);
            if (c == null) throw new ClassNotFoundException(name);
            return c;
        }

        protected URL findResource(String name) {
            return java.io.ClassResource.locate(name);
        }

        public InputStream getResourceAsStream(String name) {
            return java.io.ClassResource.open(name);
        }
    }

    protected ClassLoader() {
        this(getSystemClassLoader());
    }

    protected ClassLoader(ClassLoader parent) {
        this(parent, open(parent == null ? 0 : parent.scope));
        serve(scope);
    }

    private ClassLoader(ClassLoader parent, int scope) {
        this.parent = parent;
        this.scope = scope;
        if (scope != 0) bind(scope, this);
    }

    private static native int open(int parent);

    /** Make a loader the scope's. */
    private static native void bind(int scope, ClassLoader loader);

    private static native ClassLoader bound(int scope);

    /** Have the machine call the scope's loader for classes it does not have. */
    private static native void serve(int scope);

    /** The scope the running application was started in. */
    private static native int applicationScope();

    /** The class of that name the scope or its parents know, or null. */
    private static native Class find(int scope, String name);

    private static native Class define(int scope, String name, byte[] data, int off, int len) throws ClassFormatError;

    private static native int scopeOf(Class c);

    static ClassLoader of(Class c) {
        int scope = scopeOf(c);
        return scope == 0 ? null : forScope(scope);
    }

    private static synchronized ClassLoader forScope(int scope) {
        if (scope != 0) {
            ClassLoader known = bound(scope);
            return known != null ? known : new Application(scope);
        }
        if (hostLoader == null) hostLoader = new Application(0);
        return hostLoader;
    }

    static Class lookup(ClassLoader loader, String name) {
        return find(loader == null ? 0 : loader.scope, name);
    }

    public static ClassLoader getSystemClassLoader() {
        return forScope(applicationScope());
    }

    public final ClassLoader getParent() {
        return parent;
    }

    public Class loadClass(String name) throws ClassNotFoundException {
        return loadClass(name, false);
    }

    protected synchronized Class loadClass(String name, boolean resolve) throws ClassNotFoundException {
        Class c = findLoadedClass(name);
        if (c != null) return c;
        try {
            if (parent != null) return parent.loadClass(name, false);
            c = find(0, name);
            if (c != null) return c;
        } catch (ClassNotFoundException e) {
            // This loader's turn.
        }
        return findClass(name);
    }

    protected Class findClass(String name) throws ClassNotFoundException {
        throw new ClassNotFoundException(name);
    }

    protected final Class findLoadedClass(String name) {
        return (Class) classes.get(name);
    }

    protected final Class findSystemClass(String name) throws ClassNotFoundException {
        return getSystemClassLoader().loadClass(name);
    }

    protected final Class defineClass(byte[] data, int off, int len) throws ClassFormatError {
        return defineClass(null, data, off, len);
    }

    protected final Class defineClass(String name, byte[] data, int off, int len) throws ClassFormatError {
        if (off < 0 || len < 0 || off > data.length - len) throw new ArrayIndexOutOfBoundsException();
        if (name != null && name.startsWith("java.")) throw new SecurityException("prohibited package: " + name);
        synchronized (classes) {
            if (name != null && classes.containsKey(name)) throw new LinkageError("duplicate class definition: " + name);
            Class c = define(scope, name, data, off, len);
            classes.put(c.getName(), c);
            return c;
        }
    }

    protected final Class defineClass(String name, byte[] data, int off, int len, ProtectionDomain domain)
            throws ClassFormatError {
        Class c = defineClass(name, data, off, len);
        if (domain != null) domains.put(c, domain);
        return c;
    }

    /** What a class was defined with, for {@link Class#getProtectionDomain}. */
    static ProtectionDomain domainOf(Class c) {
        ClassLoader loader = of(c);
        return loader == null ? null : (ProtectionDomain) loader.domains.get(c);
    }

    protected final void resolveClass(Class c) {
        if (c == null) throw new NullPointerException();
    }

    protected final void setSigners(Class c, Object[] signers) {
    }

    protected String findLibrary(String name) {
        return null;
    }

    /** Assertions are always off. */
    public void setDefaultAssertionStatus(boolean enabled) {
    }

    public void setPackageAssertionStatus(String name, boolean enabled) {
    }

    public void setClassAssertionStatus(String name, boolean enabled) {
    }

    public void clearAssertionStatus() {
    }

    public URL getResource(String name) {
        URL found = parent != null ? parent.getResource(name) : null;
        return found != null ? found : findResource(name);
    }

    public InputStream getResourceAsStream(String name) {
        URL found = getResource(name);
        try {
            return found == null ? null : found.openStream();
        } catch (IOException e) {
            return null;
        }
    }

    public final Enumeration getResources(String name) throws IOException {
        Vector found = new Vector();
        collect(name, found);
        return found.elements();
    }

    private void collect(String name, Vector found) throws IOException {
        if (parent != null) parent.collect(name, found);
        for (Enumeration own = findResources(name); own.hasMoreElements();) {
            Object url = own.nextElement();
            if (!found.contains(url)) found.addElement(url);
        }
    }

    protected URL findResource(String name) {
        return null;
    }

    protected Enumeration findResources(String name) throws IOException {
        Vector found = new Vector();
        URL one = findResource(name);
        if (one != null) found.addElement(one);
        return found.elements();
    }

    public static URL getSystemResource(String name) {
        return getSystemClassLoader().getResource(name);
    }

    public static InputStream getSystemResourceAsStream(String name) {
        return getSystemClassLoader().getResourceAsStream(name);
    }

    public static Enumeration getSystemResources(String name) throws IOException {
        return getSystemClassLoader().getResources(name);
    }

    protected Package definePackage(String name, String specTitle, String specVersion, String specVendor,
            String implTitle, String implVersion, String implVendor, URL sealBase) throws IllegalArgumentException {
        synchronized (packages) {
            if (getPackage(name) != null) throw new IllegalArgumentException(name);
            Package made = new Package(name, new String[] {specTitle, specVersion, specVendor,
                implTitle, implVersion, implVendor}, sealBase);
            packages.put(name, made);
            return made;
        }
    }

    protected Package getPackage(String name) {
        Package own = (Package) packages.get(name);
        return own != null || parent == null ? own : parent.getPackage(name);
    }

    protected Package[] getPackages() {
        Vector all = new Vector();
        for (ClassLoader l = this; l != null; l = l.parent) all.addAll(l.packages.values());
        return (Package[]) all.toArray(new Package[all.size()]);
    }

    /** The package of a class this loader defined; one without a manifest entry has only a name. */
    Package packageOf(String name) {
        synchronized (packages) {
            Package known = getPackage(name);
            if (known == null) {
                known = new Package(name, new String[6], null);
                packages.put(name, known);
            }
            return known;
        }
    }
}
