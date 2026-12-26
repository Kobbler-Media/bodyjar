package javax.tv.media;

// Compile-time stub; the platform supplies the real class.

import java.security.Permission;

public class MediaSelectPermission extends Permission {

    public MediaSelectPermission(String locator, String actions) {
        super(locator);
    }

    public boolean implies(Permission p) {
        return false;
    }

    public String getActions() {
        return "";
    }

    public int hashCode() {
        return 0;
    }

    public boolean equals(Object o) {
        return o instanceof MediaSelectPermission;
    }
}