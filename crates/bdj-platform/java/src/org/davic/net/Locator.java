package org.davic.net;

public class Locator implements javax.tv.locator.Locator {
    protected String url;

    public Locator(String url) {
        this.url = url;
    }

    public String toString() {
        return url;
    }

    public String toExternalForm() {
        return url;
    }

    public boolean hasMultipleTransformations() {
        return false;
    }

    public int hashCode() {
        return toExternalForm().hashCode();
    }

    public boolean equals(Object other) {
        return other instanceof Locator && url != null
            && url.equals(((Locator) other).toExternalForm());
    }
}
