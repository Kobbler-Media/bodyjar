package java.net;

import java.io.Serializable;
import java.security.Permission;
import java.security.PermissionCollection;
import java.util.Enumeration;
import java.util.Vector;

/** Access to {@code host[:ports]}, where the host may start with "*." and the ports be a range. */
public final class SocketPermission extends Permission implements Serializable {
    private static final String[] ACTIONS = {"connect", "listen", "accept", "resolve"};
    private static final int RESOLVE = 8;

    private final int mask;
    private final String host;
    private final int low;
    private final int high;

    public SocketPermission(String host, String action) {
        super(host == null || host.length() == 0 ? "localhost" : host);
        mask = mask(action);
        String name = getName();
        int bracket = name.startsWith("[") ? name.indexOf(']') : 0;
        int colon = name.indexOf(':', Math.max(0, bracket));
        this.host = (colon < 0 ? name : name.substring(0, colon)).toLowerCase();
        String ports = colon < 0 ? "" : name.substring(colon + 1);
        int dash = ports.indexOf('-');
        try {
            low = ports.length() == 0 || dash == 0 ? 0
                    : Integer.parseInt(dash < 0 ? ports : ports.substring(0, dash));
            high = ports.length() == 0 || dash == ports.length() - 1 ? 65535 : Integer.parseInt(ports.substring(dash + 1));
        } catch (NumberFormatException e) {
            throw new IllegalArgumentException("invalid port range: " + ports);
        }
        if (low > high || low < 0 || high > 65535) {
            throw new IllegalArgumentException("invalid port range: " + ports);
        }
    }

    /** Every action includes resolving the name. */
    private static int mask(String actions) {
        int mask = RESOLVE;
        for (int from = 0; from <= actions.length();) {
            int comma = actions.indexOf(',', from);
            comma = comma < 0 ? actions.length() : comma;
            String action = actions.substring(from, comma).trim().toLowerCase();
            int bit = 0;
            for (int i = 0; i < ACTIONS.length; i++) {
                bit |= ACTIONS[i].equals(action) ? 1 << i : 0;
            }
            if (bit == 0) {
                throw new IllegalArgumentException("invalid permission: " + actions);
            }
            mask |= bit;
            from = comma + 1;
        }
        return mask;
    }

    private static InetAddress address(String host) {
        try {
            return InetAddress.getByName(host);
        } catch (UnknownHostException e) {
            return null;
        }
    }

    private boolean coversHost(SocketPermission other) {
        if (host.equals("*") || host.equals(other.host)) {
            return true;
        }
        if (host.startsWith("*.")) {
            return other.host.endsWith(host.substring(1));
        }
        InetAddress mine = address(host);
        return mine != null && !other.host.startsWith("*") && mine.equals(address(other.host));
    }

    private boolean covers(SocketPermission other) {
        // Resolving involves no port.
        return (other.mask == RESOLVE || low <= other.low && high >= other.high) && coversHost(other);
    }

    public boolean implies(Permission permission) {
        if (!(permission instanceof SocketPermission)) {
            return false;
        }
        SocketPermission other = (SocketPermission) permission;
        return (mask & other.mask) == other.mask && covers(other);
    }

    public boolean equals(Object o) {
        if (!(o instanceof SocketPermission)) {
            return false;
        }
        SocketPermission other = (SocketPermission) o;
        return mask == other.mask && low == other.low && high == other.high && host.equals(other.host);
    }

    public int hashCode() {
        return host.hashCode();
    }

    public String getActions() {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < ACTIONS.length; i++) {
            if ((mask & 1 << i) != 0) {
                out.append(out.length() == 0 ? "" : ",").append(ACTIONS[i]);
            }
        }
        return out.toString();
    }

    /** Several of its permissions together may grant what none does alone. */
    public PermissionCollection newPermissionCollection() {
        return new PermissionCollection() {
            private final Vector all = new Vector();

            public void add(Permission permission) {
                if (!(permission instanceof SocketPermission)) {
                    throw new IllegalArgumentException("invalid permission: " + permission);
                }
                if (isReadOnly()) {
                    throw new SecurityException("attempt to add a Permission to a readonly PermissionCollection");
                }
                all.addElement(permission);
            }

            public boolean implies(Permission permission) {
                if (!(permission instanceof SocketPermission)) {
                    return false;
                }
                SocketPermission wanted = (SocketPermission) permission;
                int granted = 0;
                for (int i = 0; i < all.size(); i++) {
                    SocketPermission each = (SocketPermission) all.elementAt(i);
                    granted |= each.covers(wanted) ? each.mask : 0;
                }
                return (granted & wanted.mask) == wanted.mask;
            }

            public Enumeration elements() {
                return all.elements();
            }
        };
    }
}
