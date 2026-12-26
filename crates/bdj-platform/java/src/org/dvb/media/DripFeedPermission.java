package org.dvb.media;

import java.security.BasicPermission;
import java.security.Permission;

public class DripFeedPermission extends BasicPermission {
    public DripFeedPermission(String name) {
        super(name);
    }

    public DripFeedPermission(String name, String actions) {
        super(name, actions);
    }

    public boolean implies(Permission permission) {
        return permission instanceof DripFeedPermission;
    }
}
