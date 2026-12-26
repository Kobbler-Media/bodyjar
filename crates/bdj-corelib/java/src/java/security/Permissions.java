package java.security;

import java.io.Serializable;
import java.util.Enumeration;
import java.util.Hashtable;
import java.util.Vector;

/** A collection of each permission class's own collections. */
public final class Permissions extends PermissionCollection implements Serializable {
    private final Hashtable collections = new Hashtable();
    private boolean everything;

    public void add(Permission permission) {
        checkWritable();
        synchronized (collections) {
            PermissionCollection of = (PermissionCollection) collections.get(permission.getClass());
            if (of == null) {
                of = permission.newPermissionCollection();
                of = of == null ? new PermissionList(permission.getClass()) : of;
                collections.put(permission.getClass(), of);
            }
            of.add(permission);
            everything |= permission instanceof AllPermission;
        }
    }

    public boolean implies(Permission permission) {
        PermissionCollection of = (PermissionCollection) collections.get(permission.getClass());
        return everything || of != null && of.implies(permission);
    }

    public Enumeration elements() {
        Vector all = new Vector();
        synchronized (collections) {
            for (Enumeration each = collections.elements(); each.hasMoreElements();) {
                for (Enumeration of = ((PermissionCollection) each.nextElement()).elements(); of.hasMoreElements();) {
                    all.addElement(of.nextElement());
                }
            }
        }
        return all.elements();
    }
}
