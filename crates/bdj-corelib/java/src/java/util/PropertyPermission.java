package java.util;

import java.security.BasicPermission;
import java.security.Permission;

public final class PropertyPermission extends BasicPermission {
    private static final long serialVersionUID = 885438825399942851L;

    private final boolean read;
    private final boolean write;

    public PropertyPermission(String name, String actions) {
        super(name, actions);
        boolean reads = false;
        boolean writes = false;
        for (StringTokenizer words = new StringTokenizer(actions, ",", true); words.hasMoreTokens();) {
            String word = words.nextToken().trim().toLowerCase();
            if (word.equals("read")) {
                reads = true;
            } else if (word.equals("write")) {
                writes = true;
            } else {
                throw new IllegalArgumentException("invalid permission: " + actions);
            }
            if (words.hasMoreTokens()) {
                words.nextToken();
                if (!words.hasMoreTokens()) {
                    throw new IllegalArgumentException("invalid permission: " + actions);
                }
            }
        }
        if (!reads && !writes) {
            throw new IllegalArgumentException("invalid actions mask");
        }
        read = reads;
        write = writes;
    }

    public boolean implies(Permission other) {
        if (!(other instanceof PropertyPermission)) {
            return false;
        }
        PropertyPermission p = (PropertyPermission) other;
        return (read || !p.read) && (write || !p.write) && super.implies(p);
    }

    public boolean equals(Object o) {
        return o instanceof PropertyPermission && getName().equals(((PropertyPermission) o).getName())
                && getActions().equals(((PropertyPermission) o).getActions());
    }

    public int hashCode() {
        return getName().hashCode();
    }

    public String getActions() {
        return !write ? "read" : !read ? "write" : "read,write";
    }
}
