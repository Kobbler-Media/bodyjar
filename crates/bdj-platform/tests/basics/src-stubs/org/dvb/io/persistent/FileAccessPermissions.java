package org.dvb.io.persistent;

public class FileAccessPermissions {
    public FileAccessPermissions(boolean readWorld, boolean writeWorld,
            boolean readOrganization, boolean writeOrganization,
            boolean readApplication, boolean writeApplication) { }
    public boolean hasReadWorldAccessRight() { return false; }
    public boolean hasWriteWorldAccessRight() { return false; }
    public boolean hasReadOrganisationAccessRight() { return false; }
    public boolean hasWriteOrganisationAccessRight() { return false; }
    public boolean hasReadApplicationAccessRight() { return false; }
    public boolean hasWriteApplicationAccessRight() { return false; }
    public void setPermissions(boolean readWorld, boolean writeWorld,
            boolean readOrganization, boolean writeOrganization,
            boolean readApplication, boolean writeApplication) { }
}
