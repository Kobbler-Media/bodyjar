package java.util;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamField;
import java.io.Serializable;

public final class Locale implements Cloneable, Serializable {
    public static final Locale ENGLISH = new Locale("en", "");
    public static final Locale FRENCH = new Locale("fr", "");
    public static final Locale GERMAN = new Locale("de", "");
    public static final Locale ITALIAN = new Locale("it", "");
    public static final Locale JAPANESE = new Locale("ja", "");
    public static final Locale KOREAN = new Locale("ko", "");
    public static final Locale CHINESE = new Locale("zh", "");
    public static final Locale SIMPLIFIED_CHINESE = new Locale("zh", "CN");
    public static final Locale TRADITIONAL_CHINESE = new Locale("zh", "TW");
    public static final Locale FRANCE = new Locale("fr", "FR");
    public static final Locale GERMANY = new Locale("de", "DE");
    public static final Locale ITALY = new Locale("it", "IT");
    public static final Locale JAPAN = new Locale("ja", "JP");
    public static final Locale KOREA = new Locale("ko", "KR");
    public static final Locale CHINA = SIMPLIFIED_CHINESE;
    public static final Locale PRC = SIMPLIFIED_CHINESE;
    public static final Locale TAIWAN = TRADITIONAL_CHINESE;
    public static final Locale UK = new Locale("en", "GB");
    public static final Locale US = new Locale("en", "US");
    public static final Locale CANADA = new Locale("en", "CA");
    public static final Locale CANADA_FRENCH = new Locale("fr", "CA");

    public static final Locale ROOT = new Locale("", "");

    private static final long serialVersionUID = 9149081749638150636L;
    private static final ObjectStreamField[] serialPersistentFields = {
        new ObjectStreamField("language", String.class), new ObjectStreamField("country", String.class),
        new ObjectStreamField("variant", String.class), new ObjectStreamField("hashcode", Integer.TYPE),
        new ObjectStreamField("script", String.class), new ObjectStreamField("extensions", String.class)
    };

    private static Locale current;

    private String language;
    private String country;
    private String variant;

    public Locale(String language) {
        this(language, "", "");
    }

    public Locale(String language, String country) {
        this(language, country, "");
    }

    public Locale(String language, String country, String variant) {
        this.language = language.toLowerCase();
        this.country = country.toUpperCase();
        this.variant = variant.toString();
    }

    public static synchronized Locale getDefault() {
        if (current == null) {
            current = new Locale(System.getProperty("user.language", "en"), System.getProperty("user.country", "US"));
        }
        return current;
    }

    public static synchronized void setDefault(Locale locale) {
        if (locale == null) {
            throw new NullPointerException();
        }
        current = locale;
    }

    public String getLanguage() {
        return language;
    }

    public String getCountry() {
        return country;
    }

    public String getVariant() {
        return variant;
    }

    /** The locales with constants here; dates and numbers read the same in all of them. */
    public static Locale[] getAvailableLocales() {
        return new Locale[] {
            CHINESE, SIMPLIFIED_CHINESE, TRADITIONAL_CHINESE, ENGLISH, CANADA, UK, US, FRENCH, CANADA_FRENCH, FRANCE, GERMAN,
            GERMANY, ITALIAN, ITALY, JAPANESE, JAPAN, KOREAN, KOREA
        };
    }

    public static String[] getISOLanguages() {
        return LocaleNames.codes(LocaleNames.LANGUAGES);
    }

    public static String[] getISOCountries() {
        return LocaleNames.codes(LocaleNames.COUNTRIES);
    }

    private String three(String table, String code, String key, String what) {
        String three = code.length() == 0 || code.length() == 3 ? code : LocaleNames.three(table, code);
        if (three == null) {
            throw new MissingResourceException("Couldn't find 3-letter " + what + " code for " + code,
                    "FormatData_" + this, key);
        }
        return three;
    }

    public String getISO3Language() {
        return three(LocaleNames.LANGUAGES, language, "ShortLanguage", "language");
    }

    public String getISO3Country() {
        return three(LocaleNames.COUNTRIES, country, "ShortCountry", "country");
    }

    public final String getDisplayLanguage() {
        return getDisplayLanguage(ENGLISH);
    }

    /** Names are known in English only. */
    public String getDisplayLanguage(Locale in) {
        in.getLanguage();
        String name = LocaleNames.name(LocaleNames.LANGUAGES, language);
        return name == null ? language : name;
    }

    public final String getDisplayCountry() {
        return getDisplayCountry(ENGLISH);
    }

    public String getDisplayCountry(Locale in) {
        in.getLanguage();
        String name = LocaleNames.name(LocaleNames.COUNTRIES, country);
        return name == null ? country : name;
    }

    public final String getDisplayVariant() {
        return variant;
    }

    public String getDisplayVariant(Locale in) {
        in.getLanguage();
        return variant;
    }

    public final String getDisplayName() {
        return getDisplayName(ENGLISH);
    }

    public String getDisplayName(Locale in) {
        String[] parts = {getDisplayLanguage(in), getDisplayCountry(in), getDisplayVariant(in)};
        String first = "";
        String rest = "";
        for (int i = 0; i < parts.length; i++) {
            if (first.length() == 0) {
                first = parts[i];
            } else if (parts[i].length() > 0) {
                rest += (rest.length() == 0 ? "" : ", ") + parts[i];
            }
        }
        return rest.length() == 0 ? first : first + " (" + rest + ")";
    }

    public String toString() {
        StringBuffer out = new StringBuffer(language);
        if (country.length() > 0 || language.length() > 0 && variant.length() > 0) {
            out.append('_').append(country);
        }
        if (variant.length() > 0 && (language.length() > 0 || country.length() > 0)) {
            out.append('_').append(variant);
        }
        return out.toString();
    }

    public Object clone() {
        return Shallow.copy(this);
    }

    private void writeObject(ObjectOutputStream out) throws IOException {
        ObjectOutputStream.PutField f = out.putFields();
        f.put("language", language);
        f.put("country", country);
        f.put("variant", variant);
        f.put("hashcode", -1);
        f.put("script", "");
        f.put("extensions", "");
        out.writeFields();
    }

    private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
        ObjectInputStream.GetField f = in.readFields();
        language = ((String) f.get("language", "")).toLowerCase();
        country = ((String) f.get("country", "")).toUpperCase();
        variant = (String) f.get("variant", "");
    }

    public int hashCode() {
        return (language.hashCode() * 31 + country.hashCode()) * 31 + variant.hashCode();
    }

    public boolean equals(Object o) {
        if (!(o instanceof Locale)) {
            return false;
        }
        Locale other = (Locale) o;
        return language.equals(other.language) && country.equals(other.country) && variant.equals(other.variant);
    }
}
