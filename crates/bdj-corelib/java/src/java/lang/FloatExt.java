package java.lang;

final class FloatExt {
    private FloatExt() {}

    static boolean isNaN(Float self) {
        return Float.isNaN(self.floatValue());
    }

    static boolean isInfinite(Float self) {
        return Float.isInfinite(self.floatValue());
    }
}
