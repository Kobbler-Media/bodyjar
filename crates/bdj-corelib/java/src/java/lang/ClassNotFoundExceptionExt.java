package java.lang;

final class ClassNotFoundExceptionExt {
    private ClassNotFoundExceptionExt() {}

    static Throwable getException(ClassNotFoundException self) {
        return self.getCause();
    }
}
