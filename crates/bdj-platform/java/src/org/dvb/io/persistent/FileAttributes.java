package org.dvb.io.persistent;

import java.io.File;
import java.io.IOException;
import java.util.Date;
import java.util.HashMap;
import java.util.Map;

/** Attributes last as long as the disc plays: the host's storage has no place for them. */
public class FileAttributes {
    public static final int PRIORITY_LOW = 1;
    public static final int PRIORITY_MEDIUM = 2;
    public static final int PRIORITY_HIGH = 3;

    private static final Map SET = new HashMap();

    private Date expirationDate;
    private FileAccessPermissions permissions;
    private int priority;

    protected FileAttributes(Date expirationDate, FileAccessPermissions permissions, int priority) {
        this.expirationDate = expirationDate;
        this.permissions = permissions;
        this.priority = priority;
    }

    public Date getExpirationDate() {
        return expirationDate;
    }

    public void setExpirationDate(Date expirationDate) {
        this.expirationDate = expirationDate;
    }

    public FileAccessPermissions getPermissions() {
        return permissions;
    }

    public void setPermissions(FileAccessPermissions permissions) {
        this.permissions = permissions;
    }

    public int getPriority() {
        return priority;
    }

    public void setPriority(int priority) {
        this.priority = priority;
    }

    public static void setFileAttributes(FileAttributes attributes, File file) throws IOException {
        FileAttributes kept = new FileAttributes(attributes.expirationDate, attributes.permissions, attributes.priority);
        synchronized (SET) {
            SET.put(file.getAbsolutePath(), kept);
        }
    }

    public static FileAttributes getFileAttributes(File file) throws IOException {
        FileAttributes set;
        synchronized (SET) {
            set = (FileAttributes) SET.get(file.getAbsolutePath());
        }
        if (set != null) return new FileAttributes(set.expirationDate, set.permissions, set.priority);
        boolean r = file.canRead();
        boolean w = file.canWrite();
        return new FileAttributes(null, new FileAccessPermissions(r, w, r, w, r, w), PRIORITY_LOW);
    }

    public String toString() {
        return getClass().getName() + "[priority=" + priority + ",permissions=" + permissions
            + ",expirationDate=" + expirationDate + "]";
    }
}
