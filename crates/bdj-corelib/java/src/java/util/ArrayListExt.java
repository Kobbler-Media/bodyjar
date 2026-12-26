package java.util;

/** The ArrayList members that need no native support; the class delegates to these. */
final class ArrayListExt {
    private ArrayListExt() {}

    static void init(ArrayList self, Collection c) {
        self.elementData = c.toArray();
        self.size = self.elementData.length;
        if (self.elementData.getClass() != Object[].class) {
            Object[] plain = new Object[self.size];
            System.arraycopy(self.elementData, 0, plain, 0, self.size);
            self.elementData = plain;
        }
    }

    static void trimToSize(ArrayList self) {
        self.modCount++;
        self.elementData = self.toArray();
    }

    static void ensureCapacity(ArrayList self, int minCapacity) {
        self.modCount++;
        int capacity = self.elementData.length;
        if (minCapacity > capacity) {
            self.elementData = Arrays.copyOf(self.elementData, Math.max(minCapacity, capacity + (capacity >> 1)));
        }
    }
}
