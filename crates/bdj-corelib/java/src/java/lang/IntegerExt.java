package java.lang;

final class IntegerExt {
    private IntegerExt() {}

    static Integer decode(String text) {
        return NumberExt.decodeInt(text);
    }

    static Integer getInteger(String name) {
        return getInteger(name, null);
    }

    static Integer getInteger(String name, int otherwise) {
        Integer value = getInteger(name, null);
        return value == null ? Integer.valueOf(otherwise) : value;
    }

    static Integer getInteger(String name, Integer otherwise) {
        String text = NumberExt.property(name);
        try {
            return text == null ? otherwise : decode(text);
        } catch (NumberFormatException e) {
            return otherwise;
        }
    }

    static int highestOneBit(int n) {
        return n & Integer.MIN_VALUE >>> Integer.numberOfLeadingZeros(n);
    }

    static int lowestOneBit(int n) {
        return n & -n;
    }

    static int reverseBytes(int n) {
        return n << 24 | (n & 0xff00) << 8 | n >> 8 & 0xff00 | n >>> 24;
    }
}
