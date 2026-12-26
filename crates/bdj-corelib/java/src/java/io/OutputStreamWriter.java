package java.io;

public class OutputStreamWriter extends Writer {
    private OutputStream out;
    private final String charset;
    private String encoder;
    private char pendingHigh;

    public OutputStreamWriter(OutputStream out) {
        super(out);
        this.out = out;
        this.charset = "UTF8";
        this.encoder = "UTF-8";
    }

    public OutputStreamWriter(OutputStream out, String charsetName) throws UnsupportedEncodingException {
        super(out);
        this.out = out;
        this.charset = Host.charset(charsetName);
        this.encoder = charsetName;
    }

    public String getEncoding() {
        return out == null ? null : charset;
    }

    private void checkOpen() throws IOException {
        if (out == null) {
            throw new IOException("Stream closed");
        }
    }

    private void encode(String s) throws IOException {
        if (s.length() == 0) {
            return;
        }
        out.write(s.getBytes(encoder));
        if (charset.equals("UTF-16")) {
            // Only the first chunk carries the byte-order mark.
            encoder = "UTF-16BE";
        }
    }

    public void write(char[] cbuf, int off, int len) throws IOException {
        synchronized (lock) {
            checkOpen();
            String s = new String(cbuf, off, len);
            if (pendingHigh != 0) {
                s = pendingHigh + s;
                pendingHigh = 0;
            }
            int last = s.length() - 1;
            if (last >= 0 && s.charAt(last) >= 0xd800 && s.charAt(last) <= 0xdbff) {
                pendingHigh = s.charAt(last);
                s = s.substring(0, last);
            }
            encode(s);
        }
    }

    public void flush() throws IOException {
        synchronized (lock) {
            checkOpen();
            out.flush();
        }
    }

    public void close() throws IOException {
        synchronized (lock) {
            if (out == null) {
                return;
            }
            if (pendingHigh != 0) {
                encode(String.valueOf(pendingHigh));
            }
            out.flush();
            out.close();
            out = null;
        }
    }
}
