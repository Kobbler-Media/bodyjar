package java.security;

/** The runtime's own policy grants everything; one a disc sets is only asked by those who call it. */
public abstract class Policy {
    private static Policy installed = new Policy() {
        public PermissionCollection getPermissions(CodeSource source) {
            Permissions all = new Permissions();
            all.add(new AllPermission());
            return all;
        }

        public void refresh() {}
    };

    public static Policy getPolicy() {
        return installed;
    }

    public static void setPolicy(Policy policy) {
        if (policy == null) {
            throw new NullPointerException("policy must not be null");
        }
        installed = policy;
    }

    public abstract PermissionCollection getPermissions(CodeSource source);

    public PermissionCollection getPermissions(ProtectionDomain domain) {
        return getPermissions(domain.getCodeSource());
    }

    public boolean implies(ProtectionDomain domain, Permission permission) {
        return getPermissions(domain).implies(permission);
    }

    public abstract void refresh();
}
