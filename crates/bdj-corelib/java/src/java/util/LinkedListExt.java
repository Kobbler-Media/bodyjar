package java.util;

final class LinkedListExt {
    private LinkedListExt() {}

    static void init(LinkedList self, Collection c) {
        self.addAll(c);
    }

    static Object remove(LinkedList self) {
        return self.removeFirst();
    }

    static boolean removeFirstOccurrence(LinkedList self, Object o) {
        return self.remove(o);
    }

    static boolean removeLastOccurrence(LinkedList self, Object o) {
        for (ListIterator it = self.listIterator(self.size()); it.hasPrevious();) {
            if (KeyValue.same(o, it.previous())) {
                it.remove();
                return true;
            }
        }
        return false;
    }
}
