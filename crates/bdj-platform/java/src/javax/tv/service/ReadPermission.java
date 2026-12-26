package javax.tv.service;

import java.io.Serializable;
import java.security.Permission;
import javax.tv.locator.Locator;

public final class ReadPermission extends Permission implements Serializable {
    private final String locator;

    public ReadPermission(Locator locator) {
        this(locator == null ? "*" : locator.toExternalForm(), "");
    }

    public ReadPermission(String locator, String actions) {
        super(locator);
        if (locator == null) throw new NullPointerException("locator");
        this.locator = locator;
    }

    public boolean implies(Permission permission) {
        if (permission == null) throw new NullPointerException("permission");
        return permission instanceof ReadPermission && (locator.equals("*") || equals(permission));
    }

    public boolean equals(Object other) {
        return other instanceof ReadPermission && ((ReadPermission) other).locator.equals(locator);
    }

    public int hashCode() {
        return locator.hashCode();
    }

    public String getActions() {
        return "";
    }
}
