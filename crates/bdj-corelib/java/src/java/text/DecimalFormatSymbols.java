package java.text;

import java.io.Serializable;
import java.util.Currency;
import java.util.Locale;

/** English symbols whatever the locale: the runtime carries no other locale data. */
public final class DecimalFormatSymbols implements Cloneable, Serializable {
    private char zeroDigit = '0';
    private char groupingSeparator = ',';
    private char decimalSeparator = '.';
    private char percent = '%';
    private char minusSign = '-';
    private String infinity = "\u221e";
    private String nan = "NaN";
    private String currencySymbol = "$";
    private String internationalCurrencySymbol = "USD";
    private Currency currency = Currency.getInstance("USD");
    private String exponentSeparator = "E";
    private char monetaryDecimalSeparator = '.';
    private char perMill = '\u2030';
    private char patternSeparator = ';';
    private char digit = '#';

    public DecimalFormatSymbols() {}

    public DecimalFormatSymbols(Locale locale) {}

    public static DecimalFormatSymbols getInstance() {
        return new DecimalFormatSymbols();
    }

    public static DecimalFormatSymbols getInstance(Locale locale) {
        return new DecimalFormatSymbols();
    }

    public static Locale[] getAvailableLocales() {
        return new Locale[] {Locale.US};
    }

    public char getZeroDigit() {
        return zeroDigit;
    }

    public void setZeroDigit(char c) {
        zeroDigit = c;
    }

    public char getGroupingSeparator() {
        return groupingSeparator;
    }

    public void setGroupingSeparator(char c) {
        groupingSeparator = c;
    }

    public char getDecimalSeparator() {
        return decimalSeparator;
    }

    public void setDecimalSeparator(char c) {
        decimalSeparator = c;
    }

    public char getPercent() {
        return percent;
    }

    public void setPercent(char c) {
        percent = c;
    }

    public char getMinusSign() {
        return minusSign;
    }

    public void setMinusSign(char c) {
        minusSign = c;
    }

    public String getInfinity() {
        return infinity;
    }

    public void setInfinity(String s) {
        infinity = s;
    }

    public String getNaN() {
        return nan;
    }

    public void setNaN(String s) {
        nan = s;
    }

    public String getCurrencySymbol() {
        return currencySymbol;
    }

    public void setCurrencySymbol(String s) {
        currencySymbol = s;
    }

    public char getDigit() {
        return digit;
    }

    public void setDigit(char value) {
        digit = value;
    }

    public char getPatternSeparator() {
        return patternSeparator;
    }

    public void setPatternSeparator(char value) {
        patternSeparator = value;
    }

    public char getPerMill() {
        return perMill;
    }

    public void setPerMill(char value) {
        perMill = value;
    }

    public char getMonetaryDecimalSeparator() {
        return monetaryDecimalSeparator;
    }

    public void setMonetaryDecimalSeparator(char value) {
        monetaryDecimalSeparator = value;
    }

    public String getExponentSeparator() {
        return exponentSeparator;
    }

    public void setExponentSeparator(String value) {
        exponentSeparator = value;
    }

    public String getInternationalCurrencySymbol() {
        return internationalCurrencySymbol;
    }

    public void setInternationalCurrencySymbol(String value) {
        internationalCurrencySymbol = value;
        try {
            currency = Currency.getInstance(value);
            currencySymbol = currency.getSymbol();
        } catch (IllegalArgumentException e) {
            // A symbol of the application's own.
        }
    }

    public Currency getCurrency() {
        return currency;
    }

    public void setCurrency(Currency currency) {
        setInternationalCurrencySymbol(currency.getCurrencyCode());
    }

    private String localized() {
        return "" + zeroDigit + digit + groupingSeparator + decimalSeparator + patternSeparator + percent + perMill
                + minusSign;
    }

    String localize(String pattern) {
        return Digits.translate(pattern, "0#,.;%\u2030-", localized());
    }

    String unlocalize(String pattern) {
        return Digits.translate(pattern, localized(), "0#,.;%\u2030-");
    }

    public Object clone() {
        return super.clone();
    }
}
