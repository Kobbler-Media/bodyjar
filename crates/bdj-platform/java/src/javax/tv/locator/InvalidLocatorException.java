package javax.tv.locator;

public class InvalidLocatorException extends Exception {
    private final Locator locator;

    public InvalidLocatorException(Locator locator) {
        this.locator = locator;
    }

    public InvalidLocatorException(Locator locator, String reason) {
        super(reason);
        this.locator = locator;
    }

    public Locator getInvalidLocator() {
        return locator;
    }
}
