package org.bluray.vfs;

public class VirtualFileSystem {
    public static VirtualFileSystem getInstance() { return null; }
    public int setVirtualPackage(String path, boolean psrBackup) { return 0; }
    public int cacheBdRomFile(String relPath, String cachePath) { return 0; }
    public String[] listBdFiles(String path, boolean bdRomOnly) { return null; }
}
