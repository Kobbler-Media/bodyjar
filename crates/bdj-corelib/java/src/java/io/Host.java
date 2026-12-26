package java.io;

/** The machine's filesystem and console, as the java.io classes see them. */
final class Host {
    private Host() {}

    static native String resolve(String path);

    /** The whole file; the message of a FileNotFoundException carries {@code path} unresolved. */
    static native byte[] read(String path) throws FileNotFoundException;

    static native void write(String path, byte[] data, int count) throws IOException;

    static native boolean delete(String path);

    static native boolean exists(String path);

    static native boolean isDirectory(String path);

    static native long length(String path);

    static native String[] list(String path);

    /** Whether a file could be created at {@code path}. */
    static native boolean writable(String path);

    static native void print(String text);

    static native void badRange(int off, int len, int length);

    static native void fail(String message) throws IOException;

    static native void badMode(String mode);

    /** The JDK's historical charset name, or UnsupportedEncodingException. */
    static native String charset(String name) throws UnsupportedEncodingException;
}
