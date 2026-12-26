package java.lang;

final class ShortExt {
    private ShortExt() {}

    static Short decode(String text) {
        return NumberExt.decodeShort(text);
    }

    static short reverseBytes(short n) {
        return (short) (n << 8 | n >> 8 & 0xff);
    }
}
