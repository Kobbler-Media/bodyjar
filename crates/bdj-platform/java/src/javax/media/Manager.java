package javax.media;

import java.io.IOException;
import java.net.MalformedURLException;
import java.net.URL;
import java.util.Vector;
import javax.media.protocol.DataSource;
import javax.media.protocol.URLDataSource;
import org.bodyjar.media.DiscPlayer;

public final class Manager {
    public static final String UNKNOWN_CONTENT_NAME = "unknown";

    private static final TimeBase CLOCK = new SystemTimeBase();

    public static Player createPlayer(URL sourceURL) throws IOException, NoPlayerException {
        return createPlayer(new MediaLocator(sourceURL));
    }

    public static Player createPlayer(MediaLocator sourceLocator) throws IOException, NoPlayerException {
        if (sourceLocator.getProtocol().equals("bd")) return DiscPlayer.create(sourceLocator);
        try {
            return createPlayer(createDataSource(sourceLocator));
        } catch (NoDataSourceException e) {
            throw new NoPlayerException("no data source for " + sourceLocator);
        }
    }

    public static Player createPlayer(DataSource source) throws IOException, NoPlayerException {
        if (source instanceof DiscSource) return DiscPlayer.create(source.getLocator());
        Vector handlers = getHandlerClassList(source.getContentType());
        for (int i = 0; i < handlers.size(); i++) {
            Object handler = instantiate((String) handlers.elementAt(i));
            if (!(handler instanceof Player) && !(handler instanceof MediaProxy)) continue;
            try {
                ((MediaHandler) handler).setSource(source);
                if (handler instanceof Player) return (Player) handler;
                return createPlayer(((MediaProxy) handler).getDataSource());
            } catch (MediaException e) {
                // The next handler may take it.
            }
        }
        return DiscPlayer.create(source.getLocator());
    }

    public static DataSource createDataSource(URL sourceURL) throws IOException, NoDataSourceException {
        return createDataSource(new MediaLocator(sourceURL));
    }

    public static DataSource createDataSource(MediaLocator sourceLocator)
            throws IOException, NoDataSourceException {
        if (sourceLocator.getProtocol().equals("bd")) return new DiscSource(sourceLocator);
        Vector sources = getDataSourceList(sourceLocator.getProtocol());
        for (int i = 0; i < sources.size(); i++) {
            Object source = instantiate((String) sources.elementAt(i));
            if (!(source instanceof DataSource)) continue;
            ((DataSource) source).setLocator(sourceLocator);
            ((DataSource) source).connect();
            return (DataSource) source;
        }
        URL url;
        try {
            url = sourceLocator.getURL();
        } catch (MalformedURLException e) {
            throw new NoDataSourceException("no data source for " + sourceLocator);
        }
        DataSource source = new URLDataSource(url);
        source.connect();
        return source;
    }

    /** An application class named by its registered package, or null. */
    private static Object instantiate(String name) {
        try {
            return Class.forName(name).newInstance();
        } catch (Exception e) {
            return null;
        } catch (LinkageError e) {
            return null;
        }
    }

    public static TimeBase getSystemTimeBase() {
        return CLOCK;
    }

    public static Vector getDataSourceList(String protocolName) {
        return getClassList(protocolName, PackageManager.getProtocolPrefixList(), "protocol", "DataSource");
    }

    public static Vector getHandlerClassList(String contentName) {
        StringBuffer name = new StringBuffer();
        for (int i = 0; i < contentName.length(); i++) {
            char c = contentName.charAt(i);
            boolean plain = c < 128 && Character.isLetterOrDigit(c) || c == '.';
            name.append(plain ? c : c == '/' ? '.' : '_');
        }
        return getClassList(name.toString(), PackageManager.getContentPrefixList(), "content", "Handler");
    }

    public static Vector getClassList(String contentName, Vector packages, String component2, String className) {
        Vector names = new Vector();
        for (int i = 0; i < packages.size(); i++) {
            names.addElement(packages.elementAt(i) + ".media." + component2 + "." + contentName + "." + className);
        }
        return names;
    }
}
