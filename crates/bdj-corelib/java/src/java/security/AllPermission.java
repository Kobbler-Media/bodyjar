package java.security;

public final class AllPermission extends Permission {
    public AllPermission() {
        super("<all permissions>");
    }

    public AllPermission(String name, String actions) {
        this();
    }

    public boolean implies(Permission permission) {
        return true;
    }

    public boolean equals(Object o) {
        return o instanceof AllPermission;
    }

    public int hashCode() {
        return 1;
    }

    public String getActions() {
        return "<all actions>";
    }

    public PermissionCollection newPermissionCollection() {
        return new PermissionList(getClass());
    }
}
