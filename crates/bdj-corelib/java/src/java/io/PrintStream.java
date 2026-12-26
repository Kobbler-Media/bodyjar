package java.io;

public class PrintStream extends FilterOutputStream {
    private boolean closed;
    private boolean trouble;
    private boolean autoFlush;
    private String encoding;

    /** A console stream: with no underlying stream, output goes to the machine's sink. */
    PrintStream() {
        super(null);
    }

    public PrintStream(OutputStream out) {
        this(out, false);
    }

    public PrintStream(OutputStream out, boolean autoFlush) {
        super(out);
        if (out == null) {
            throw new NullPointerException("Null output stream");
        }
        this.autoFlush = autoFlush;
    }

    public PrintStream(OutputStream out, boolean autoFlush, String encoding)
            throws UnsupportedEncodingException {
        this(out, autoFlush);
        Host.charset(encoding);
        this.encoding = encoding;
    }

    private synchronized void emit(String s) {
        if (closed) {
            trouble = true;
        } else if (out == null) {
            Host.print(s);
        } else {
            try {
                out.write(encoding == null ? s.getBytes() : s.getBytes(encoding));
                if (autoFlush && s.indexOf('\n') >= 0) {
                    out.flush();
                }
            } catch (IOException e) {
                trouble = true;
            }
        }
    }

    public synchronized void write(int b) {
        write(new byte[] {(byte) b}, 0, 1);
    }

    public synchronized void write(byte[] b, int off, int len) {
        if (off < 0 || len < 0 || len > b.length - off) {
            Host.badRange(off, len, b.length);
        }
        if (closed) {
            trouble = true;
        } else if (out == null) {
            Host.print(new String(b, off, len));
        } else {
            try {
                out.write(b, off, len);
                if (autoFlush) {
                    out.flush();
                }
            } catch (IOException e) {
                trouble = true;
            }
        }
    }

    public void print(boolean v) {
        emit(String.valueOf(v));
    }

    public void print(char v) {
        emit(String.valueOf(v));
    }

    public void print(int v) {
        emit(String.valueOf(v));
    }

    public void print(long v) {
        emit(String.valueOf(v));
    }

    public void print(float v) {
        emit(String.valueOf(v));
    }

    public void print(double v) {
        emit(String.valueOf(v));
    }

    public void print(Object v) {
        emit(String.valueOf(v));
    }

    public void print(char[] v) {
        emit(String.valueOf(v));
    }

    public void print(String v) {
        emit(String.valueOf(v));
    }

    public void println() {
        emit("\n");
    }

    public void println(boolean v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public void println(char v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public void println(int v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public void println(long v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public void println(float v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public void println(double v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public void println(Object v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public void println(char[] v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public void println(String v) {
        emit(String.valueOf(v).concat("\n"));
    }

    public synchronized void flush() {
        if (closed) {
            trouble = true;
        } else if (out != null) {
            try {
                out.flush();
            } catch (IOException e) {
                trouble = true;
            }
        }
    }

    public synchronized void close() {
        if (closed) {
            return;
        }
        if (out != null) {
            try {
                out.flush();
                out.close();
            } catch (IOException e) {
                trouble = true;
            }
        }
        closed = true;
    }

    protected void setError() {
        trouble = true;
    }

    public boolean checkError() {
        if (!closed) {
            flush();
        }
        return trouble;
    }

    public PrintStream(File file) throws FileNotFoundException {
        this(new FileOutputStream(file));
    }

    public PrintStream(File file, String encoding) throws FileNotFoundException, UnsupportedEncodingException {
        this(new FileOutputStream(file), false, encoding);
    }

    public PrintStream(String name) throws FileNotFoundException {
        this(new File(name));
    }

    public PrintStream(String name, String encoding) throws FileNotFoundException, UnsupportedEncodingException {
        this(new File(name), encoding);
    }

    public PrintStream append(CharSequence text) {
        print(String.valueOf(text));
        return this;
    }

    public PrintStream append(CharSequence text, int start, int end) {
        return append(String.valueOf(text).substring(start, end));
    }

    public PrintStream append(char c) {
        print(c);
        return this;
    }

    protected void clearError() {
        trouble = false;
    }
}
