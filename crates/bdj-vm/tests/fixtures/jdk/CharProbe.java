// Prints what the JDK's Character methods answer.
public class CharProbe {
    static void row(String label, Object v) {
        System.out.println("jdk/char#" + label + " = " + v);
    }
    static void fault(String label, Runnable r) {
        try {
            r.run();
            System.out.println("jdk/char#" + label + " = <no fault>");
        } catch (Throwable t) {
            System.out.println("jdk/char#" + label + " = "
                + t.getClass().getSimpleName() + ": " + t.getMessage());
        }
    }
    interface Throwing {
        Object get();
    }
    static void tryRow(String label, Throwing t) {
        try {
            row(label, t.get());
        } catch (Throwable e) {
            row(label, e.getClass().getSimpleName() + ": " + e.getMessage());
        }
    }
    static int bits(char c) { return (int) c; }

    public static void main(String[] args) {
        row("isDigit", "" + Character.isDigit('5') + Character.isDigit('a') + Character.isDigit(' '));
        row("isLetter", "" + Character.isLetter('q') + Character.isLetter('Z') + Character.isLetter('_'));
        row("isLetterOrDigit", "" + Character.isLetterOrDigit('q') + Character.isLetterOrDigit('5') + Character.isLetterOrDigit('-'));
        row("isUpper", "" + Character.isUpperCase('A') + Character.isUpperCase('a'));
        row("isLower", "" + Character.isLowerCase('a') + Character.isLowerCase('A'));
        row("isWhitespace", "" + Character.isWhitespace(' ') + Character.isWhitespace('\n') + Character.isWhitespace('\t') + Character.isWhitespace('\u000b'));
        row("isSpaceChar", "" + Character.isSpaceChar(' ') + Character.isSpaceChar('\n'));
        row("isISOControl", "" + Character.isISOControl('\u0000') + Character.isISOControl('\u007f') + Character.isISOControl('a'));
        row("isSurrogatePair", "" + Character.isHighSurrogate('\ud800') + Character.isLowSurrogate('\udc00') + Character.isHighSurrogate('a'));

        row("upperA", bits(Character.toUpperCase('a')));
        row("upperA1", bits(Character.toUpperCase('A')));
        row("lowerZ", bits(Character.toLowerCase('Z')));
        row("upperDigit", bits(Character.toUpperCase('7')));
        row("lowerEacute", bits(Character.toLowerCase('\u00c9')));

        row("numericDigit", Character.getNumericValue('7'));
        row("numericLowerHex", Character.getNumericValue('f'));
        row("numericUpperHex", Character.getNumericValue('E'));
        row("numericOther", Character.getNumericValue('x'));
        row("digitOf", Character.digit('a', 16));
        row("digitOfNeg", Character.digit('-', 36));
        row("digitNotInRadix", Character.digit('z', 16));
        tryRow("digitBadRadixVal", () -> Character.digit('a', 1));
        tryRow("digitRadixHighVal", () -> Character.digit('a', 37));
        tryRow("digitRadixZeroVal", () -> Character.digit('a', 0));
        row("digitZero", Character.digit('0', 10));
        row("digitNine", Character.digit('9', 10));
        row("digitZ36", Character.digit('Z', 36));
        row("forDigitOf", bits(Character.forDigit(10, 16)));
        row("forDigitUpper", bits(Character.forDigit(11, 16)));
        tryRow("forDigitBadVal", () -> (int) Character.forDigit(36, 10));
        tryRow("forDigitNegVal", () -> (int) Character.forDigit(-1, 10));
        tryRow("forDigitRadixVal", () -> (int) Character.forDigit(0, 1));
        row("forDigitNine", Character.forDigit(9, 10));
        row("forDigitZ", Character.forDigit(35, 36));
        row("minRadix", Character.MIN_RADIX);
        row("maxRadix", Character.MAX_RADIX);

        row("toStringChar", Character.toString('x'));
        row("toStringInstance", Character.valueOf('y').toString());
        row("cmpCharInst", Character.valueOf('a').compareTo('B'));
        row("maxValue", (int) Character.MAX_VALUE);
        row("minValue", (int) Character.MIN_VALUE);
        row("hashChar", Character.valueOf('x').hashCode());
        row("equalsChar", Character.valueOf('x').equals(Character.valueOf('x')));
        row("equalsObject", Character.valueOf('x').equals("x"));
        row("boolValue", Character.valueOf('x').charValue());
        row("cacheIdentity", Character.valueOf((char) 65) == Character.valueOf((char) 65));
        row("noCacheIdentity", Character.valueOf((char) 0x100) != Character.valueOf((char) 0x100));

        row("upperDotless", bits(Character.toUpperCase('\u0131')));
        row("lowerIota", bits(Character.toLowerCase('\u0399')));
        row("isWhitespaceFF", Character.isWhitespace('\u000c'));
        row("isWhitespaceCtl", Character.isWhitespace('\u001c'));
        row("isWhitespaceNel", Character.isWhitespace('\u0085'));
        row("isSpaceCharTab", Character.isSpaceChar('\t'));
        row("cmpCharObj", Character.valueOf('a').compareTo(Character.valueOf('B')));
        row("charValueRound", Character.valueOf('z').charValue());
    }
}