package javax.tv.media;

import java.io.Serializable;
import java.security.Permission;
import javax.tv.locator.Locator;

public final class MediaSelectPermission extends Permission implements Serializable {
    private final String locator;

    public MediaSelectPermission(Locator locator) {
        this(locator == null ? "*" : locator.toExternalForm(), "");
    }

    public MediaSelectPermission(String locator, String actions) {
        super("javax.tv.media.MediaSelectPermission");
        if (locator == null) throw new NullPointerException("locator");
        this.locator = locator;
    }

    public boolean implies(Permission permission) {
        if (permission == null) throw new NullPointerException("permission");
        return permission instanceof MediaSelectPermission && (locator.equals("*") || equals(permission));
    }

    public boolean equals(Object other) {
        return other instanceof MediaSelectPermission && ((MediaSelectPermission) other).locator.equals(locator);
    }

    public int hashCode() {
        return locator.hashCode();
    }

    public String getActions() {
        return "";
    }
}
