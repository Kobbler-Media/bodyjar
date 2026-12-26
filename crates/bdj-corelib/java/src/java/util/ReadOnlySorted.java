package java.util;

/** The unmodifiable views of sorted collections. */
final class ReadOnlySorted {
    private ReadOnlySorted() {}

    static class SetView extends ReadOnly.SetView implements SortedSet {
        private final SortedSet s;

        SetView(SortedSet s) {
            super(s);
            this.s = s;
        }

        public Comparator comparator() {
            return s.comparator();
        }

        public SortedSet subSet(Object from, Object to) {
            return new SetView(s.subSet(from, to));
        }

        public SortedSet headSet(Object to) {
            return new SetView(s.headSet(to));
        }

        public SortedSet tailSet(Object from) {
            return new SetView(s.tailSet(from));
        }

        public Object first() {
            return s.first();
        }

        public Object last() {
            return s.last();
        }
    }

    static class MapView extends ReadOnly.MapView implements SortedMap {
        private final SortedMap m;

        MapView(SortedMap m) {
            super(m);
            this.m = m;
        }

        public Comparator comparator() {
            return m.comparator();
        }

        public SortedMap subMap(Object from, Object to) {
            return new MapView(m.subMap(from, to));
        }

        public SortedMap headMap(Object to) {
            return new MapView(m.headMap(to));
        }

        public SortedMap tailMap(Object from) {
            return new MapView(m.tailMap(from));
        }

        public Object firstKey() {
            return m.firstKey();
        }

        public Object lastKey() {
            return m.lastKey();
        }
    }
}
