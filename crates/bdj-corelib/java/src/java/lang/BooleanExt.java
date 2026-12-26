package java.lang;

final class BooleanExt {
    private BooleanExt() {}

    static Boolean valueOf(String text) {
        return Boolean.valueOf(Boolean.parseBoolean(text));
    }

    static boolean getBoolean(String name) {
        return Boolean.parseBoolean(NumberExt.property(name));
    }
}
