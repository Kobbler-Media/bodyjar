package java.security;

import java.io.Serializable;

public abstract class Permission implements Guard, Serializable {
    private final String name;

    public Permission(String name) {
        this.name = name;
    }

    /** No SecurityManager is ever installed, so the guard never refuses. */
    public void checkGuard(Object object) throws SecurityException {}

    public abstract boolean implies(Permission permission);

    public abstract String getActions();

    public final String getName() {
        return name;
    }

    /** Null leaves the choice to {@link Permissions}. */
    public PermissionCollection newPermissionCollection() {
        return null;
    }

    public String toString() {
        return "(\"" + getClass().getName() + "\" \"" + name + "\" \"" + getActions() + "\")";
    }
}
