package java.net;

/** Splits a URI into its components and checks each. */
final class UriParser {
    private final String input;
    String scheme;
    /** Null unless the URI is opaque. */
    String opaque;
    String authority;
    String userInfo;
    String host;
    int port = -1;
    String path;
    String query;
    String fragment;

    UriParser(String input, boolean needsServer) throws URISyntaxException {
        this.input = input;
        int hash = input.indexOf('#');
        int end = hash < 0 ? input.length() : hash;
        int colon = input.indexOf(':');
        int start = 0;
        if (colon >= 0 && colon < end && first("/?", 0, colon) == colon) {
            checkScheme(colon);
            scheme = input.substring(0, colon);
            start = colon + 1;
            if (start == end) {
                throw new URISyntaxException(input, "Expected scheme-specific part", start);
            }
        }
        if (scheme != null && input.charAt(start) != '/') {
            opaque = checked(start, end, UriText.ANY, "opaque part");
        } else {
            hierarchical(start, end, needsServer);
        }
        if (hash >= 0) {
            fragment = checked(hash + 1, input.length(), UriText.ANY, "fragment");
        }
    }

    /** The first index in the range with one of {@code chars}, or {@code end}. */
    private int first(String chars, int from, int end) {
        while (from < end && chars.indexOf(input.charAt(from)) < 0) {
            from++;
        }
        return from;
    }

    private static boolean isLetter(char c) {
        return c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z';
    }

    private static boolean isDigit(char c) {
        return c >= '0' && c <= '9';
    }

    private void checkScheme(int end) throws URISyntaxException {
        if (end == 0) {
            throw new URISyntaxException(input, "Expected scheme name", 0);
        }
        for (int i = 0; i < end; i++) {
            char c = input.charAt(i);
            if (!isLetter(c) && (i == 0 || !isDigit(c) && "+-.".indexOf(c) < 0)) {
                throw new URISyntaxException(input, "Illegal character in scheme name", i);
            }
        }
    }

    private String checked(int from, int end, String legal, String what) throws URISyntaxException {
        int bad = illegal(from, end, legal);
        if (bad >= 0) {
            throw new URISyntaxException(input,
                    input.charAt(bad) == '%' ? "Malformed escape pair" : "Illegal character in " + what, bad);
        }
        return input.substring(from, end);
    }

    /** The first index that may not be there, or -1. */
    private int illegal(int from, int end, String legal) {
        for (int i = from; i < end; i++) {
            char c = input.charAt(i);
            if (c == '%' && i + 2 < end && UriText.isHex(input, i + 1) && UriText.isHex(input, i + 2)) {
                i += 2;
            } else if (c < 128 ? legal.indexOf(c) < 0 : !UriText.isOther(c)) {
                return i;
            }
        }
        return -1;
    }

    private void hierarchical(int start, int end, boolean needsServer) throws URISyntaxException {
        int at = start;
        if (input.startsWith("//", at) && at + 2 <= end) {
            at += 2;
            int stop = first("/?", at, end);
            if (stop > at) {
                authority(at, stop, needsServer);
            } else if (stop == end) {
                throw new URISyntaxException(input, "Expected authority", at);
            }
            at = stop;
        }
        int question = first("?", at, end);
        path = checked(at, question, UriText.PATH, "path");
        if (question < end) {
            query = checked(question + 1, end, UriText.ANY, "query");
        }
    }

    /** An authority that names no server may still be a name some registry knows. */
    private void authority(int from, int end, boolean needsServer) throws URISyntaxException {
        try {
            server(from, end);
            authority = input.substring(from, end);
        } catch (URISyntaxException e) {
            if (needsServer || input.charAt(from) == '[') {
                throw e;
            }
            userInfo = null;
            host = null;
            port = -1;
            authority = checked(from, end, UriText.AUTHORITY, "authority");
        }
    }

    private void server(int from, int end) throws URISyntaxException {
        int at = first("@", from, end);
        if (at < end) {
            userInfo = checked(from, at, UriText.USER_INFO, "user info");
            from = at + 1;
        }
        int hostEnd;
        if (from < end && input.charAt(from) == '[') {
            hostEnd = first("]", from, end) + 1;
            if (hostEnd > end) {
                throw new URISyntaxException(input, "Expected closing bracket for IPv6 address", end);
            }
            checkIPv6(from + 1, hostEnd - 1);
        } else {
            hostEnd = first(":", from, end);
            checkHostName(from, hostEnd);
        }
        if (hostEnd < end) {
            for (int i = hostEnd; i < end; i++) {
                if (i == hostEnd ? input.charAt(i) != ':' : !isDigit(input.charAt(i))) {
                    throw new URISyntaxException(input, "Illegal character in port number", i);
                }
            }
            try {
                port = hostEnd + 1 == end ? -1 : Integer.parseInt(input.substring(hostEnd + 1, end));
            } catch (NumberFormatException e) {
                throw new URISyntaxException(input, "Malformed port number", hostEnd + 1);
            }
        }
        host = input.substring(from, hostEnd);
    }

    private void checkHostName(int from, int end) throws URISyntaxException {
        if (from == end) {
            throw new URISyntaxException(input, "Expected hostname", from);
        }
        if (isIPv4(input.substring(from, end))) {
            return;
        }
        int label = from;
        int last = from;
        for (int i = from; i <= end; i++) {
            char c = i < end ? input.charAt(i) : '.';
            if (c == '.') {
                if (label == i && (i < end || i == from) || i > label && input.charAt(i - 1) == '-') {
                    throw new URISyntaxException(input, "Illegal character in hostname", Math.max(label, i - 1));
                }
                last = label < i ? label : last;
                label = i + 1;
            } else if (!isLetter(c) && !isDigit(c) && (c != '-' || i == label)) {
                throw new URISyntaxException(input, "Illegal character in hostname", i);
            }
        }
        // The last label tells a name from a malformed address.
        if (last > from && !isLetter(input.charAt(last))) {
            throw new URISyntaxException(input, "Illegal character in hostname", last);
        }
    }

    private static boolean isIPv4(String s) {
        int from = 0;
        for (int part = 0; part < 4; part++) {
            int end = part < 3 ? s.indexOf('.', from) : s.length();
            if (end <= from) {
                return false;
            }
            int value = 0;
            for (int i = from; i < end; i++) {
                if (!isDigit(s.charAt(i))) {
                    return false;
                }
                value = Math.min(256, value * 10 + s.charAt(i) - '0');
            }
            if (value > 255) {
                return false;
            }
            from = end + 1;
        }
        return true;
    }

    private void checkIPv6(int from, int end) throws URISyntaxException {
        int zone = first("%", from, end);
        int groups = 0;
        boolean elided = false;
        for (int i = from; i < zone;) {
            int stop = first(":", i, zone);
            if (stop == zone && input.substring(i, stop).indexOf('.') >= 0 && isIPv4(input.substring(i, stop))) {
                groups += 2;
                i = stop;
                break;
            }
            for (int j = i; j < stop; j++) {
                if (j - i == 4 || !UriText.isHex(input, j)) {
                    throw new URISyntaxException(input, "Malformed IPv6 address", j);
                }
            }
            groups += stop > i ? 1 : 0;
            boolean doubled = stop + 1 < zone && input.charAt(stop + 1) == ':';
            if (stop == i && !(i == from && doubled) || doubled && elided || stop + 1 == zone) {
                throw new URISyntaxException(input, "Malformed IPv6 address", stop);
            }
            elided |= doubled;
            i = doubled ? stop + 2 : stop + 1;
        }
        if (elided ? groups > 7 : groups != 8) {
            throw new URISyntaxException(input, "Malformed IPv6 address", from);
        }
    }
}
