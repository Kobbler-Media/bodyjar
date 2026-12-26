package java.security;

public class ProtectionDomain {
    private final CodeSource source;
    private final PermissionCollection permissions;
    private final ClassLoader loader;
    private final Principal[] principals;

    public ProtectionDomain(CodeSource source, PermissionCollection permissions) {
        this(source, permissions, null, null);
    }

    public ProtectionDomain(CodeSource source, PermissionCollection permissions, ClassLoader loader,
            Principal[] principals) {
        this.source = source;
        this.permissions = permissions;
        this.loader = loader;
        this.principals = copy(principals);
        if (permissions != null) {
            permissions.setReadOnly();
        }
    }

    public final CodeSource getCodeSource() {
        return source;
    }

    public final PermissionCollection getPermissions() {
        return permissions;
    }

    private static Principal[] copy(Principal[] principals) {
        Principal[] out = new Principal[principals == null ? 0 : principals.length];
        if (principals != null) {
            System.arraycopy(principals, 0, out, 0, out.length);
        }
        return out;
    }

    public final ClassLoader getClassLoader() {
        return loader;
    }

    public final Principal[] getPrincipals() {
        return copy(principals);
    }

    public boolean implies(Permission permission) {
        return permissions != null && permissions.implies(permission);
    }

    public String toString() {
        return "ProtectionDomain  " + source + "\n " + permissions + "\n";
    }
}
