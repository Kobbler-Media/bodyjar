package java.security;

import java.io.Serializable;

/** A named permission whose name may end in a wildcard: "*" or "a.b.*". */
public abstract class BasicPermission extends Permission implements Serializable {
    public BasicPermission(String name) {
        super(name);
        if (name.length() == 0) throw new IllegalArgumentException("name can't be empty");
    }

    public BasicPermission(String name, String actions) {
        this(name);
    }

    public boolean implies(Permission permission) {
        if (permission == null || permission.getClass() != getClass()) return false;
        String mine = getName();
        String theirs = permission.getName();
        if (mine.equals("*")) return true;
        if (!mine.endsWith(".*")) return mine.equals(theirs);
        return theirs.length() > mine.length() - 1 && theirs.startsWith(mine.substring(0, mine.length() - 1));
    }

    public boolean equals(Object other) {
        return other != null && other.getClass() == getClass() && ((Permission) other).getName().equals(getName());
    }

    public int hashCode() {
        return getName().hashCode();
    }

    public PermissionCollection newPermissionCollection() {
        return new PermissionList(getClass());
    }

    public String getActions() {
        return "";
    }
}
