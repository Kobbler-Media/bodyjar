package java.util;

public class StringTokenizer implements Enumeration {
    private final String str;
    private final boolean returnDelims;
    private String delims;
    private int pos;

    public StringTokenizer(String str) {
        this(str, " \t\n\r\f", false);
    }

    public StringTokenizer(String str, String delim) {
        this(str, delim, false);
    }

    /** A null {@code delim} is only refused by the first call that needs it, as in the JDK. */
    public StringTokenizer(String str, String delim, boolean returnDelims) {
        str.length();
        this.str = str;
        this.delims = delim;
        this.returnDelims = returnDelims;
    }

    private boolean isDelim(int i) {
        return delims.indexOf(str.charAt(i)) >= 0;
    }

    private int skipDelims(int from) {
        if (delims == null) {
            throw new NullPointerException();
        }
        while (!returnDelims && from < str.length() && isDelim(from)) {
            from++;
        }
        return from;
    }

    private int tokenEnd(int from) {
        int end = from;
        while (end < str.length() && !isDelim(end)) {
            end++;
        }
        return returnDelims && end == from ? from + 1 : end;
    }

    public boolean hasMoreTokens() {
        return skipDelims(pos) < str.length();
    }

    public String nextToken() {
        int start = skipDelims(pos);
        if (start >= str.length()) {
            throw new NoSuchElementException();
        }
        pos = tokenEnd(start);
        return str.substring(start, pos);
    }

    public String nextToken(String delim) {
        delims = delim;
        return nextToken();
    }

    public int countTokens() {
        int count = 0;
        for (int at = skipDelims(pos); at < str.length(); at = skipDelims(tokenEnd(at))) {
            count++;
        }
        return count;
    }

    public boolean hasMoreElements() {
        return hasMoreTokens();
    }

    public Object nextElement() {
        return nextToken();
    }
}
