package java.util;

/** The Vector members that need no native support; the class delegates to these. */
final class VectorExt {
    private VectorExt() {}

    static Object firstElement(Vector self) {
        if (self.elementCount == 0) {
            throw new NoSuchElementException();
        }
        return self.elementData[0];
    }

    static Object lastElement(Vector self) {
        if (self.elementCount == 0) {
            throw new NoSuchElementException();
        }
        return self.elementData[self.elementCount - 1];
    }

    static void setElementAt(Vector self, Object o, int index) {
        if (index >= self.elementCount) {
            throw new ArrayIndexOutOfBoundsException(index + " >= " + self.elementCount);
        }
        self.elementData[index] = o;
    }

    static void copyInto(Vector self, Object[] anArray) {
        System.arraycopy(self.elementData, 0, anArray, 0, self.elementCount);
    }

    static void removeAllElements(Vector self) {
        self.clear();
    }

    static Object remove(Vector self, int index) {
        Object old = self.get(index);
        self.removeElementAt(index);
        return old;
    }

    static boolean addAll(Vector self, int index, Collection c) {
        if (index < 0 || index > self.elementCount) {
            throw new ArrayIndexOutOfBoundsException(index);
        }
        Object[] added = c.toArray();
        self.ensureCapacity(self.elementCount + added.length);
        System.arraycopy(self.elementData, index, self.elementData, index + added.length, self.elementCount - index);
        System.arraycopy(added, 0, self.elementData, index, added.length);
        self.elementCount += added.length;
        return added.length > 0;
    }

    static int indexOf(Vector self, Object o, int from) {
        for (int i = from; i < self.elementCount; i++) {
            if (o == null ? self.elementData[i] == null : o.equals(self.elementData[i])) {
                return i;
            }
        }
        return -1;
    }

    static int lastIndexOf(Vector self, Object o) {
        return lastIndexOf(self, o, self.elementCount - 1);
    }

    static int lastIndexOf(Vector self, Object o, int from) {
        if (from >= self.elementCount) {
            throw new IndexOutOfBoundsException(from + " >= " + self.elementCount);
        }
        for (int i = from; i >= 0; i--) {
            if (o == null ? self.elementData[i] == null : o.equals(self.elementData[i])) {
                return i;
            }
        }
        return -1;
    }

    static void ensureCapacity(Vector self, int minCapacity) {
        self.modCount++;
        int capacity = self.elementData.length;
        if (minCapacity > capacity) {
            int grown = capacity + (self.capacityIncrement > 0 ? self.capacityIncrement : capacity);
            self.elementData = Arrays.copyOf(self.elementData, Math.max(minCapacity, grown));
        }
    }
}
