package java.lang;

final class CharacterExt {
    private CharacterExt() {}

    static char[] toChars(int point) {
        char[] out = new char[Character.charCount(point)];
        toChars(point, out, 0);
        return out;
    }

    static int toChars(int point, char[] out, int at) {
        if (point < 0 || point > Character.MAX_CODE_POINT) {
            throw new IllegalArgumentException(
                    "Not a valid Unicode code point: 0x" + Integer.toHexString(point).toUpperCase());
        }
        if (point < Character.MIN_SUPPLEMENTARY_CODE_POINT) {
            out[at] = (char) point;
            return 1;
        }
        out[at + 1] = (char) (Character.MIN_LOW_SURROGATE + (point & 0x3ff));
        out[at] = (char) (Character.MIN_HIGH_SURROGATE + (point - 0x10000 >> 10));
        return 2;
    }
}
