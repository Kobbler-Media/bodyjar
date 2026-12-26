package java.security;

public class SecureClassLoader extends ClassLoader {
    protected SecureClassLoader() {
    }

    protected SecureClassLoader(ClassLoader parent) {
        super(parent);
    }

    protected final Class defineClass(String name, byte[] data, int off, int len, CodeSource source) {
        ProtectionDomain domain = source == null ? null : new ProtectionDomain(source, getPermissions(source));
        return defineClass(name, data, off, len, domain);
    }

    /** None of its own: the machine decides by application, not by class. */
    protected PermissionCollection getPermissions(CodeSource source) {
        return new Permissions();
    }
}
