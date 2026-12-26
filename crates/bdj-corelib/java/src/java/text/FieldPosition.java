package java.text;

public class FieldPosition {
    private final Format.Field attribute;
    private final int field;
    private int beginIndex;
    private int endIndex;

    public FieldPosition(int field) {
        this(null, field);
    }

    public FieldPosition(Format.Field attribute) {
        this(attribute, -1);
    }

    public FieldPosition(Format.Field attribute, int fieldID) {
        this.attribute = attribute;
        field = fieldID;
    }

    public Format.Field getFieldAttribute() {
        return attribute;
    }

    public int getField() {
        return field;
    }

    public int getBeginIndex() {
        return beginIndex;
    }

    public int getEndIndex() {
        return endIndex;
    }

    public void setBeginIndex(int index) {
        beginIndex = index;
    }

    public void setEndIndex(int index) {
        endIndex = index;
    }

    /** Records the first occurrence of the field this position tracks. */
    void note(int found, int begin, int end) {
        int wanted = attribute == null ? field : attribute.number();
        if (found == wanted && endIndex == 0 && end > begin) {
            beginIndex = begin;
            endIndex = end;
        }
    }
}
