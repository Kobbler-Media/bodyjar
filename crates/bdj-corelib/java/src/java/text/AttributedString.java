package java.text;

import java.text.AttributedCharacterIterator.Attribute;
import java.util.Iterator;
import java.util.Map;
import java.util.Set;
import java.util.Vector;

public class AttributedString {
    /** One attribute over one range; a later span hides an earlier one of the same attribute. */
    static final class Span {
        final Attribute key;
        final Object value;
        final int begin;
        final int end;

        Span(Attribute key, Object value, int begin, int end) {
            this.key = key;
            this.value = value;
            this.begin = begin;
            this.end = end;
        }
    }

    private final String text;
    private final Vector spans = new Vector();

    public AttributedString(String text) {
        if (text == null) {
            throw new NullPointerException();
        }
        this.text = text;
    }

    public AttributedString(String text, Map attributes) {
        this(text);
        if (text.length() == 0) {
            if (attributes.isEmpty()) {
                return;
            }
            throw new IllegalArgumentException("Can't add attribute to 0-length text");
        }
        addAttributes(attributes, 0, text.length());
    }

    public AttributedString(AttributedCharacterIterator text) {
        this(text, text.getBeginIndex(), text.getEndIndex(), null);
    }

    public AttributedString(AttributedCharacterIterator text, int begin, int end) {
        this(text, begin, end, null);
    }

    /** Copies the range with the given attributes, or all for null; annotations it cuts are left out. */
    public AttributedString(AttributedCharacterIterator text, int begin, int end, Attribute[] attributes) {
        if (begin < text.getBeginIndex() || end > text.getEndIndex() || begin > end) {
            throw new IllegalArgumentException("Invalid substring range");
        }
        StringBuffer copy = new StringBuffer();
        text.setIndex(begin);
        for (int i = begin; i < end; i++) {
            copy.append(text.current());
            text.next();
        }
        this.text = copy.toString();
        if (attributes == null) {
            Set keys = text.getAllAttributeKeys();
            attributes = (Attribute[]) keys.toArray(new Attribute[keys.size()]);
        }
        for (int k = 0; k < attributes.length; k++) {
            for (int at = begin; at < end;) {
                text.setIndex(at);
                int limit = text.getRunLimit(attributes[k]);
                Object value = text.getAttribute(attributes[k]);
                boolean cut = text.getRunStart(attributes[k]) < begin || limit > end;
                if (value != null && !(cut && value instanceof Annotation)) {
                    spans.addElement(new Span(attributes[k], value, at - begin, Math.min(limit, end) - begin));
                }
                at = limit;
            }
        }
    }

    public void addAttribute(Attribute attribute, Object value) {
        if (text.length() == 0) {
            throw new IllegalArgumentException("Can't add attribute to 0-length text");
        }
        addAttribute(attribute, value, 0, text.length());
    }

    public void addAttribute(Attribute attribute, Object value, int begin, int end) {
        if (attribute == null) {
            throw new NullPointerException();
        }
        if (begin < 0 || end > text.length() || begin >= end) {
            throw new IllegalArgumentException("Invalid substring range");
        }
        spans.addElement(new Span(attribute, value, begin, end));
    }

    public void addAttributes(Map attributes, int begin, int end) {
        if (begin < 0 || end > text.length() || begin > end || begin == end && !attributes.isEmpty()) {
            throw new IllegalArgumentException(begin == end ? "Can't add attribute to 0-length text"
                    : "Invalid substring range");
        }
        for (Iterator entries = attributes.entrySet().iterator(); entries.hasNext();) {
            Map.Entry entry = (Map.Entry) entries.next();
            addAttribute((Attribute) entry.getKey(), entry.getValue(), begin, end);
        }
    }

    public AttributedCharacterIterator getIterator() {
        return getIterator(null, 0, text.length());
    }

    public AttributedCharacterIterator getIterator(Attribute[] attributes) {
        return getIterator(attributes, 0, text.length());
    }

    /** {@code attributes} is only a hint of what the caller will ask for. */
    public AttributedCharacterIterator getIterator(Attribute[] attributes, int begin, int end) {
        Span[] copy = new Span[spans.size()];
        spans.copyInto(copy);
        return new SpanIterator(text, copy, begin, end);
    }
}
