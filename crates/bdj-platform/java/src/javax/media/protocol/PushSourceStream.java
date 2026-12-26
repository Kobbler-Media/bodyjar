package javax.media.protocol;

public interface PushSourceStream extends SourceStream {
    int read(byte[] value, int value2, int value3);

    int getMinimumTransferSize();

    void setTransferHandler(SourceTransferHandler sourceTransferHandler);
}
