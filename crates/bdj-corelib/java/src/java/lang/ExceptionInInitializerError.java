package java.lang;

public class ExceptionInInitializerError extends LinkageError {
    private static final long serialVersionUID = 1521711792217232256L;

    public ExceptionInInitializerError() {
        initCause(null);
    }

    public ExceptionInInitializerError(Throwable thrown) {
        initCause(thrown);
    }

    public ExceptionInInitializerError(String message) {
        super(message);
        initCause(null);
    }

    public Throwable getException() {
        return getCause();
    }
}
