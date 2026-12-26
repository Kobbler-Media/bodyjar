package java.util;

import java.io.IOException;
import java.io.InputStream;
import java.io.Reader;

public class PropertyResourceBundle extends ResourceBundle {
    private final Properties contents = new Properties();

    public PropertyResourceBundle(InputStream stream) throws IOException {
        contents.load(stream);
    }

    public PropertyResourceBundle(Reader reader) throws IOException {
        contents.load(reader);
    }

    public Object handleGetObject(String key) {
        if (key == null) {
            throw new NullPointerException();
        }
        return contents.get(key);
    }

    protected Set handleKeySet() {
        return contents.keySet();
    }

    public Enumeration getKeys() {
        return Collections.enumeration(keySet());
    }
}
