package javax.tv.locator;

public abstract class LocatorFactory {
    protected LocatorFactory() {
    }

    public static LocatorFactory getInstance() {
        return new DiscLocatorFactory();
    }

    public abstract Locator createLocator(String locatorString) throws MalformedLocatorException;

    public abstract Locator[] transformLocator(Locator source) throws InvalidLocatorException;
}
