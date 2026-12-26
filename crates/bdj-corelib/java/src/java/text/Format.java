package java.text;

import java.io.Serializable;
import java.text.AttributedCharacterIterator.Attribute;

public abstract class Format implements Serializable, Cloneable {
    /** Names a part of formatted text. */
    public static class Field extends Attribute {
        protected Field(String name) {
            super(name);
        }

        /** The number the field also goes by in its format, or -1. */
        int number() {
            return -1;
        }
    }

    protected Format() {}

    public final String format(Object obj) {
        return format(obj, new StringBuffer(), new FieldPosition(0)).toString();
    }

    public abstract StringBuffer format(Object obj, StringBuffer out, FieldPosition pos);

    public abstract Object parseObject(String source, ParsePosition pos);

    public Object parseObject(String source) throws ParseException {
        ParsePosition pos = new ParsePosition(0);
        Object result = parseObject(source, pos);
        if (pos.index == 0) {
            throw new ParseException("Format.parseObject(String) failed", pos.errorIndex);
        }
        return result;
    }

    public Object clone() {
        return super.clone();
    }
}
