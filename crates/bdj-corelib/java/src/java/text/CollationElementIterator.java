package java.text;

import java.util.Vector;

public final class CollationElementIterator {
    public static final int NULLORDER = -1;

    private final CollationTable table;
    private int[] orders;
    private Vector offsets;
    private int at;

    CollationElementIterator(String text, CollationTable table) {
        this.table = table;
        setText(text);
    }

    CollationElementIterator(CharacterIterator text, CollationTable table) {
        this.table = table;
        setText(text);
    }

    public void setText(String text) {
        offsets = new Vector();
        orders = table.orders(text, offsets);
        at = 0;
    }

    public void setText(CharacterIterator text) {
        StringBuffer all = new StringBuffer();
        for (char c = text.first(); text.getIndex() < text.getEndIndex(); c = text.next()) {
            all.append(c);
        }
        setText(all.toString());
    }

    public void reset() {
        at = 0;
    }

    public int next() {
        return at < orders.length ? orders[at++] : NULLORDER;
    }

    public int previous() {
        return at > 0 ? orders[--at] : NULLORDER;
    }

    public int getOffset() {
        return ((Integer) offsets.elementAt(at)).intValue();
    }

    /** Moves to the first element at or after {@code offset}. */
    public void setOffset(int offset) {
        at = 0;
        while (at < orders.length && getOffset() < offset) {
            at++;
        }
    }

    /** How many elements a character that ends in {@code order} may have. */
    public int getMaxExpansion(int order) {
        return table.maxExpansion(order);
    }

    public static int primaryOrder(int order) {
        return order >>> 16;
    }

    public static short secondaryOrder(int order) {
        return (short) (order >> 8 & 255);
    }

    public static short tertiaryOrder(int order) {
        return (short) (order & 255);
    }
}
