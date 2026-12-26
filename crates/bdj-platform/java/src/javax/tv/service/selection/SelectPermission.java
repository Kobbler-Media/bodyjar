package javax.tv.service.selection;

import java.io.Serializable;
import java.security.Permission;
import javax.tv.locator.Locator;

public final class SelectPermission extends Permission implements Serializable {
    private final String actions;

    public SelectPermission(Locator locator, String actions) {
        this(locator == null ? "*" : locator.toExternalForm(), actions);
    }

    public SelectPermission(String locator, String actions) {
        super(locator == null ? "*" : locator);
        if (actions == null) throw new NullPointerException("actions");
        this.actions = actions;
    }

    public boolean implies(Permission permission) {
        if (!(permission instanceof SelectPermission)) return false;
        SelectPermission other = (SelectPermission) permission;
        return (actions.equals("*") || actions.equals(other.actions))
            && (getName().equals("*") || getName().equals(other.getName()));
    }

    public boolean equals(Object other) {
        return other instanceof SelectPermission && ((SelectPermission) other).actions.equals(actions)
            && ((SelectPermission) other).getName().equals(getName());
    }

    public int hashCode() {
        return 31 * actions.hashCode() + getName().hashCode();
    }

    public String getActions() {
        return actions;
    }
}
