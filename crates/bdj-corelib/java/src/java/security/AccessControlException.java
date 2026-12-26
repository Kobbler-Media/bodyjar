package java.security;

public class AccessControlException extends SecurityException {
    private Permission perm;

    public AccessControlException(String message) {
        super(message);
    }

    public AccessControlException(String message, Permission perm) {
        super(message);
        this.perm = perm;
    }

    public Permission getPermission() {
        return perm;
    }
}
