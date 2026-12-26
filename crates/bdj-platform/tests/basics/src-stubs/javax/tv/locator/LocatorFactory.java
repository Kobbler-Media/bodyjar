package javax.tv.locator;

public abstract class LocatorFactory {
    public static native LocatorFactory getInstance();

    public abstract Locator createLocator(String url);

    public abstract Locator[] transformLocator(Locator locator);
}
