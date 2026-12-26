package org.dvb.io.persistent;

public class FileAccessPermissions {
    private boolean readWorld;
    private boolean writeWorld;
    private boolean readOrganisation;
    private boolean writeOrganisation;
    private boolean readApplication;
    private boolean writeApplication;

    public FileAccessPermissions(boolean readWorld, boolean writeWorld, boolean readOrganisation,
            boolean writeOrganisation, boolean readApplication, boolean writeApplication) {
        setPermissions(readWorld, writeWorld, readOrganisation, writeOrganisation, readApplication, writeApplication);
    }

    public void setPermissions(boolean readWorld, boolean writeWorld, boolean readOrganisation,
            boolean writeOrganisation, boolean readApplication, boolean writeApplication) {
        this.readWorld = readWorld;
        this.writeWorld = writeWorld;
        this.readOrganisation = readOrganisation;
        this.writeOrganisation = writeOrganisation;
        this.readApplication = readApplication;
        this.writeApplication = writeApplication;
    }

    public boolean hasReadWorldAccessRight() {
        return readWorld;
    }

    public boolean hasWriteWorldAccessRight() {
        return writeWorld;
    }

    public boolean hasReadOrganisationAccessRight() {
        return readOrganisation;
    }

    public boolean hasWriteOrganisationAccessRight() {
        return writeOrganisation;
    }

    public boolean hasReadApplicationAccessRight() {
        return readApplication;
    }

    public boolean hasWriteApplicationAccessRight() {
        return writeApplication;
    }

    public String toString() {
        return getClass().getName() + "[rApp=" + readApplication + ",wApp=" + writeApplication
            + ",rOrg=" + readOrganisation + ",wOrg=" + writeOrganisation
            + ",rWorld=" + readWorld + ",wWorld=" + writeWorld + "]";
    }
}
