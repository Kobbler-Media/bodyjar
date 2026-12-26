package java.text;

final class Digits {
    private Digits() {}

    /** Exchanges the unquoted characters of a pattern that are in {@code from} for those in {@code to}. */
    static String translate(String pattern, String from, String to) {
        StringBuffer out = new StringBuffer();
        boolean quoted = false;
        for (int i = 0; i < pattern.length(); i++) {
            char c = pattern.charAt(i);
            quoted ^= c == '\'';
            int at = quoted ? -1 : from.indexOf(c);
            out.append(at < 0 ? c : to.charAt(at));
        }
        return out.toString();
    }

    /** The magnitude of a finite double in plain notation with exactly {@code places} fraction digits. */
    static native String fixed(double value, int places);
}
