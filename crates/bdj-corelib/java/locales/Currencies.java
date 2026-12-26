import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Currency;
import java.util.Locale;
import java.util.stream.Stream;

/** Writes java.util.CurrencyNames: {@code java Currencies.java ../src/java/util/CurrencyNames.java}. */
class Currencies {
    static String table(Stream<String> rows) {
        StringBuilder out = new StringBuilder("\n            \"");
        int[] width = {0};
        rows.sorted().forEach(row -> {
            if (width[0] + row.length() > 95) {
                out.append("\"\n            + \"");
                width[0] = 0;
            }
            width[0] += row.length();
            for (char c : row.toCharArray()) {
                out.append(c < 128 ? String.valueOf(c) : String.format("\\u%04x", (int) c));
            }
        });
        return out.append('"').toString();
    }

    static char digits(Currency c) {
        int digits = c.getDefaultFractionDigits();
        return digits < 0 ? '-' : (char) ('0' + digits);
    }

    public static void main(String[] args) throws Exception {
        String codes = table(Currency.getAvailableCurrencies().stream().map(c -> c.getCurrencyCode() + digits(c)));
        String countries = table(Stream.of(Locale.getISOCountries())
                .filter(c -> Currency.getInstance(Locale.of("", c)) != null)
                .map(c -> c + Currency.getInstance(Locale.of("", c))));
        String symbols = table(Currency.getAvailableCurrencies().stream()
                .filter(c -> !c.getSymbol(Locale.US).equals(c.getCurrencyCode()))
                .map(c -> c.getCurrencyCode() + c.getSymbol(Locale.US) + ";"));
        Files.writeString(Path.of(args[0]), """
                package java.util;

                /** What is known of currencies; java/locales/Currencies.java writes this. */
                final class CurrencyNames {
                    /** The code, and the digits of its fraction or '-'. */
                    static final String CODES =%s;

                    /** The country, and the code. */
                    static final String COUNTRIES =%s;

                    /** The code, the English symbol and a semicolon, unless the symbol is the code. */
                    static final String SYMBOLS =%s;

                    private CurrencyNames() {}

                    /** Where the row of {@code width} characters that begins with {@code key} is, or -1. */
                    static int row(String table, int width, String key) {
                        for (int i = 0; i < table.length(); i += width) {
                            if (table.startsWith(key, i)) {
                                return i;
                            }
                        }
                        return -1;
                    }
                }
                """.formatted(codes, countries, symbols));
    }
}
