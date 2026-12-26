package javax.tv.locator;

public class PlainLocator implements Locator {
    private final String url;

    public PlainLocator(String url) {
        this.url = url;
    }

    public boolean hasMultipleTransformations() {
        return false;
    }

    public String toExternalForm() {
        return url;
    }

    public String toString() {
        return url;
    }

    public int hashCode() {
        return url == null ? 0 : url.hashCode();
    }

    public boolean equals(Object other) {
        if (!(other instanceof Locator)) return false;
        String form = ((Locator) other).toExternalForm();
        return url == null ? form == null : url.equals(form);
    }
}
