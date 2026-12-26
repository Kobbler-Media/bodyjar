package java.util;

/** The HashMap members that need no native support; the class delegates to these. */
final class HashMapExt {
    private HashMapExt() {}

    static void checkSizing(int capacity, float loadFactor) {
        if (capacity < 0) {
            throw new IllegalArgumentException("Illegal initial capacity: " + capacity);
        }
        if (loadFactor <= 0 || Float.isNaN(loadFactor)) {
            throw new IllegalArgumentException("Illegal load factor: " + loadFactor);
        }
    }

    // The sizing arguments are hints: the table always starts at its default size.
    static void init(HashMap self, int initialCapacity) {
        checkSizing(initialCapacity, 0.75f);
    }

    static void init(HashMap self, int initialCapacity, float loadFactor) {
        checkSizing(initialCapacity, loadFactor);
    }

    static void init(HashMap self, Map m) {
        self.putAll(m);
    }

    static String toString(HashMap$Node self) {
        return self.getKey() + "=" + self.getValue();
    }

    static Object clone(HashMap self) {
        HashMap copy = emptyCopy(self);
        copy.putAll(self);
        return copy;
    }

    static HashMap emptyCopy(HashMap self) {
        HashMap copy = (HashMap) Shallow.copy(self);
        copy.table = null;
        copy.size = 0;
        copy.modCount = 0;
        copy.keySet = null;
        copy.values = null;
        copy.entrySet = null;
        return copy;
    }
}
