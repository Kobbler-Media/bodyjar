package java.security;

/** The domains a caller names; the runtime tracks none of its own. */
public final class AccessControlContext {
    private final ProtectionDomain[] domains;
    private final DomainCombiner combiner;

    AccessControlContext() {
        this(new ProtectionDomain[0]);
    }

    public AccessControlContext(ProtectionDomain[] context) {
        domains = new ProtectionDomain[context.length];
        System.arraycopy(context, 0, domains, 0, domains.length);
        combiner = null;
    }

    public AccessControlContext(AccessControlContext context, DomainCombiner combiner) {
        domains = context.domains;
        this.combiner = combiner;
    }

    public DomainCombiner getDomainCombiner() {
        return combiner;
    }

    public void checkPermission(Permission permission) throws AccessControlException {
        if (permission == null) {
            throw new NullPointerException("permission can't be null");
        }
        for (int i = 0; i < domains.length; i++) {
            if (domains[i] != null && !domains[i].implies(permission)) {
                throw new AccessControlException("access denied " + permission, permission);
            }
        }
    }

    public boolean equals(Object o) {
        if (!(o instanceof AccessControlContext)) {
            return false;
        }
        AccessControlContext other = (AccessControlContext) o;
        return combiner == other.combiner && among(domains, other.domains) && among(other.domains, domains);
    }

    private static boolean among(ProtectionDomain[] some, ProtectionDomain[] all) {
        for (int i = 0; i < some.length; i++) {
            boolean found = false;
            for (int j = 0; !found && j < all.length; j++) {
                found = some[i] == null ? all[j] == null : some[i].equals(all[j]);
            }
            if (!found) {
                return false;
            }
        }
        return true;
    }

    public int hashCode() {
        int hash = 0;
        for (int i = 0; i < domains.length; i++) {
            hash ^= domains[i] == null ? 0 : domains[i].hashCode();
        }
        return hash;
    }
}
