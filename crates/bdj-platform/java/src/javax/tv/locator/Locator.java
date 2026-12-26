package javax.tv.locator;

public interface Locator {
    String toExternalForm();

    boolean hasMultipleTransformations();

    boolean equals(Object object);

    int hashCode();

    String toString();
}
