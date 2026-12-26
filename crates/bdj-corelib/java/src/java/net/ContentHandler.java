package java.net;

import java.io.IOException;

public abstract class ContentHandler {
    public abstract Object getContent(URLConnection connection) throws IOException;

    /** The content if it is of one of {@code classes}, or null. */
    public Object getContent(URLConnection connection, Class[] classes) throws IOException {
        Object content = getContent(connection);
        for (int i = 0; i < classes.length; i++) {
            if (classes[i].isInstance(content)) {
                return content;
            }
        }
        return null;
    }
}
