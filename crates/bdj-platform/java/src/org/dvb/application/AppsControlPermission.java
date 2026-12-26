package org.dvb.application;

import java.security.BasicPermission;
import java.security.Permission;

/** Every instance grants the same thing: control over all applications. */
public final class AppsControlPermission extends BasicPermission {
    public AppsControlPermission() {
        super("*");
    }

    public AppsControlPermission(String name, String actions) {
        super("*");
    }

    public String getActions() {
        return null;
    }

    public boolean implies(Permission permission) {
        return permission instanceof AppsControlPermission;
    }

    public boolean equals(Object other) {
        return other instanceof AppsControlPermission;
    }

    public int hashCode() {
        return 0;
    }
}
