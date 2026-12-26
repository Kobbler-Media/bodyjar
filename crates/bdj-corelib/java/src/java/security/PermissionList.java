package java.security;

import java.util.Enumeration;
import java.util.Vector;

/** Permissions of one class, any one of which may imply another. */
final class PermissionList extends PermissionCollection {
    private final Class type;
    private final Vector permissions = new Vector();

    PermissionList(Class type) {
        this.type = type;
    }

    public void add(Permission permission) {
        if (permission.getClass() != type) {
            throw new IllegalArgumentException("invalid permission: " + permission);
        }
        checkWritable();
        if (!permissions.contains(permission)) {
            permissions.addElement(permission);
        }
    }

    public boolean implies(Permission permission) {
        for (int i = 0; i < permissions.size(); i++) {
            if (((Permission) permissions.elementAt(i)).implies(permission)) {
                return true;
            }
        }
        return false;
    }

    public Enumeration elements() {
        return permissions.elements();
    }
}
