package org.dvb.io.persistent;

public class FileAttributes {
    public static final int PRIORITY_LOW = 1;
    public static final int PRIORITY_MEDIUM = 2;
    public static final int PRIORITY_HIGH = 3;
    public static FileAttributes getFileAttributes(java.io.File f) throws java.io.IOException { return null; }
    public FileAccessPermissions getPermissions() { return null; }
    public void setPermissions(FileAccessPermissions p) { }
    public int getPriority() { return 0; }
    public void setPriority(int p) { }
}
