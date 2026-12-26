package java.security.cert;

import java.io.IOException;
import java.security.Der;
import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.TimeZone;

/** Reads {@code YYMMDDhhmm[ss]} or {@code YYYYMMDDhhmm[ss[.f]]}, ending in {@code Z} or an offset. */
final class DerTime {
    private static final int UTC_TIME = 23;
    private static final int GENERALIZED_TIME = 24;

    private DerTime() {}

    static Date read(Der value) throws IOException {
        if (value.tag != UTC_TIME && value.tag != GENERALIZED_TIME) {
            throw new IOException("DER tag " + value.tag + " is not a time");
        }
        String text = new String(value.contents(), "ISO-8859-1");
        try {
            int at = value.tag == UTC_TIME ? 2 : 4;
            int year = Integer.parseInt(text.substring(0, at));
            year += value.tag == GENERALIZED_TIME ? 0 : year < 50 ? 2000 : 1900;
            int[] parts = new int[5];
            int n = 0;
            for (; n < 4 || n < 5 && Character.isDigit(text.charAt(at)); n++) {
                parts[n] = Integer.parseInt(text.substring(at, at + 2));
                at += 2;
            }
            while (text.charAt(at) == '.' || Character.isDigit(text.charAt(at))) {
                at++;
            }
            Calendar c = new GregorianCalendar(TimeZone.getTimeZone("GMT"));
            c.clear();
            c.set(year, parts[0] - 1, parts[1], parts[2], parts[3], parts[4]);
            return new Date(c.getTime().getTime() - offset(text.substring(at)));
        } catch (RuntimeException e) {
            throw new IOException("invalid time " + text);
        }
    }

    private static long offset(String zone) throws IOException {
        if (zone.equals("Z")) {
            return 0;
        }
        int minutes = 60 * Integer.parseInt(zone.substring(1, 3)) + Integer.parseInt(zone.substring(3, 5));
        return (zone.charAt(0) == '-' ? -60000L : 60000L) * minutes;
    }
}
