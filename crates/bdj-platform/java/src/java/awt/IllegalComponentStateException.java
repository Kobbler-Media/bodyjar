package java.awt;

/** A component is not in a state for the request. */
public class IllegalComponentStateException extends IllegalStateException {
    public IllegalComponentStateException() {}

    public IllegalComponentStateException(String message) {
        super(message);
    }
}
