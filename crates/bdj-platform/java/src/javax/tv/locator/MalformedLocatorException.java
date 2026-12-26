package javax.tv.locator;

public class MalformedLocatorException extends Exception {
    public MalformedLocatorException() {
    }

    public MalformedLocatorException(String reason) {
        super(reason);
    }
}
