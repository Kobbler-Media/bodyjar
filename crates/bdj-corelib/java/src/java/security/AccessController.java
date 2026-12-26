package java.security;

/** Runs actions with the caller's own rights: no code on a disc has fewer than any other. */
public final class AccessController {
    private AccessController() {}

    public static AccessControlContext getContext() {
        return new AccessControlContext();
    }

    /** Denies nothing the context would not. */
    public static void checkPermission(Permission permission) throws AccessControlException {
        getContext().checkPermission(permission);
    }

    public static Object doPrivilegedWithCombiner(PrivilegedAction action) {
        return doPrivileged(action);
    }

    public static Object doPrivilegedWithCombiner(PrivilegedExceptionAction action) throws PrivilegedActionException {
        return doPrivileged(action);
    }

    public static Object doPrivileged(PrivilegedAction action) {
        return action.run();
    }

    public static Object doPrivileged(PrivilegedAction action, AccessControlContext context) {
        return action.run();
    }

    public static Object doPrivileged(PrivilegedExceptionAction action) throws PrivilegedActionException {
        try {
            return action.run();
        } catch (RuntimeException e) {
            throw e;
        } catch (Exception e) {
            throw new PrivilegedActionException(e);
        }
    }

    public static Object doPrivileged(PrivilegedExceptionAction action, AccessControlContext context)
            throws PrivilegedActionException {
        return doPrivileged(action);
    }
}
