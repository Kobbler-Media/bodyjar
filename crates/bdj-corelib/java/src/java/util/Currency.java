package java.util;

import java.io.Serializable;

/** An ISO 4217 currency, with its English symbol in every locale. */
public final class Currency implements Serializable {
    private static final long serialVersionUID = -158308464356906721L;
    private static final Map known = new HashMap();

    private final String currencyCode;

    private Currency(String code) {
        currencyCode = code;
    }

    private static int row(String code) {
        return code.length() == 3 ? CurrencyNames.row(CurrencyNames.CODES, 4, code) : -1;
    }

    public static Currency getInstance(String code) {
        synchronized (known) {
            Currency c = (Currency) known.get(code);
            if (c == null) {
                if (row(code) < 0) {
                    throw new IllegalArgumentException(code);
                }
                c = new Currency(code);
                known.put(code, c);
            }
            return c;
        }
    }

    /** That of the locale's country; null for a territory without one. */
    public static Currency getInstance(Locale locale) {
        String country = locale.getCountry();
        if (country.length() != 2 || LocaleNames.name(LocaleNames.COUNTRIES, country) == null) {
            throw new IllegalArgumentException(country);
        }
        int at = CurrencyNames.row(CurrencyNames.COUNTRIES, 5, country);
        return at < 0 ? null : getInstance(CurrencyNames.COUNTRIES.substring(at + 2, at + 5));
    }

    public String getCurrencyCode() {
        return currencyCode;
    }

    /** -1 for what is not money, such as gold. */
    public int getDefaultFractionDigits() {
        char digits = CurrencyNames.CODES.charAt(row(currencyCode) + 3);
        return digits == '-' ? -1 : digits - '0';
    }

    public String getSymbol() {
        return getSymbol(Locale.getDefault());
    }

    public String getSymbol(Locale locale) {
        if (locale == null) {
            throw new NullPointerException();
        }
        String symbols = CurrencyNames.SYMBOLS;
        int at = symbols.startsWith(currencyCode) ? 0 : symbols.indexOf(";" + currencyCode) + 1;
        return at == 0 && !symbols.startsWith(currencyCode)
                ? currencyCode
                : symbols.substring(at + 3, symbols.indexOf(';', at));
    }

    public String toString() {
        return currencyCode;
    }

    private Object readResolve() {
        return getInstance(currencyCode);
    }
}
