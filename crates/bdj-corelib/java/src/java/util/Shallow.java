package java.util;

/** {@code Object.clone} for the collections' own clone methods, keeping the receiver's class. */
final class Shallow {
    private Shallow() {}

    static native Object copy(Object o);
}
