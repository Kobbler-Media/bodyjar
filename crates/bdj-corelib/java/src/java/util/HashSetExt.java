package java.util;

/** The HashSet members that need no native support; the class delegates to these. */
final class HashSetExt {
    private HashSetExt() {}

    static void init(HashSet self, int initialCapacity) {
        self.map = new HashMap(initialCapacity);
    }

    static void init(HashSet self, int initialCapacity, float loadFactor) {
        self.map = new HashMap(initialCapacity, loadFactor);
    }

    static void init(HashSet self, Collection c) {
        self.map = new HashMap();
        self.addAll(c);
    }

    static Object clone(HashSet self) {
        HashSet copy = (HashSet) Shallow.copy(self);
        copy.map = (HashMap) self.map.clone();
        return copy;
    }
}
