package java.io;

public class InputStreamReader extends Reader {
    private static final char REPLACEMENT = '\ufffd';

    private InputStream in;
    private final String charset;
    private final byte[] buf = new byte[8192];
    private int pos;
    private int count;
    private int pendingLow = -1;
    private boolean started;
    private boolean littleEndian;

    public InputStreamReader(InputStream in) {
        super(in);
        this.in = in;
        this.charset = "UTF8";
    }

    public InputStreamReader(InputStream in, String charsetName) throws UnsupportedEncodingException {
        super(in);
        this.in = in;
        this.charset = Host.charset(charsetName);
    }

    public String getEncoding() {
        return in == null ? null : charset;
    }

    private void checkOpen() throws IOException {
        if (in == null) {
            throw new IOException("Stream closed");
        }
    }

    private int next() throws IOException {
        if (pos >= count) {
            pos = 0;
            count = 0;
            int n = in.read(buf, 0, buf.length);
            if (n <= 0) {
                return -1;
            }
            count = n;
        }
        return buf[pos++] & 0xff;
    }

    private int decode() throws IOException {
        if (pendingLow >= 0) {
            int low = pendingLow;
            pendingLow = -1;
            return low;
        }
        if (charset.startsWith("UTF-16") || charset.startsWith("Unicode")) {
            return decodeUtf16();
        }
        int b = next();
        if (b < 0x80 || charset.equals("ISO8859_1")) {
            return b;
        }
        return charset.equals("ASCII") ? REPLACEMENT : decodeUtf8(b);
    }

    private int decodeUtf8(int lead) throws IOException {
        int more;
        int min = 0x80;
        int max = 0xbf;
        int code;
        if (lead >= 0xc2 && lead <= 0xdf) {
            more = 1;
            code = lead & 0x1f;
        } else if (lead >= 0xe0 && lead <= 0xef) {
            more = 2;
            code = lead & 0x0f;
            min = lead == 0xe0 ? 0xa0 : min;
            max = lead == 0xed ? 0x9f : max;
        } else if (lead >= 0xf0 && lead <= 0xf4) {
            more = 3;
            code = lead & 0x07;
            min = lead == 0xf0 ? 0x90 : min;
            max = lead == 0xf4 ? 0x8f : max;
        } else {
            return REPLACEMENT;
        }
        while (more-- > 0) {
            int b = next();
            if (b < min || b > max) {
                if (b >= 0) {
                    pos--;
                }
                return REPLACEMENT;
            }
            code = code << 6 | b & 0x3f;
            min = 0x80;
            max = 0xbf;
        }
        if (code < 0x10000) {
            return code;
        }
        code -= 0x10000;
        pendingLow = 0xdc00 | code & 0x3ff;
        return 0xd800 | code >> 10;
    }

    private int unit() throws IOException {
        int first = next();
        if (first < 0) {
            return -1;
        }
        int second = next();
        if (second < 0) {
            return REPLACEMENT;
        }
        return littleEndian ? second << 8 | first : first << 8 | second;
    }

    private int decodeUtf16() throws IOException {
        if (!started) {
            started = true;
            littleEndian = charset.equals("UnicodeLittleUnmarked");
            int mark = unit();
            if (!charset.equals("UTF-16") || mark != 0xfeff && mark != 0xfffe) {
                return mark;
            }
            littleEndian = mark == 0xfffe;
        }
        return unit();
    }

    public int read() throws IOException {
        synchronized (lock) {
            checkOpen();
            return decode();
        }
    }

    public int read(char[] cbuf, int off, int len) throws IOException {
        synchronized (lock) {
            checkOpen();
            if (off < 0 || len < 0 || len > cbuf.length - off) {
                Host.badRange(off, len, cbuf.length);
            }
            int n = 0;
            while (n < len && (n == 0 || pos < count || pendingLow >= 0)) {
                int c = decode();
                if (c < 0) {
                    return n == 0 ? -1 : n;
                }
                cbuf[off + n++] = (char) c;
            }
            return n;
        }
    }

    public boolean ready() throws IOException {
        synchronized (lock) {
            checkOpen();
            return pendingLow >= 0 || pos < count || in.available() > 0;
        }
    }

    public void close() throws IOException {
        synchronized (lock) {
            if (in != null) {
                in.close();
                in = null;
            }
        }
    }
}
