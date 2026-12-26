package java.security;

import java.io.Serializable;
import java.security.cert.Certificate;
import java.util.Arrays;

/** A permission whose class was not there when the policy was read; it grants nothing. */
public final class UnresolvedPermission extends Permission implements Serializable {
    private final String permissionName;
    private final String actions;
    private final Certificate[] certs;

    public UnresolvedPermission(String type, String name, String actions, Certificate[] certs) {
        super(type);
        if (type == null) {
            throw new NullPointerException("type can't be null");
        }
        permissionName = name;
        this.actions = actions;
        this.certs = CodeSource.copy(certs);
    }

    public boolean implies(Permission permission) {
        return false;
    }

    private static boolean same(Object a, Object b) {
        return a == null ? b == null : a.equals(b);
    }

    public boolean equals(Object o) {
        if (!(o instanceof UnresolvedPermission)) {
            return false;
        }
        UnresolvedPermission other = (UnresolvedPermission) o;
        return getName().equals(other.getName()) && same(permissionName, other.permissionName)
                && same(actions, other.actions) && Arrays.equals(certs, other.certs);
    }

    public int hashCode() {
        return getName().hashCode() ^ (permissionName == null ? 0 : permissionName.hashCode())
                ^ (actions == null ? 0 : actions.hashCode());
    }

    public String getActions() {
        return "";
    }

    public String getUnresolvedType() {
        return getName();
    }

    public String getUnresolvedName() {
        return permissionName;
    }

    public String getUnresolvedActions() {
        return actions;
    }

    public Certificate[] getUnresolvedCerts() {
        return CodeSource.copy(certs);
    }

    public PermissionCollection newPermissionCollection() {
        return new PermissionList(getClass());
    }

    public String toString() {
        return "(unresolved " + getName() + " " + permissionName + " " + actions + ")";
    }
}
