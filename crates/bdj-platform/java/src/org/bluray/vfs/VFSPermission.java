package org.bluray.vfs;

import java.security.BasicPermission;
import java.security.Permission;

public class VFSPermission extends BasicPermission {
    public VFSPermission(String name) {
        super("*");
    }

    public VFSPermission(String name, String actions) {
        super("*", actions);
    }

    public boolean implies(Permission permission) {
        return permission instanceof VFSPermission;
    }
}
