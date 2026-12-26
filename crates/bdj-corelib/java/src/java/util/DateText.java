package java.util;

/** A date as {@link Date#parse} accepts it: words and numbers in almost any order. */
final class DateText {
    private static final String[] MONTHS = {"january", "february", "march", "april", "may", "june", "july", "august",
        "september", "october", "november", "december"};
    private static final String[] IGNORED =
            {"sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"};
    /** Zones and their hours from GMT. */
    private static final String[] ZONES = {"gmt", "ut", "utc", "est", "edt", "cst", "cdt", "mst", "mdt", "pst", "pdt"};
    private static final int[] HOURS = {0, 0, 0, -5, -4, -6, -5, -7, -6, -8, -7};

    private final String text;
    private int at;
    private int year = Integer.MIN_VALUE;
    private int month = -1;
    private int day = -1;
    private int hour = -1;
    private int minute = -1;
    private int second = -1;
    /** Minutes from GMT, or none given. */
    private int zone = Integer.MIN_VALUE;

    DateText(String text) {
        this.text = text;
    }

    private IllegalArgumentException wrong() {
        return new IllegalArgumentException(text);
    }

    private static int find(String[] words, String word) {
        for (int i = 0; i < words.length; i++) {
            if (words[i].startsWith(word)) {
                return i;
            }
        }
        return -1;
    }

    long time() {
        char before = 0;
        while (at < text.length()) {
            char c = text.charAt(at);
            if (c == '(') {
                skipComment();
            } else if (c >= '0' && c <= '9') {
                number(before);
                before = 0;
                continue;
            } else if (Character.isLetter(c)) {
                word();
                before = 0;
                continue;
            } else {
                before = c <= ' ' || c == ',' ? before == '+' || before == '-' ? before : 0 : c;
                at++;
                continue;
            }
        }
        if (year == Integer.MIN_VALUE || month < 0 || day < 0) {
            throw wrong();
        }
        if (year < 100) {
            int now = DateExt.getYear(new Date()) + 1900;
            year += now / 100 * 100;
            if (year > now + 19) {
                year -= 100;
            } else if (year <= now - 81) {
                year += 100;
            }
        }
        int h = Math.max(hour, 0);
        int m = Math.max(minute, 0);
        int s = Math.max(second, 0);
        return zone == Integer.MIN_VALUE
                ? DateExt.millis(TimeZone.getDefault(), year - 1900, month, day, h, m, s)
                : DateExt.UTC(year - 1900, month, day, h, m, s) - zone * 60000L;
    }

    private void skipComment() {
        int depth = 0;
        do {
            char c = text.charAt(at++);
            depth += c == '(' ? 1 : c == ')' ? -1 : 0;
        } while (depth > 0 && at < text.length());
    }

    private void number(char before) {
        int start = at;
        int n = 0;
        while (at < text.length() && text.charAt(at) >= '0' && text.charAt(at) <= '9') {
            n = n * 10 + text.charAt(at++) - '0';
        }
        char after = at < text.length() ? text.charAt(at) : 0;
        if (before == '+' || before == '-' && year != Integer.MIN_VALUE) {
            if (at - start <= 2) {
                n *= 60;
                if (after == ':') {
                    at++;
                    int minutes = at;
                    skipDigits(minutes);
                    n += Integer.parseInt(text.substring(minutes, at));
                }
            } else {
                n = n / 100 * 60 + n % 100;
            }
            zone = before == '+' ? n : -n;
        } else if (n >= 70 && (after == 0 || after <= ' ' || after == ',' || after == '/' || after == '(')) {
            if (year != Integer.MIN_VALUE) {
                throw wrong();
            }
            year = n;
        } else if (after == ':') {
            if (hour < 0) {
                hour = n;
            } else if (minute < 0) {
                minute = n;
            } else {
                throw wrong();
            }
        } else if (after == '/') {
            if (month < 0) {
                month = n - 1;
            } else if (day < 0) {
                day = n;
            } else {
                throw wrong();
            }
        } else if (hour >= 0 && minute < 0) {
            minute = n;
        } else if (minute >= 0 && second < 0) {
            second = n;
        } else if (day < 0) {
            day = n;
        } else if (year == Integer.MIN_VALUE && month >= 0) {
            year = n;
        } else {
            throw wrong();
        }
    }

    private void skipDigits(int from) {
        while (at < text.length() && Character.isDigit(text.charAt(at))) {
            at++;
        }
        if (at == from) {
            throw wrong();
        }
    }

    private void word() {
        int start = at;
        while (at < text.length() && Character.isLetter(text.charAt(at))) {
            at++;
        }
        String word = text.substring(start, at).toLowerCase();
        if (word.equals("am") || word.equals("pm")) {
            if (hour < 1 || hour > 12) {
                throw wrong();
            }
            hour = hour % 12 + (word.equals("pm") ? 12 : 0);
        } else if (word.length() >= 3 && find(MONTHS, word) >= 0) {
            if (month >= 0) {
                throw wrong();
            }
            month = find(MONTHS, word);
        } else if (word.length() < 2 || find(IGNORED, word) < 0) {
            for (int i = 0; i < ZONES.length; i++) {
                if (ZONES[i].equals(word)) {
                    zone = HOURS[i] * 60;
                    return;
                }
            }
            throw wrong();
        }
    }
}
