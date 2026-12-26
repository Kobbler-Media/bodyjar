package java.security;

public class PrivilegedActionException extends Exception {
    private final Exception exception;

    public PrivilegedActionException(Exception exception) {
        super((Throwable) null);
        this.exception = exception;
    }

    public Exception getException() {
        return exception;
    }

    public Throwable getCause() {
        return exception;
    }

    public String toString() {
        return getClass().getName() + ": " + exception;
    }
}
