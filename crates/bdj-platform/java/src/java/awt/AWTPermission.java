package java.awt;

import java.security.BasicPermission;

/** Use of the window system beyond an application's own windows. */
public final class AWTPermission extends BasicPermission {
    public AWTPermission(String name) {
        super(name);
    }

    public AWTPermission(String name, String actions) {
        super(name, actions);
    }
}
