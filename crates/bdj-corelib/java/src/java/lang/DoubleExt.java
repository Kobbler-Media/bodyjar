package java.lang;

final class DoubleExt {
    private DoubleExt() {}

    static boolean isNaN(Double self) {
        return Double.isNaN(self.doubleValue());
    }

    static boolean isInfinite(Double self) {
        return Double.isInfinite(self.doubleValue());
    }
}
