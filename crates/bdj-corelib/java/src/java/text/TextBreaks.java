package java.text;

/** Moves over boundaries found all at once when the text is set. */
final class TextBreaks extends BreakIterator {
    private final CharacterBreaks finder;
    private CharacterIterator text;
    private int[] boundaries;
    private int count;
    private int at;

    TextBreaks(CharacterBreaks finder) {
        this.finder = finder;
        setText("");
    }

    public CharacterIterator getText() {
        return text;
    }

    public void setText(CharacterIterator newText) {
        text = newText;
        int begin = newText.getBeginIndex();
        StringBuffer all = new StringBuffer();
        for (char c = newText.first(); newText.getIndex() < newText.getEndIndex(); c = newText.next()) {
            all.append(c);
        }
        newText.first();
        String s = all.toString();
        boundaries = new int[s.length() + 1];
        boundaries[0] = begin;
        count = 1;
        at = 0;
        for (int from = 0; from < s.length();) {
            from = finder.next(s, from);
            boundaries[count++] = begin + from;
        }
    }

    private int moveTo(int n) {
        if (n < 0 || n >= count) {
            at = n < 0 ? 0 : count - 1;
            return DONE;
        }
        at = n;
        return current();
    }

    public int first() {
        return moveTo(0);
    }

    public int last() {
        return moveTo(count - 1);
    }

    public int next(int n) {
        return moveTo(at + n);
    }

    public int next() {
        return moveTo(at + 1);
    }

    public int previous() {
        return moveTo(at - 1);
    }

    public int current() {
        return boundaries[at];
    }

    private void check(int offset) {
        if (offset < boundaries[0] || offset > boundaries[count - 1]) {
            throw new IllegalArgumentException("offset out of bounds");
        }
    }

    /** How many boundaries are at or before {@code offset}. */
    private int upTo(int offset) {
        int low = 0;
        int high = count;
        while (low < high) {
            int middle = (low + high) / 2;
            if (boundaries[middle] <= offset) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        return low;
    }

    public int following(int offset) {
        check(offset);
        return moveTo(upTo(offset));
    }

    public int preceding(int offset) {
        check(offset);
        return moveTo(upTo(offset - 1) - 1);
    }

    /** Also moves to the offset, or to the boundary after it. */
    public boolean isBoundary(int offset) {
        check(offset);
        int n = upTo(offset);
        if (boundaries[n - 1] == offset) {
            at = n - 1;
            return true;
        }
        at = n;
        return false;
    }

    public Object clone() {
        TextBreaks copy = (TextBreaks) super.clone();
        copy.text = (CharacterIterator) text.clone();
        return copy;
    }

    public boolean equals(Object o) {
        return o instanceof TextBreaks && finder.getClass() == ((TextBreaks) o).finder.getClass()
                && ((Object) text).equals(((TextBreaks) o).text);
    }

    public int hashCode() {
        return finder.getClass().hashCode() ^ count;
    }
}
