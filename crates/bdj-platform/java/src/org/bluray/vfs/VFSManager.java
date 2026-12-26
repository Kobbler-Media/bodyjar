package org.bluray.vfs;

import java.io.File;

/** The disc's clips as an application sees them; bodyjar plays no virtual packages. */
public class VFSManager {
    public static final int STABLE = 1;
    public static final int PREPARING = 2;
    public static final int PREPARED = 3;
    public static final int UPDATING = 4;

    private static VFSManager instance;

    protected VFSManager() {
    }

    public static synchronized VFSManager getInstance() {
        if (instance == null) instance = new VFSManager();
        return instance;
    }

    /** Clips are only disabled in a virtual package, so this never succeeds. */
    public boolean disableClip(String streamfile) {
        return false;
    }

    public boolean enableClip(String streamfile) {
        return exists(streamfile);
    }

    public String[] getDisabledClipIDs() {
        return new String[0];
    }

    public int getState() {
        return STABLE;
    }

    public boolean isEnabledClip(String clipID) {
        return exists(clipID + ".m2ts");
    }

    private static boolean exists(String streamfile) {
        String root = System.getProperty("bluray.vfs.root", "");
        if (root.endsWith("/")) root = root.substring(0, root.length() - 1);
        return new File(root + "/BDMV/STREAM/" + streamfile).isFile();
    }

    public void requestUpdating(String manifestfile, String signaturefile, boolean initBackupRegs)
            throws PreparingFailedException {
        throw new PreparingFailedException("virtual packages are not supported");
    }
}
