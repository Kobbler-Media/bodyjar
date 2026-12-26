package java.security;

import java.io.Serializable;
import java.util.Enumeration;

public abstract class PermissionCollection implements Serializable {
    private volatile boolean readOnly;

    public abstract void add(Permission permission);

    public abstract boolean implies(Permission permission);

    public abstract Enumeration elements();

    public void setReadOnly() {
        readOnly = true;
    }

    public boolean isReadOnly() {
        return readOnly;
    }

    final void checkWritable() {
        if (readOnly) {
            throw new SecurityException("attempt to add a Permission to a readonly PermissionCollection");
        }
    }

    public String toString() {
        StringBuffer out = new StringBuffer(super.toString()).append(" (\n");
        for (Enumeration all = elements(); all.hasMoreElements();) {
            out.append(' ').append(all.nextElement()).append('\n');
        }
        return out.append(")\n").toString();
    }
}
