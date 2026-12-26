package javax.media.protocol;

import java.io.IOException;

public interface PullSourceStream extends SourceStream {
    boolean willReadBlock();

    int read(byte[] value, int value2, int value3) throws IOException;
}
