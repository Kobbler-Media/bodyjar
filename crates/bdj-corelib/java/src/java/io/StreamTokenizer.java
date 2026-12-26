package java.io;

public class StreamTokenizer {
    public static final int TT_EOF = -1;
    public static final int TT_EOL = '\n';
    public static final int TT_NUMBER = -2;
    public static final int TT_WORD = -3;

    private static final int NOTHING = -4;
    private static final int BLANK = 1;
    private static final int DIGIT = 2;
    private static final int LETTER = 4;
    private static final int QUOTE = 8;
    private static final int COMMENT = 16;
    /** No character has been read ahead. */
    private static final int NONE = -2;

    public int ttype = NOTHING;
    public String sval;
    public double nval;

    private final Reader reader;
    private final InputStream stream;
    private final byte[] kinds = new byte[256];
    private int ahead = NONE;
    /** The line of a '\r' ended already, and a '\n' after it belongs to that. */
    private boolean skipFeed;
    private int line = 1;
    private boolean pushedBack;
    private boolean lowerCase;
    private boolean linesMatter;
    private boolean slashStar;
    private boolean slashSlash;

    private StreamTokenizer(Reader reader, InputStream stream) {
        if (reader == null && stream == null) {
            throw new NullPointerException();
        }
        this.reader = reader;
        this.stream = stream;
        wordChars('a', 'z');
        wordChars('A', 'Z');
        wordChars(160, 255);
        whitespaceChars(0, ' ');
        commentChar('/');
        quoteChar('"');
        quoteChar('\'');
        parseNumbers();
    }

    public StreamTokenizer(InputStream in) {
        this(null, in);
    }

    public StreamTokenizer(Reader in) {
        this(in, null);
    }

    public void resetSyntax() {
        for (int i = 0; i < kinds.length; i++) {
            kinds[i] = 0;
        }
    }

    private void set(int from, int to, int kind, boolean add) {
        for (int c = Math.max(from, 0); c <= to && c < kinds.length; c++) {
            kinds[c] = (byte) (add ? kinds[c] | kind : kind);
        }
    }

    public void wordChars(int from, int to) {
        set(from, to, LETTER, true);
    }

    public void whitespaceChars(int from, int to) {
        set(from, to, BLANK, false);
    }

    public void ordinaryChars(int from, int to) {
        set(from, to, 0, false);
    }

    public void ordinaryChar(int c) {
        set(c, c, 0, false);
    }

    public void commentChar(int c) {
        set(c, c, COMMENT, false);
    }

    public void quoteChar(int c) {
        set(c, c, QUOTE, false);
    }

    public void parseNumbers() {
        set('0', '9', DIGIT, true);
        set('.', '.', DIGIT, true);
        set('-', '-', DIGIT, true);
    }

    public void eolIsSignificant(boolean matters) {
        linesMatter = matters;
    }

    public void slashStarComments(boolean on) {
        slashStar = on;
    }

    public void slashSlashComments(boolean on) {
        slashSlash = on;
    }

    public void lowerCaseMode(boolean on) {
        lowerCase = on;
    }

    public void pushBack() {
        pushedBack = ttype != NOTHING;
    }

    public int lineno() {
        return line;
    }

    private int next() throws IOException {
        if (ahead != NONE) {
            int c = ahead;
            ahead = NONE;
            return c;
        }
        return reader != null ? reader.read() : stream.read();
    }

    private int kind(int c) {
        return c < 0 ? 0 : c < kinds.length ? kinds[c] : LETTER;
    }

    public int nextToken() throws IOException {
        if (pushedBack) {
            pushedBack = false;
            return ttype;
        }
        sval = null;
        while (true) {
            int c = next();
            if (skipFeed && c == '\n') {
                c = next();
            }
            skipFeed = false;
            int kind = kind(c);
            if (c < 0) {
                return ttype = TT_EOF;
            }
            if ((kind & BLANK) != 0) {
                if (c == '\r' || c == '\n') {
                    line++;
                    skipFeed = c == '\r';
                    if (linesMatter) {
                        return ttype = TT_EOL;
                    }
                }
                continue;
            }
            if ((kind & DIGIT) != 0) {
                return ttype = number(c);
            }
            if ((kind & LETTER) != 0) {
                return ttype = word(c);
            }
            if ((kind & QUOTE) != 0) {
                quoted(c);
                return ttype = c;
            }
            if (c == '/' && (slashSlash || slashStar)) {
                int second = next();
                if (second == '*' && slashStar) {
                    skipStarComment();
                    continue;
                }
                if (second == '/' && slashSlash) {
                    skipLine();
                    continue;
                }
                ahead = second;
            }
            if ((kind & COMMENT) != 0) {
                skipLine();
                continue;
            }
            return ttype = c;
        }
    }

    private void skipLine() throws IOException {
        int c;
        do {
            c = next();
        } while (c >= 0 && c != '\n' && c != '\r');
        ahead = c;
    }

    private void skipStarComment() throws IOException {
        int last = 0;
        int c;
        while ((c = next()) >= 0 && !(last == '*' && c == '/')) {
            if (c == '\r' || c == '\n' && last != '\r') {
                line++;
            }
            last = c;
        }
    }

    private int number(int first) throws IOException {
        int c = first;
        boolean negative = c == '-';
        if (negative) {
            c = next();
            if (c != '.' && (c < '0' || c > '9')) {
                ahead = c;
                return '-';
            }
        }
        double value = 0;
        double scale = 1;
        boolean fraction = false;
        while (c == '.' && !fraction || c >= '0' && c <= '9') {
            if (c == '.') {
                fraction = true;
            } else {
                value = value * 10 + (c - '0');
                scale = fraction ? scale * 10 : scale;
            }
            c = next();
        }
        ahead = c;
        value /= scale;
        nval = negative ? -value : value;
        return TT_NUMBER;
    }

    private int word(int first) throws IOException {
        StringBuffer text = new StringBuffer();
        int c = first;
        do {
            text.append((char) c);
            c = next();
        } while ((kind(c) & (LETTER | DIGIT)) != 0);
        ahead = c;
        sval = lowerCase ? text.toString().toLowerCase() : text.toString();
        return TT_WORD;
    }

    private void quoted(int quote) throws IOException {
        StringBuffer text = new StringBuffer();
        int c = next();
        while (c >= 0 && c != quote && c != '\n' && c != '\r') {
            if (c == '\\') {
                c = next();
                if (c >= '0' && c <= '7') {
                    c = octal(c, text);
                    continue;
                }
                int known = "abfnrtv".indexOf(c);
                c = known < 0 || c < 0 ? c : "\u0007\b\f\n\r\t\u000b".charAt(known);
            }
            if (c < 0) {
                break;
            }
            text.append((char) c);
            c = next();
        }
        ahead = c == quote ? NONE : c;
        sval = text.toString();
    }

    /** Appends the character of up to three digits and returns the one after them. */
    private int octal(int first, StringBuffer text) throws IOException {
        int value = first - '0';
        int c = next();
        for (int more = first <= '3' ? 2 : 1; more > 0 && c >= '0' && c <= '7'; more--) {
            value = value * 8 + c - '0';
            c = next();
        }
        text.append((char) value);
        return c;
    }

    public String toString() {
        String token;
        switch (ttype) {
            case TT_EOF:
                token = "EOF";
                break;
            case TT_EOL:
                token = "EOL";
                break;
            case TT_WORD:
                token = sval;
                break;
            case TT_NUMBER:
                token = "n=" + nval;
                break;
            case NOTHING:
                token = "NOTHING";
                break;
            default:
                token = (kind(ttype) & QUOTE) != 0 ? sval : "'" + (char) ttype + "'";
        }
        return "Token[" + token + "], line " + line;
    }
}
