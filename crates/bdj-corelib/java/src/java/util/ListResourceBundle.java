package java.util;

public abstract class ListResourceBundle extends ResourceBundle {
    private Map contents;

    public ListResourceBundle() {}

    protected abstract Object[][] getContents();

    private synchronized Map contents() {
        if (contents == null) {
            Object[][] pairs = getContents();
            Map all = new HashMap();
            for (int i = 0; i < pairs.length; i++) {
                if (pairs[i][0] == null || pairs[i][1] == null) {
                    throw new NullPointerException();
                }
                all.put(pairs[i][0], pairs[i][1]);
            }
            contents = all;
        }
        return contents;
    }

    public final Object handleGetObject(String key) {
        if (key == null) {
            throw new NullPointerException();
        }
        return contents().get(key);
    }

    protected Set handleKeySet() {
        return contents().keySet();
    }

    public Enumeration getKeys() {
        return Collections.enumeration(keySet());
    }
}
