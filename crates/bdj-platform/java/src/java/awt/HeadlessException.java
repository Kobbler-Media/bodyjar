package java.awt;

/** Something needs a display, keyboard or mouse there is not. */
public class HeadlessException extends UnsupportedOperationException {
    public HeadlessException() {}

    public HeadlessException(String message) {
        super(message);
    }
}
