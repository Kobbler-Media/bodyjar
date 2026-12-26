package javax.media.protocol;

public interface Seekable {
    long seek(long value);

    long tell();

    boolean isRandomAccess();
}
