package javax.media;

import java.io.Serializable;
import java.net.MalformedURLException;
import java.net.URL;

public class MediaLocator implements Serializable {
    private String locatorString = "";
    private URL url;

    public MediaLocator(URL url) {
        this(url == null ? null : url.toString());
        this.url = url;
    }

    public MediaLocator(String locatorString) {
        if (locatorString != null) this.locatorString = locatorString.trim();
    }

    public URL getURL() throws MalformedURLException {
        if (url == null) url = new URL(locatorString);
        return url;
    }

    public String getProtocol() {
        int colon = locatorString.indexOf(':');
        return colon < 0 ? "" : locatorString.substring(0, colon);
    }

    public String getRemainder() {
        int colon = locatorString.indexOf(':');
        return colon < 0 ? "" : locatorString.substring(colon + 1);
    }

    public String toString() {
        return toExternalForm();
    }

    public String toExternalForm() {
        return locatorString;
    }
}
