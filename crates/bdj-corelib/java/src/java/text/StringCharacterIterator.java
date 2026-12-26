package java.text;

public final class StringCharacterIterator implements CharacterIterator {
    private String text;
    private int begin;
    private int end;
    private int index;

    public StringCharacterIterator(String text) {
        this(text, 0);
    }

    public StringCharacterIterator(String text, int pos) {
        this(text, 0, text.length(), pos);
    }

    public StringCharacterIterator(String text, int begin, int end, int pos) {
        if (begin < 0 || begin > end || end > text.length()) {
            throw new IllegalArgumentException("Invalid substring range");
        }
        if (pos < begin || pos > end) {
            throw new IllegalArgumentException("Invalid position");
        }
        this.text = text;
        this.begin = begin;
        this.end = end;
        index = pos;
    }

    public void setText(String text) {
        this.text = text;
        begin = 0;
        end = text.length();
        index = 0;
    }

    public char first() {
        index = begin;
        return current();
    }

    public char last() {
        index = Math.max(begin, end - 1);
        return current();
    }

    public char setIndex(int p) {
        if (p < begin || p > end) {
            throw new IllegalArgumentException("Invalid index");
        }
        index = p;
        return current();
    }

    public char current() {
        return index < end ? text.charAt(index) : DONE;
    }

    public char next() {
        index = Math.min(index + 1, end);
        return current();
    }

    public char previous() {
        if (index == begin) {
            return DONE;
        }
        index--;
        return current();
    }

    public int getBeginIndex() {
        return begin;
    }

    public int getEndIndex() {
        return end;
    }

    public int getIndex() {
        return index;
    }

    public boolean equals(Object o) {
        if (!(o instanceof StringCharacterIterator)) {
            return false;
        }
        StringCharacterIterator other = (StringCharacterIterator) o;
        return text.equals(other.text) && index == other.index && begin == other.begin && end == other.end;
    }

    public int hashCode() {
        return text.hashCode() ^ index ^ begin ^ end;
    }

    public Object clone() {
        return new StringCharacterIterator(text, begin, end, index);
    }
}
