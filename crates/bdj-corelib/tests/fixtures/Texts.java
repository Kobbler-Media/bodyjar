package fix;

import java.text.DateFormat;
import java.text.DecimalFormat;
import java.text.DecimalFormatSymbols;
import java.text.FieldPosition;
import java.text.MessageFormat;
import java.text.NumberFormat;
import java.text.ParseException;
import java.text.ParsePosition;
import java.text.SimpleDateFormat;
import java.util.Currency;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public class Texts {
    /** 2009-02-03 04:05:06.078 GMT, a Tuesday. */
    private static final Date WHEN = new Date(1233633906078L);

    static String datePatterns() {
        String[] patterns = {
            "yyyy-MM-dd'T'HH:mm:ss.SSS", "yy/M/d h:m:s a", "EEEE, d MMMM yyyy G", "EEE MMM dd", "D w W F k K hh",
            "HH 'o''clock' z", "Z", "yyyyMMddHHmmss", "zzzz", "y",
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < patterns.length; i++) {
            SimpleDateFormat f = new SimpleDateFormat(patterns[i], Locale.ENGLISH);
            out.append(f.format(WHEN)).append('/');
            f.setTimeZone(TimeZone.getTimeZone("GMT-5:30"));
            out.append(f.format(WHEN)).append(';');
        }
        return out.toString();
    }

    static String dateStyles() {
        return Fix.of(DateFormat.getDateInstance(DateFormat.FULL, Locale.US).format(WHEN),
                DateFormat.getDateInstance(DateFormat.LONG, Locale.US).format(WHEN),
                DateFormat.getDateInstance().format(WHEN), DateFormat.getDateInstance(DateFormat.SHORT).format(WHEN),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return DateFormat.getDateInstance(9);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new SimpleDateFormat("yyyy b");
                    }
                }));
    }

    static String dateParsing() throws Exception {
        String[][] cases = {
            {"yyyy-MM-dd'T'HH:mm:ss", "2009-02-03T04:05:06"}, {"EEE, d MMM yyyy HH:mm:ss Z", "Tue, 3 Feb 2009 04:05:06 +0130"},
            {"EEE, dd MMM yyyy HH:mm:ss z", "Tue, 03 Feb 2009 04:05:06 GMT"}, {"yyyyMMddHHmm", "200902030405"},
            {"M/d/yy h:mm a", "2/3/09 12:05 PM"}, {"M/d/yy", "2/3/98"}, {"MMMM d, yyyy", "february 30, 2009"},
            {"yyyy-MM-dd", "2009-02-03 trailing"}, {"HH:mm z", "10:00 GMT-02:30"}, {"yyyy DDD", "2009 034"},
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < cases.length; i++) {
            out.append(new SimpleDateFormat(cases[i][0], Locale.US).parse(cases[i][1]).getTime()).append(';');
        }
        SimpleDateFormat windowed = new SimpleDateFormat("yy");
        windowed.set2DigitYearStart(new Date(0));
        out.append(windowed.parse("69").getTime()).append(windowed.parse("71").getTime());
        return out.toString();
    }

    static String dateParseFailures() {
        SimpleDateFormat strict = new SimpleDateFormat("yyyy-MM-dd", Locale.US);
        strict.setLenient(false);
        String[] texts = {"2009-02-30", "2009-xx-01", "2009/02/01", "", "2009-02-28"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < texts.length; i++) {
            ParsePosition pos = new ParsePosition(0);
            out.append(strict.parse(texts[i], pos) == null).append(pos.getIndex()).append(',')
                    .append(pos.getErrorIndex()).append(';');
        }
        try {
            strict.parse("nope");
        } catch (ParseException e) {
            out.append(e.getMessage()).append(e.getErrorOffset());
        }
        return out.toString();
    }

    static String numbers() {
        double[] values = {0, -0.4, 0.5, 1.5, 2.5, 1234567.891, -1234.5, 0.125, 0.375, 1e20, 1.005, Double.NaN,
            Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY};
        String[] patterns = {"0", "#", "#.##", "0.00", "#,##0.###", "#.00", "0000.0#", "#,##0.00;(#,##0.00)", "#0.0%",
            "'#'0 'kg'", "\u00a4#,##0.00", "0."};
        DecimalFormatSymbols us = new DecimalFormatSymbols(Locale.US);
        StringBuffer out = new StringBuffer();
        for (int p = 0; p < patterns.length; p++) {
            DecimalFormat f = new DecimalFormat(patterns[p], us);
            for (int v = 0; v < values.length; v++) {
                out.append(f.format(values[v])).append(' ');
            }
            out.append(f.format(-1234567L)).append(' ').append(f.format(0L)).append(';');
        }
        return out.toString();
    }

    static String numberInstances() {
        NumberFormat n = NumberFormat.getInstance();
        n.setMinimumIntegerDigits(6);
        n.setMaximumFractionDigits(1);
        n.setMinimumFractionDigits(1);
        NumberFormat i = NumberFormat.getIntegerInstance(Locale.US);
        NumberFormat few = NumberFormat.getInstance();
        few.setMaximumIntegerDigits(2);
        few.setGroupingUsed(false);
        FieldPosition pos = new FieldPosition(NumberFormat.FRACTION_FIELD);
        new DecimalFormat("0.00").format(12.5, new StringBuffer(), pos);
        return Fix.of(n.format(1234.56), i.format(2.5), i.format(3.5), NumberFormat.getPercentInstance().format(0.256),
                NumberFormat.getCurrencyInstance(Locale.US).format(1234.5), few.format(12345), n.format(new Integer(7)),
                pos.getBeginIndex(), pos.getEndIndex(), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return n.format("text");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new DecimalFormat("0.0.0");
                    }
                }));
    }

    static String currencies() {
        String[] codes = {"EUR", "USD", "JPY", "KWD", "XAU", "CHF", "GBP"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < codes.length; i++) {
            Currency c = Currency.getInstance(codes[i]);
            out.append(c).append(c.getDefaultFractionDigits()).append(c.getSymbol(Locale.US)).append(' ');
        }
        String[] countries = Locale.getISOCountries();
        for (int i = 0; i < countries.length; i++) {
            out.append(Currency.getInstance(new Locale("", countries[i])));
        }
        DecimalFormat f = (DecimalFormat) NumberFormat.getCurrencyInstance(Locale.US);
        out.append(f.getCurrency()).append(f.getCurrency() == Currency.getInstance(Locale.US));
        f.setCurrency(Currency.getInstance("EUR"));
        out.append(f.format(-2.5)).append(f.getDecimalFormatSymbols().getInternationalCurrencySymbol());
        DecimalFormatSymbols symbols = new DecimalFormatSymbols(Locale.US);
        symbols.setInternationalCurrencySymbol("GBP");
        out.append(symbols.getCurrency()).append(symbols.getCurrencySymbol());
        symbols.setInternationalCurrencySymbol("none");
        out.append(symbols.getCurrency());
        symbols.setCurrencySymbol("#");
        symbols.setMinusSign('~');
        f.setDecimalFormatSymbols(symbols);
        out.append(f.format(-1));
        String[] wrong = {"EURO", "eur", "ZZZ"};
        for (int i = 0; i < wrong.length; i++) {
            final String code = wrong[i];
            out.append(Fix.thrown(new Fix.Step() {
                public Object run() {
                    return Currency.getInstance(code);
                }
            }));
        }
        return out + Fix.thrown(new Fix.Step() {
            public Object run() {
                return Currency.getInstance(new Locale("en"));
            }
        });
    }

    static String numberParsing() throws Exception {
        NumberFormat n = NumberFormat.getInstance(Locale.US);
        String[] texts = {"1,234.5", "-12", "7 dwarfs", "1.0", "99999999999999999999", ".5", "-0", "1,2,3", "5."};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < texts.length; i++) {
            ParsePosition pos = new ParsePosition(0);
            Number value = n.parse(texts[i], pos);
            out.append(value).append(value.getClass().getName()).append(pos.getIndex()).append(';');
        }
        ParsePosition bad = new ParsePosition(1);
        return Fix.of(out, NumberFormat.getPercentInstance().parse("25%"), NumberFormat.getIntegerInstance().parse("3.9"),
                new DecimalFormat("0.0;(0.0)").parse("(2.5)"), n.parse("xx", bad), bad.getIndex(), bad.getErrorIndex(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return n.parse("x");
                    }
                }));
    }

    static String messages() throws Exception {
        Object[] args = {"Ann", new Integer(12345), new Double(0.5), null};
        MessageFormat m = new MessageFormat("{0} has {1} of {2,number,percent}, it''s '{0}' {3} {4} {1,number,#.0}");
        Object[] back = new MessageFormat("{1}: {0,number} left").parse("disk: 1,200 left");
        return Fix.of(m.format(args), MessageFormat.format("{1}-{0}", new Object[] {"a", "b"}),
                MessageFormat.format("{0,date,yyyy}/{0,time,HH:mm}", new Object[] {WHEN}), back[0], back[1],
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new MessageFormat("{0");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new MessageFormat("{x}");
                    }
                }));
    }
}
