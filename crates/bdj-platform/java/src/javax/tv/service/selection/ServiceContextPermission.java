package javax.tv.service.selection;

import java.security.BasicPermission;
import java.security.Permission;

public final class ServiceContextPermission extends BasicPermission {
    private final String actions;

    public ServiceContextPermission(String name, String actions) {
        super(name);
        if (actions == null) throw new NullPointerException("actions");
        this.actions = actions;
    }

    public boolean implies(Permission permission) {
        if (!(permission instanceof ServiceContextPermission)) return false;
        ServiceContextPermission other = (ServiceContextPermission) permission;
        return (actions.equals("*") || actions.equals(other.actions))
            && (getName().equals("*") || getName().equals(other.getName()));
    }

    public boolean equals(Object other) {
        return other instanceof ServiceContextPermission && ((ServiceContextPermission) other).actions.equals(actions)
            && ((ServiceContextPermission) other).getName().equals(getName());
    }

    public int hashCode() {
        return 31 * actions.hashCode() + getName().hashCode();
    }

    public String getActions() {
        return actions;
    }
}
