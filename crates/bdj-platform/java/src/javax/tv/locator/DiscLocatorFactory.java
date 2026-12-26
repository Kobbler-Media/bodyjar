package javax.tv.locator;

import org.bluray.net.BDLocator;

public class DiscLocatorFactory extends LocatorFactory {
    public Locator createLocator(String url) throws MalformedLocatorException {
        if (!url.startsWith("bd:/")) return new PlainLocator(url);
        try {
            return new BDLocator(url);
        } catch (org.davic.net.InvalidLocatorException e) {
            throw new MalformedLocatorException(url);
        }
    }

    public Locator[] transformLocator(Locator source) throws InvalidLocatorException {
        if (source == null) throw new NullPointerException("source");
        if (source instanceof BDLocator) return new Locator[] {source};
        throw new InvalidLocatorException(source, "not a disc locator");
    }
}
