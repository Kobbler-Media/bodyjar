package javax.media.protocol;

public interface SourceStream extends Controls {
    long LENGTH_UNKNOWN = -1L;

    ContentDescriptor getContentDescriptor();

    long getContentLength();

    boolean endOfStream();
}
