package java.text;

/** An attribute value that belongs to its whole range of text and to no part of it. */
public class Annotation {
    private final Object value;

    public Annotation(Object value) {
        this.value = value;
    }

    public Object getValue() {
        return value;
    }

    public String toString() {
        return getClass().getName() + "[value=" + value + "]";
    }
}
