package java.io;

public class PrintWriter extends Writer {
    protected Writer out;
    private boolean autoFlush;
    private boolean trouble;

    public PrintWriter(Writer out) {
        this(out, false);
    }

    public PrintWriter(Writer out, boolean autoFlush) {
        super(out);
        this.out = out;
        this.autoFlush = autoFlush;
    }

    public PrintWriter(OutputStream out) {
        this(out, false);
    }

    public PrintWriter(OutputStream out, boolean autoFlush) {
        this(new BufferedWriter(new OutputStreamWriter(out)), autoFlush);
    }

    private void emit(String s) {
        synchronized (lock) {
            write(s);
            if (autoFlush && s.endsWith("\n")) {
                flush();
            }
        }
    }

    public void write(int c) {
        write(new char[] {(char) c}, 0, 1);
    }

    public void write(char[] buf) {
        write(buf, 0, buf.length);
    }

    public void write(char[] buf, int off, int len) {
        synchronized (lock) {
            if (out == null) {
                trouble = true;
                return;
            }
            try {
                out.write(buf, off, len);
            } catch (IOException e) {
                trouble = true;
            }
        }
    }

    public void write(String s) {
        write(s, 0, s.length());
    }

    public void write(String s, int off, int len) {
        synchronized (lock) {
            if (out == null) {
                trouble = true;
                return;
            }
            try {
                out.write(s, off, len);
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

    public void flush() {
        synchronized (lock) {
            if (out == null) {
                trouble = true;
                return;
            }
            try {
                out.flush();
            } catch (IOException e) {
                trouble = true;
            }
        }
    }

    public void close() {
        synchronized (lock) {
            if (out == null) {
                return;
            }
            try {
                out.close();
            } catch (IOException e) {
                trouble = true;
            }
            out = null;
        }
    }

    protected void setError() {
        trouble = true;
    }

    public boolean checkError() {
        if (out != null) {
            flush();
        }
        return trouble;
    }

    public PrintWriter(File file) throws FileNotFoundException {
        this(new FileOutputStream(file));
    }

    public PrintWriter(File file, String encoding) throws FileNotFoundException, UnsupportedEncodingException {
        this(new BufferedWriter(new OutputStreamWriter(new FileOutputStream(file), encoding)));
    }

    public PrintWriter(String name) throws FileNotFoundException {
        this(new File(name));
    }

    public PrintWriter(String name, String encoding) throws FileNotFoundException, UnsupportedEncodingException {
        this(new File(name), encoding);
    }

    public PrintWriter append(CharSequence text) {
        print(String.valueOf(text));
        return this;
    }

    public PrintWriter append(CharSequence text, int start, int end) {
        return append(String.valueOf(text).substring(start, end));
    }

    public PrintWriter append(char c) {
        print(c);
        return this;
    }

    protected void clearError() {
        trouble = false;
    }
}
