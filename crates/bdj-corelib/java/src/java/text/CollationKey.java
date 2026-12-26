package java.text;

public abstract class CollationKey implements Comparable {
    static final int LESS = -1;
    static final int EQUAL = 0;
    static final int GREATER = 1;

    private final String source;

    protected CollationKey(String source) {
        if (source == null) {
            throw new NullPointerException();
        }
        this.source = source;
    }

    public abstract int compareTo(CollationKey target);

    public int compareTo(Object o) {
        return compareTo((CollationKey) o);
    }

    public String getSourceString() {
        return source;
    }

    public abstract byte[] toByteArray();
}
