package java.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.AllPermission;
import java.security.Permission;
import java.text.ParseException;
import java.text.SimpleDateFormat;
import java.util.Locale;
import java.util.Map;

public abstract class URLConnection {
    private static final String[] TYPES = {
        ".txt", "text/plain", ".html", "text/html", ".htm", "text/html", ".xml", "application/xml", ".gif", "image/gif",
        ".jpg", "image/jpeg", ".jpeg", "image/jpeg", ".png", "image/png", ".zip", "application/zip",
        ".bin", "application/octet-stream",
    };

    private static final String[] DATES = {"EEE, dd MMM yyyy HH:mm:ss z", "EEEE, dd-MMM-yy HH:mm:ss z", "EEE MMM d HH:mm:ss yyyy"};

    private static boolean defaultUseCaches = true;
    private static boolean defaultAllowUserInteraction;
    private static ContentHandlerFactory contentHandlers;
    private static FileNameMap fileNameMap;

    protected URL url;
    protected boolean doInput = true;
    protected boolean doOutput;
    protected boolean allowUserInteraction = defaultAllowUserInteraction;
    protected boolean useCaches = defaultUseCaches;
    protected long ifModifiedSince;
    protected boolean connected;

    private final Headers request = new Headers();
    private int connectTimeout;
    private int readTimeout;

    protected URLConnection(URL url) {
        this.url = url;
    }

    public abstract void connect() throws IOException;

    public static synchronized FileNameMap getFileNameMap() {
        if (fileNameMap == null) {
            fileNameMap = new FileNameMap() {
                public String getContentTypeFor(String fileName) {
                    return typeOf(fileName);
                }
            };
        }
        return fileNameMap;
    }

    public static synchronized void setFileNameMap(FileNameMap map) {
        fileNameMap = map;
    }

    public static synchronized void setContentHandlerFactory(ContentHandlerFactory factory) {
        if (contentHandlers != null) {
            throw new Error("factory already defined");
        }
        contentHandlers = factory;
    }

    public static String guessContentTypeFromStream(InputStream in) throws IOException {
        return StreamTypes.guess(in);
    }

    public static String guessContentTypeFromName(String name) {
        return getFileNameMap().getContentTypeFor(name);
    }

    private static String typeOf(String name) {
        for (int i = 0; i < TYPES.length; i += 2) {
            if (name.toLowerCase().endsWith(TYPES[i])) {
                return TYPES[i + 1];
            }
        }
        return null;
    }

    private ContentHandler handler() throws IOException {
        // A connection that fails should say why, not that it has no type.
        getInputStream();
        String type = getContentType();
        if (type == null) {
            throw new UnknownServiceException("no content-type");
        }
        ContentHandler found = contentHandlers == null ? null : contentHandlers.createContentHandler(type);
        return found != null ? found : new ContentHandler() {
            public Object getContent(URLConnection connection) throws IOException {
                return connection.getInputStream();
            }
        };
    }

    /** The input stream, unless a factory knows the content's type. */
    public Object getContent() throws IOException {
        return handler().getContent(this);
    }

    public Object getContent(Class[] classes) throws IOException {
        return handler().getContent(this, classes);
    }

    public Permission getPermission() throws IOException {
        return new AllPermission();
    }

    public URL getURL() {
        return url;
    }

    public InputStream getInputStream() throws IOException {
        throw new UnknownServiceException("protocol doesn't support input");
    }

    public OutputStream getOutputStream() throws IOException {
        throw new UnknownServiceException("protocol doesn't support output");
    }

    public String getHeaderField(String name) {
        return null;
    }

    public String getHeaderField(int n) {
        return null;
    }

    public String getHeaderFieldKey(int n) {
        return null;
    }

    public int getHeaderFieldInt(String name, int missing) {
        try {
            return Integer.parseInt(getHeaderField(name));
        } catch (NumberFormatException e) {
            return missing;
        }
    }

    public long getHeaderFieldDate(String name, long missing) {
        String value = getHeaderField(name);
        for (int i = 0; value != null && i < DATES.length; i++) {
            try {
                return new SimpleDateFormat(DATES[i], Locale.US).parse(value).getTime();
            } catch (ParseException e) {
                // Perhaps it is in the next of the forms HTTP allows.
            }
        }
        return missing;
    }

    public Map getHeaderFields() {
        Headers all = new Headers();
        for (int i = 0; getHeaderField(i) != null; i++) {
            if (getHeaderFieldKey(i) != null) {
                all.add(getHeaderFieldKey(i), getHeaderField(i));
            }
        }
        return all.asMap();
    }

    public Map getRequestProperties() {
        checkNotConnected();
        return request.asMap();
    }

    /** Has no effect, as in every version since 1.3. */
    public static void setDefaultRequestProperty(String key, String value) {}

    public static String getDefaultRequestProperty(String key) {
        return null;
    }

    public static void setDefaultAllowUserInteraction(boolean value) {
        defaultAllowUserInteraction = value;
    }

    public static boolean getDefaultAllowUserInteraction() {
        return defaultAllowUserInteraction;
    }

    public int getContentLength() {
        return getHeaderFieldInt("content-length", -1);
    }

    public String getContentType() {
        return getHeaderField("content-type");
    }

    public String getContentEncoding() {
        return getHeaderField("content-encoding");
    }

    public long getLastModified() {
        return 0;
    }

    public long getDate() {
        return 0;
    }

    public long getExpiration() {
        return 0;
    }

    private void checkNotConnected() {
        if (connected) {
            throw new IllegalStateException("Already connected");
        }
    }

    public void setRequestProperty(String key, String value) {
        checkNotConnected();
        if (key == null) {
            throw new NullPointerException("key is null");
        }
        request.set(key, value);
    }

    public void addRequestProperty(String key, String value) {
        checkNotConnected();
        if (key == null) {
            throw new NullPointerException("key is null");
        }
        request.add(key, value);
    }

    public String getRequestProperty(String key) {
        checkNotConnected();
        return key == null ? null : request.get(key);
    }

    public void setDoInput(boolean value) {
        checkNotConnected();
        doInput = value;
    }

    public boolean getDoInput() {
        return doInput;
    }

    public void setDoOutput(boolean value) {
        checkNotConnected();
        doOutput = value;
    }

    public boolean getDoOutput() {
        return doOutput;
    }

    public void setUseCaches(boolean value) {
        checkNotConnected();
        useCaches = value;
    }

    public boolean getUseCaches() {
        return useCaches;
    }

    public void setDefaultUseCaches(boolean value) {
        defaultUseCaches = value;
    }

    public boolean getDefaultUseCaches() {
        return defaultUseCaches;
    }

    public void setAllowUserInteraction(boolean value) {
        checkNotConnected();
        allowUserInteraction = value;
    }

    public boolean getAllowUserInteraction() {
        return allowUserInteraction;
    }

    public void setIfModifiedSince(long value) {
        checkNotConnected();
        ifModifiedSince = value;
    }

    public long getIfModifiedSince() {
        return ifModifiedSince;
    }

    private static int checkedTimeout(int millis) {
        if (millis < 0) {
            throw new IllegalArgumentException("timeouts can't be negative");
        }
        return millis;
    }

    public void setConnectTimeout(int millis) {
        connectTimeout = checkedTimeout(millis);
    }

    public int getConnectTimeout() {
        return connectTimeout;
    }

    public void setReadTimeout(int millis) {
        readTimeout = checkedTimeout(millis);
    }

    public int getReadTimeout() {
        return readTimeout;
    }

    public String toString() {
        return getClass().getName() + ":" + url;
    }
}
