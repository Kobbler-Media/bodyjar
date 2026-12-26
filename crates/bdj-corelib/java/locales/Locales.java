import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Locale;
import java.util.function.Function;

/** Writes java.util.LocaleNames: {@code java Locales.java ../src/java/util/LocaleNames.java}. */
class Locales {
    static String table(String[] codes, Function<String, String> row) {
        StringBuilder out = new StringBuilder("\n");
        String line = "            \"";
        String gap = "";
        for (String code : codes) {
            String entry = row.apply(code);
            if (line.length() + entry.length() > 114) {
                out.append(gap).append(line).append("\"\n");
                line = "            + \"";
            }
            line += entry;
        }
        return out.append(line).append('"').toString();
    }

    static String escape(String s) {
        StringBuilder out = new StringBuilder();
        for (char c : s.toCharArray()) {
            out.append(c < 128 ? String.valueOf(c) : String.format("\\u%04x", (int) c));
        }
        return out.toString();
    }

    public static void main(String[] args) throws Exception {
        String languages = table(Locale.getISOLanguages(), c -> {
            Locale l = Locale.of(c);
            return c + l.getISO3Language() + escape(l.getDisplayLanguage(Locale.ENGLISH)) + ";";
        });
        String countries = table(Locale.getISOCountries(), c -> {
            Locale l = Locale.of("", c);
            return c + l.getISO3Country() + escape(l.getDisplayCountry(Locale.ENGLISH)) + ";";
        });
        Files.writeString(Path.of(args[0]), """
                package java.util;

                /** The codes and English names of languages and countries; java/locales/Locales.java writes this. */
                final class LocaleNames {
                    /** The code, its three-letter form and the name, each ended by a semicolon. */
                    static final String LANGUAGES =%s;

                    static final String COUNTRIES =%s;

                    private LocaleNames() {}

                    private static int find(String table, String code) {
                        int at = table.startsWith(code) ? 0 : table.indexOf(";" + code) + 1;
                        return code.length() != 2 || at == 0 && !table.startsWith(code) ? -1 : at;
                    }

                    /** Null if the code is not known. */
                    static String name(String table, String code) {
                        int at = find(table, code);
                        return at < 0 ? null : table.substring(at + 5, table.indexOf(';', at));
                    }

                    static String three(String table, String code) {
                        int at = find(table, code);
                        return at < 0 ? null : table.substring(at + 2, at + 5);
                    }

                    static String[] codes(String table) {
                        StringTokenizer rows = new StringTokenizer(table, ";");
                        String[] out = new String[rows.countTokens()];
                        for (int i = 0; i < out.length; i++) {
                            out[i] = rows.nextToken().substring(0, 2);
                        }
                        return out;
                    }
                }
                """.formatted(languages, countries));
    }
}
