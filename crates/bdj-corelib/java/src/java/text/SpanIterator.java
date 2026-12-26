package java.text;

import java.text.AttributedString.Span;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;

/** Iterates over text whose attributes are spans; index and limits are those of the whole text. */
final class SpanIterator implements AttributedCharacterIterator {
    private final StringCharacterIterator text;
    private final Span[] spans;

    SpanIterator(String text, Span[] spans, int begin, int end) {
        this(new StringCharacterIterator(text, begin, end, begin), spans);
    }

    private SpanIterator(StringCharacterIterator text, Span[] spans) {
        this.text = text;
        this.spans = spans;
    }

    private Span spanAt(Attribute key, int index) {
        for (int i = spans.length - 1; i >= 0; i--) {
            Span s = spans[i];
            if (s.key == key && s.begin <= index && index < s.end) {
                return s;
            }
        }
        return null;
    }

    private Object valueAt(Attribute key, int index) {
        Span s = spanAt(key, index);
        return s == null ? null : s.value;
    }

    /** Whether every wanted attribute, all of them for null, is the same at both places. */
    private boolean alike(Set wanted, int a, int b) {
        for (int i = 0; i < spans.length; i++) {
            if (wanted == null || wanted.contains(spans[i].key)) {
                Object here = valueAt(spans[i].key, a);
                Object there = valueAt(spans[i].key, b);
                if (here == null ? there != null : !here.equals(there)) {
                    return false;
                }
            }
        }
        return true;
    }

    public int getRunStart() {
        return getRunStart((Set) null);
    }

    public int getRunStart(Attribute attribute) {
        return getRunStart(Collections.singleton(attribute));
    }

    public int getRunStart(Set attributes) {
        int at = getIndex();
        while (at > getBeginIndex() && at < getEndIndex()) {
            int edge = getBeginIndex();
            for (int i = 0; i < spans.length; i++) {
                edge = spans[i].begin < at ? Math.max(edge, spans[i].begin) : edge;
                edge = spans[i].end < at ? Math.max(edge, spans[i].end) : edge;
            }
            // Attributes only change at a span's edge.
            if (isEdge(at) && !alike(attributes, at - 1, getIndex())) {
                return at;
            }
            at = edge;
        }
        return at;
    }

    private boolean isEdge(int at) {
        for (int i = 0; i < spans.length; i++) {
            if (spans[i].begin == at || spans[i].end == at) {
                return true;
            }
        }
        return false;
    }

    public int getRunLimit() {
        return getRunLimit((Set) null);
    }

    public int getRunLimit(Attribute attribute) {
        return getRunLimit(Collections.singleton(attribute));
    }

    public int getRunLimit(Set attributes) {
        int at = getIndex();
        while (at < getEndIndex()) {
            int edge = getEndIndex();
            for (int i = 0; i < spans.length; i++) {
                edge = spans[i].begin > at ? Math.min(edge, spans[i].begin) : edge;
                edge = spans[i].end > at ? Math.min(edge, spans[i].end) : edge;
            }
            at = edge;
            if (at < getEndIndex() && !alike(attributes, at, getIndex())) {
                return at;
            }
        }
        return at;
    }

    public Map getAttributes() {
        Map out = new HashMap();
        for (int i = 0; i < spans.length; i++) {
            Object value = getAttribute(spans[i].key);
            if (value != null) {
                out.put(spans[i].key, value);
            }
        }
        return out;
    }

    public Object getAttribute(Attribute attribute) {
        Span s = spanAt(attribute, getIndex());
        // An annotation holds for its whole range or not at all.
        boolean cut = s != null && (s.begin < getBeginIndex() || s.end > getEndIndex());
        return s == null || cut && s.value instanceof Annotation ? null : s.value;
    }

    public Set getAllAttributeKeys() {
        Set out = new HashSet();
        for (int i = 0; i < spans.length; i++) {
            if (spans[i].begin < getEndIndex() && spans[i].end > getBeginIndex()) {
                out.add(spans[i].key);
            }
        }
        return out;
    }

    public char first() {
        return text.first();
    }

    public char last() {
        return text.last();
    }

    public char current() {
        return text.current();
    }

    public char next() {
        return text.next();
    }

    public char previous() {
        return text.previous();
    }

    public char setIndex(int position) {
        return text.setIndex(position);
    }

    public int getBeginIndex() {
        return text.getBeginIndex();
    }

    public int getEndIndex() {
        return text.getEndIndex();
    }

    public int getIndex() {
        return text.getIndex();
    }

    public Object clone() {
        return new SpanIterator((StringCharacterIterator) text.clone(), spans);
    }
}
