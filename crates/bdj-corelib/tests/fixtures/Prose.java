package fix;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.text.Annotation;
import java.text.AttributedCharacterIterator;
import java.text.AttributedCharacterIterator.Attribute;
import java.text.AttributedString;
import java.text.BreakIterator;
import java.text.CharacterIterator;
import java.text.ChoiceFormat;
import java.text.CollationElementIterator;
import java.text.Collator;
import java.text.DateFormat;
import java.text.DateFormatSymbols;
import java.text.DecimalFormat;
import java.text.DecimalFormatSymbols;
import java.text.FieldPosition;
import java.text.Format;
import java.text.MessageFormat;
import java.text.NumberFormat;
import java.text.ParsePosition;
import java.text.RuleBasedCollator;
import java.text.SimpleDateFormat;
import java.text.StringCharacterIterator;
import java.util.Collections;
import java.util.Date;
import java.util.Locale;

public class Prose {
    private static final String[] TEXTS = {
        "Hello, world.  How are you?  Fine", "It's 3.14, or $1,234.56 (50%)!", "a-b c--d e/f", "can't \"quote\" 'x'", "A.B. C",
        "Mr. Smith went. He left.", "one\r\ntwo\nthree\r\rfour\ttab", "He said \"Yes.\" Then left... ok? No!",
        "\u65e5\u672c\u8a9e\u306e\u30c6\u30ad\u30b9\u30c8\u3002\u30ab\u30bf\u30ab\u30ca\u3001\u3072\u3089\u304c\u306a\u3002", "\u4e2d\u6587abc123",
        "e\u0301a\ud83d\ude00b\u0308", "x\u00a0y z\u00adw", "foo_bar@baz.com http://a.b/c", "1,2 1.5e10 -5 +3 #4", "(a) [b] {c}",
        "wait...what", "end.next. Next", "   lead  ", "", "a  b", "100% $5 5$ \u00a36", "\u4f60\u597d\uff01\u4e16\u754c", "(Yes.) No.",
        "ab\u2014cd \u2013 e\u2026f", "\ud55c\uad6d\uc5b4 \ud14d\uc2a4\ud2b8", "v1.2.3 a1b2 3rd", "A? b. C.\"D", "Line\n\nPara",
        "\uff8a\uff9d\uff76\uff78\u300c\u62ec\u5f27\u300d\u3067\u3059", "a(b) c[d]", "No. 5 is. (he) so. \"She\" it. $5", "what?is this!no",
        "a,b;c:d e:5", "1-2 a-1 1-a 1/2 5% 5a% a%", "a'1 1'2 'a", "\ta \tb\t\tc", " \n a", "x.1 1.x 1,a a,1",
        "\u65e5\u672c\u3001\u4e2d\u300c\u56fd\u300d\uff08\u4eba\uff09\u30fc\u3000\u3067\u3059", "\u3061\u3087\u3063\u3068\u30ad\u30e3", "5kg 5.5kg",
        "a\u2028b c\u2029d.\u2029e", "end.) next. \u4e2d so.\u4e2d", "a. 1 b.\n c.\nD", "\"Hi,\" he. 'Bye.' he", "!? a", "a...b a..",
        "-a --b a- b -", "a\u201cb\u201d \u2018c\u2019d", "a+b=c a*b #a # 5", "U.S.A. is", "...", "5:30 12.", "\u0301a", "a\u2019b",
        "\u00e9.\u00c9 \u00e0.b", "ab12.34 12ab34", "A! B; C",
    };

    private static String broken(BreakIterator breaks) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < TEXTS.length; i++) {
            breaks.setText(TEXTS[i]);
            int from = breaks.first();
            for (int to = breaks.next(); to != BreakIterator.DONE; to = breaks.next()) {
                out.append(TEXTS[i].substring(from, to)).append('|');
                from = to;
            }
            out.append('\n');
        }
        return out.toString();
    }

    static String characterBreaks() {
        return broken(BreakIterator.getCharacterInstance());
    }

    static String wordBreaks() {
        return broken(BreakIterator.getWordInstance(Locale.US));
    }

    static String lineBreaks() {
        return broken(BreakIterator.getLineInstance());
    }

    static String sentenceBreaks() {
        return broken(BreakIterator.getSentenceInstance());
    }

    static String breakMoves() {
        BreakIterator b = BreakIterator.getWordInstance();
        b.setText(new StringCharacterIterator("xx one two, yy", 3, 11, 5));
        StringBuffer out = new StringBuffer();
        out.append(Fix.of(b.first(), b.next(2), b.current(), b.previous(), b.last(), b.next(), b.current(), b.next(-2), b.next(-9), b.current()));
        for (int i = 3; i <= 11; i++) {
            out.append(' ').append(b.following(i)).append(',').append(b.preceding(i)).append(',').append(b.isBoundary(i)).append(b.current());
        }
        return out.append(Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return "" + b.following(12);
            }
        })).toString();
    }

    private static void walk(CharacterIterator i, StringBuffer out) {
        for (char c = i.first(); c != CharacterIterator.DONE; c = i.next()) {
            out.append(c).append(i.getIndex());
        }
        out.append(i.getIndex()).append(i.previous()).append(i.last()).append(i.setIndex(i.getBeginIndex())).append((int) i.previous())
                .append(i.getBeginIndex()).append(i.getEndIndex()).append('|');
    }

    static String iterators() {
        StringBuffer out = new StringBuffer();
        StringCharacterIterator i = new StringCharacterIterator("abcdef", 2, 5, 3);
        out.append(i.current()).append(i.equals(i.clone())).append(i.equals(new StringCharacterIterator("abcdef")));
        walk(i, out);
        i.setText("xy");
        walk(i, out);
        walk(new AttributedString("pqr").getIterator(null, 1, 3), out);
        return out.append((int) new StringCharacterIterator("").last()).append(Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return "" + i.setIndex(3);
            }
        }))
                .append(Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new StringCharacterIterator("ab", 1, 4, 1);
                    }
                })).toString();
    }

    static String attributes() {
        AttributedString s = new AttributedString("0123456789", Collections.singletonMap(Attribute.LANGUAGE, "en"));
        s.addAttribute(Attribute.LANGUAGE, "fr", 3, 6);
        s.addAttribute(Attribute.READING, new Annotation("r"), 5, 8);
        s.addAttribute(Attribute.INPUT_METHOD_SEGMENT, null, 1, 2);
        AttributedCharacterIterator[] all = {
            s.getIterator(), s.getIterator(null, 4, 7), new AttributedString(s.getIterator(), 2, 7).getIterator(),
            new AttributedString(s.getIterator(), 5, 9, new Attribute[] {Attribute.READING}).getIterator(),
        };
        StringBuffer out = new StringBuffer();
        for (int k = 0; k < all.length; k++) {
            AttributedCharacterIterator i = all[k];
            for (char c = i.first(); c != CharacterIterator.DONE; c = i.next()) {
                out.append(Fix.of(c, i.getAttribute(Attribute.LANGUAGE), i.getAttribute(Attribute.READING) != null,
                        i.getRunStart(Attribute.LANGUAGE), i.getRunLimit(Attribute.LANGUAGE),
                        i.getRunStart(Collections.singleton(Attribute.READING)),
                        i.getRunLimit(Collections.singleton(Attribute.READING)))).append(' ');
            }
            out.append('\n');
        }
        return out.append(new Annotation("v")).append(Attribute.READING).append(Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                new AttributedString("").addAttribute(Attribute.READING, "x");
                return null;
            }
        })).append(Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                s.addAttribute(Attribute.READING, "x", 4, 4);
                return null;
            }
        })).toString();
    }

    private static final String[] WORDS = {
        "cote", "cot\u00e9", "c\u00f4te", "c\u00f4t\u00e9", "Cote", "coop", "co-op", "co op", "CO-OP", "a", "A", "b", "B", "", "\u00c6on", "aeon", "Aeon", "zoo",
        "stra\u00dfe", "strasse", "STRASSE", "10", "9", "_x", "x", "$5", "5", "e\u0301", "\u00e9", "\u0001a", "\u65e5\u672c", "\u672c", "\u00f8", "\u00fe", "th", "abc", "ab",
        "a,b", "a.b", "\u0141", "\u017a", "z",
    };

    static String collating() {
        Collator c = Collator.getInstance(Locale.US);
        StringBuffer out = new StringBuffer(Fix.of(c.getStrength(), c.getDecomposition())).append('\n');
        for (int strength = Collator.PRIMARY; strength <= Collator.TERTIARY; strength++) {
            c.setStrength(strength);
            for (int i = 0; i < WORDS.length; i++) {
                for (int j = 0; j < WORDS.length; j += 1 + (i + j) % 3) {
                    int order = c.compare(WORDS[i], WORDS[j]);
                    int keys = c.getCollationKey(WORDS[i]).compareTo(c.getCollationKey(WORDS[j]));
                    out.append(order < 0 ? '<' : order > 0 ? '>' : '=').append(order == keys ? "" : "!");
                }
                out.append(' ');
            }
        }
        return out.append(c.equals(Collator.getInstance())).append(c.equals("a", "a")).append(c.equals(c.clone())).toString();
    }

    static String collationRules() throws Exception {
        RuleBasedCollator own = new RuleBasedCollator("< a, A < b, B < c, C < ch, cH, Ch, CH < d, D ; x & b < q & 'C' < '&'");
        String[] words = {"a", "A", "b", "B", "c", "cz", "ch", "CH", "d", "x", "q", "&", "ab", "z", "\u00e9"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < words.length; i++) {
            for (int j = 0; j < words.length; j++) {
                out.append(own.compare(words[i], words[j])).append(' ');
            }
        }
        RuleBasedCollator grown = new RuleBasedCollator(((RuleBasedCollator) Collator.getInstance()).getRules() + "& c < ch, cH, Ch, CH");
        CollationElementIterator elements = own.getCollationElementIterator("achb");
        int count = 0;
        StringBuffer offsets = new StringBuffer();
        for (int o = elements.next(); o != CollationElementIterator.NULLORDER; o = elements.next()) {
            offsets.append(CollationElementIterator.primaryOrder(o)).append('@').append(elements.getOffset()).append(' ');
        }
        while (elements.previous() != CollationElementIterator.NULLORDER) {
            count++;
        }
        return Fix.of(out, grown.compare("cz", "ch"), grown.compare("ch", "d"), offsets, count, own.getRules().length(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new RuleBasedCollator("");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new RuleBasedCollator("a < b");
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new RuleBasedCollator("< a & z < b");
                    }
                }));
    }

    static String choices() {
        String[] patterns = {"0#none|1#one|1<many", "-1#neg|0.5#'#half'|2#it''s {0}", "0\u2264a|\u221e#inf", "-\u221e<low|3#high"};
        double[] numbers = {-5, 0, 0.7, 1, 1.0001, 2, 3, 1e9, Double.POSITIVE_INFINITY, Double.NaN};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < patterns.length; i++) {
            ChoiceFormat f = new ChoiceFormat(patterns[i]);
            for (int j = 0; j < numbers.length; j++) {
                out.append(f.format(numbers[j])).append(',');
            }
            out.append(f.toPattern()).append(f.equals(new ChoiceFormat(f.getLimits(), (String[]) f.getFormats()))).append('\n');
        }
        ParsePosition pos = new ParsePosition(1);
        ChoiceFormat f = new ChoiceFormat(new double[] {1, 2}, new String[] {"on", "one"});
        return Fix.of(out, f.parse("xone", pos), pos.getIndex(), f.parse("nope", new ParsePosition(0)), ChoiceFormat.nextDouble(1),
                ChoiceFormat.previousDouble(1), ChoiceFormat.nextDouble(0), ChoiceFormat.previousDouble(-2),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new ChoiceFormat("2#a|1#b");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new ChoiceFormat("x#a");
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new ChoiceFormat(new double[1], new String[2]);
                    }
                }));
    }

    static String messageFormats() {
        MessageFormat m = new MessageFormat("{1} has {0,choice,0#no files|1#one file|1<{0,number,integer} files}, {1}", Locale.US);
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < 3; i++) {
            out.append(m.format(new Object[] {new Integer(i * 1000), "disk"})).append(';');
        }
        out.append(m.getFormats().length).append(m.getFormatsByArgumentIndex().length).append(m.getFormatsByArgumentIndex()[1])
                .append(m.getLocale());
        m.setFormatByArgumentIndex(0, new DecimalFormat("000"));
        out.append(m.format(new Object[] {new Integer(7), "d"}));
        m.setFormatsByArgumentIndex(new Format[] {null, new DecimalFormat("0.0")});
        out.append(m.format(new Object[] {new Integer(7), new Integer(8)}));
        m.setFormats(new Format[] {null, new DecimalFormat("00"), null});
        m.setLocale(Locale.FRANCE);
        return out.append(m.format(new Object[] {new Integer(7), "e"})).append(m.getLocale()).toString();
    }

    static String numberDetails() {
        DecimalFormatSymbols s = new DecimalFormatSymbols(Locale.US);
        String symbols = Fix.of(s.getDigit(), s.getPerMill(), s.getPatternSeparator(), s.getMonetaryDecimalSeparator(),
                s.getExponentSeparator(), s.getInternationalCurrencySymbol());
        s.setDecimalSeparator(',');
        s.setGroupingSeparator('.');
        s.setDigit('*');
        DecimalFormat local = new DecimalFormat("#,##0.0#;(#)", s);
        String shown = local.toLocalizedPattern();
        local.applyLocalizedPattern("*.**0,00'*'");
        DecimalFormat big = new DecimalFormat("#,##0.##");
        String exact = Fix.of(big.format(new BigInteger("-123456789012345678901234")), big.format(new BigDecimal("98765432109876543.215")),
                big.format(new BigDecimal("1E+3")));
        big.setParseBigDecimal(true);
        Object parsed = big.parse("1,234.5678901234567890123", new ParsePosition(0));
        big.setMultiplier(3);
        FieldPosition fraction = new FieldPosition(NumberFormat.Field.FRACTION);
        big.format(1234.25, new StringBuffer(), fraction);
        return Fix.of(symbols, shown, local.toPattern(), local.format(1234.5), exact, parsed, parsed.getClass().getName(),
                big.isParseBigDecimal(), big.getMultiplier(), big.format(5), big.format(-0.5), big.format(Long.MAX_VALUE),
                fraction.getBeginIndex(), fraction.getEndIndex(), fraction.getField());
    }

    static String dateDetails() {
        DateFormatSymbols s = new DateFormatSymbols(Locale.US);
        s.setZoneStrings(new String[][] {{"GMT", "Long", "Sh", "LongS", "ShS"}});
        String letters = s.getLocalPatternChars();
        s.setLocalPatternChars("GuMtkHmsSEDFwWahKzZYuXL");
        SimpleDateFormat f = new SimpleDateFormat("yyyy-MM-dd 'yd' z zzzz", s);
        FieldPosition month = new FieldPosition(DateFormat.Field.MONTH);
        String shown = f.format(new Date(0), new StringBuffer(), month).toString();
        f.applyLocalizedPattern("uuuu tt");
        return Fix.of(letters.substring(0, 19), s.getZoneStrings()[0][1], shown, month.getBeginIndex(), month.getEndIndex(), f.toPattern(),
                f.toLocalizedPattern(), DateFormat.Field.MONTH, month.getFieldAttribute() == DateFormat.Field.MONTH,
                NumberFormat.getAvailableLocales().length > 0);
    }
}
