package java.lang;

final class ByteExt {
    private ByteExt() {}

    static Byte decode(String text) {
        return NumberExt.decodeByte(text);
    }
}
